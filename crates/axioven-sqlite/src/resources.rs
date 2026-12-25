//! RUNTIME-REST-013. Use the same transaction as the subsequent record insert.
use super::{Database, Records, Reply, Storage, params};
use axiovenc::Data;

impl Records<'_> {
    pub fn allocate_id(&self, collection: &str) -> Storage<i64> {
        self.0
            .execute_batch(
                "CREATE TABLE IF NOT EXISTS axioven_counters (
            collection TEXT PRIMARY KEY, last_id INTEGER NOT NULL CHECK(last_id > 0)
        ) STRICT",
            )
            .map_err(|_| Reply::Unavailable)?;
        self.0
            .query_row(
                "INSERT INTO axioven_counters VALUES (?1,1)
             ON CONFLICT(collection) DO UPDATE SET last_id=last_id+1 RETURNING last_id",
                [collection],
                |row| row.get(0),
            )
            .map_err(|_| Reply::Unavailable)
    }

    pub fn remove(&self, collection: &str, id: i64) -> Storage<()> {
        match self.0.execute(
            "DELETE FROM axioven_records WHERE collection=?1 AND id=?2",
            params![collection, id],
        ) {
            Ok(1) => Ok(()),
            Ok(0) => Err(Reply::NotFound),
            _ => Err(Reply::Unavailable),
        }
    }
}

impl Database {
    /// Limit the ephemeral resource database to 64 MiB of SQLite pages.
    pub fn resource_memory() -> Storage<Self> {
        let db = Self::memory()?;
        {
            let conn = db.0.lock().map_err(|_| Reply::Unavailable)?;
            let size: i64 = conn
                .query_row("PRAGMA page_size", [], |row| row.get(0))
                .map_err(|_| Reply::Unavailable)?;
            conn.pragma_update(None, "max_page_count", 64 * 1024 * 1024 / size)
                .map_err(|_| Reply::Unavailable)?;
        }
        Ok(db)
    }

    /// Keyset pagination, with a single read snapshot for the whole page.
    pub fn page(&self, collection: &str, after: i64, limit: u8) -> Storage<Vec<Data>> {
        let db = self.0.lock().map_err(|_| Reply::Unavailable)?;
        let mut stmt = db.prepare(
            "SELECT id,body FROM axioven_records WHERE collection=?1 AND id>?2 ORDER BY id LIMIT ?3"
        ).map_err(|_| Reply::Unavailable)?;
        let rows = stmt
            .query_map(params![collection, after, limit], |row| {
                Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(|_| Reply::Unavailable)?;
        rows.map(|row| {
            let (id, body) = row.map_err(|_| Reply::Unavailable)?;
            let record = super::decode(body.as_bytes()).map_err(|_| Reply::Unavailable)?;
            if super::key(&record)? != id {
                return Err(Reply::Unavailable);
            }
            Ok(record)
        })
        .collect()
    }
}
