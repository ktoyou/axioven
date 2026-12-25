//! Transactional store for immutable application records.
#![forbid(unsafe_code)]

mod events;
mod relay;
mod replay;
mod resources;
pub mod saga;
pub use events::{Consumption, Event};
pub use relay::{Claim, Confirmation, Fault, TestLink};
mod stored;
use axioven_app::{BODY_LIMIT, Reply, decode, encode};
use axiovenc::Data;
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use std::{
    path::Path,
    sync::{Arc, Mutex},
    time::Duration,
};
pub use stored::Stored;

/// The capability is handed only to the host component that needs it.
#[derive(Clone)]
pub struct Database(Arc<Mutex<Connection>>);

/// A borrowed view cannot outlive its transaction.
pub struct Records<'a>(&'a Connection);

pub type Storage<T> = Result<T, Reply>;

impl Database {
    pub fn open(path: impl AsRef<Path>) -> Storage<Self> {
        Self::init(Connection::open(path))
    }
    pub fn memory() -> Storage<Self> {
        Self::init(Connection::open_in_memory())
    }
    fn init(connection: rusqlite::Result<Connection>) -> Storage<Self> {
        let db = connection.map_err(|_| Reply::Unavailable)?;
        db.busy_timeout(Duration::from_secs(2))
            .map_err(|_| Reply::Unavailable)?;
        db.execute_batch(
            "PRAGMA foreign_keys=ON;
            CREATE TABLE IF NOT EXISTS axioven_records (
            collection TEXT NOT NULL, id INTEGER NOT NULL, body TEXT NOT NULL,
            PRIMARY KEY (collection, id)
        ) STRICT;
            CREATE TABLE IF NOT EXISTS axioven_decisions (
                service TEXT NOT NULL, caller TEXT NOT NULL, operation TEXT NOT NULL, key TEXT NOT NULL,
                request TEXT NOT NULL, receipt TEXT, reason TEXT,
                CHECK ((receipt IS NULL) != (reason IS NULL)),
                PRIMARY KEY (service,caller,operation,key)
            ) STRICT",
        )
        .map_err(|_| Reply::Unavailable)?;
        db.execute_batch(include_str!("events.sql"))
            .map_err(|_| Reply::Unavailable)?;
        Ok(Self(Arc::new(Mutex::new(db))))
    }

    pub fn get(&self, collection: &str, id: i64) -> Storage<Data> {
        let db = self.0.lock().map_err(|_| Reply::Unavailable)?;
        Records(&db).get(collection, id)
    }

    /// The callback must use the borrowed view, never re-enter this connection.
    /// Only an accepted decision authorizes commit.
    pub fn transaction(&self, work: impl FnOnce(&Records<'_>) -> Reply) -> Reply {
        self.immediate(|tx| {
            let reply = work(tx);
            if matches!(reply, Reply::Accepted(_)) {
                Ok(reply)
            } else {
                Err(reply)
            }
        })
        .unwrap_or_else(|e| e)
    }

    fn immediate<T>(&self, work: impl FnOnce(&Records<'_>) -> Storage<T>) -> Storage<T> {
        let mut db = self.0.lock().map_err(|_| Reply::Unavailable)?;
        let tx = db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|_| Reply::Unavailable)?;
        let outcome = work(&Records(&tx));
        if outcome.is_ok() {
            tx.commit()
        } else {
            tx.rollback()
        }
        .map_err(|_| Reply::Unavailable)?;
        outcome
    }
}

fn key(record: &Data) -> Storage<i64> {
    if let Data::Record(fields) = record
        && let Some(Data::Int(id)) = fields.get("id")
    {
        return Ok(*id);
    }
    Err(Reply::Unavailable)
}

impl Records<'_> {
    pub fn get(&self, collection: &str, id: i64) -> Storage<Data> {
        let text: String = self
            .0
            .query_row(
                "SELECT body FROM axioven_records WHERE collection=?1 AND id=?2",
                params![collection, id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|_| Reply::Unavailable)?
            .ok_or(Reply::NotFound)?;
        let record = decode(text.as_bytes()).map_err(|_| Reply::Unavailable)?;
        if key(&record)? != id {
            return Err(Reply::Unavailable);
        }
        Ok(record)
    }
    pub fn insert(&self, collection: &str, record: &Data) -> Storage<()> {
        self.write(
            collection,
            key(record)?,
            record,
            "INSERT INTO axioven_records (collection,id,body) VALUES (?1,?2,?3)",
        )
    }
    pub fn replace(&self, collection: &str, id: i64, record: &Data) -> Storage<()> {
        if key(record)? != id {
            return Err(Reply::Unavailable);
        }
        self.write(
            collection,
            id,
            record,
            "UPDATE axioven_records SET body=?3 WHERE collection=?1 AND id=?2",
        )
    }
    fn write(&self, collection: &str, id: i64, record: &Data, sql: &str) -> Storage<()> {
        let text = encode(record).to_string();
        if text.len() > BODY_LIMIT || decode(text.as_bytes()).as_ref() != Ok(record) {
            return Err(Reply::Unavailable);
        }
        match self.0.execute(sql, params![collection, id, text]) {
            Ok(1) => Ok(()),
            _ => Err(Reply::Unavailable),
        }
    }
}
