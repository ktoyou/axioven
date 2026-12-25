//! RUNTIME-REST-013. Separate opt-in REST profile over the local HTTP host.
mod openapi;
mod request;
mod routes;

use crate::transport::{Output, json, response};
use crate::transport::{local_host, one};
use axioven_app::{BODY_LIMIT, Reply, encode};
use axioven_sqlite::{Database, Records};
use axiovenc::{Data, Operation, Shape};
use hyper::{
    body::Bytes,
    header::{self, HeaderName},
    http::request::Parts,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    net::SocketAddr,
    path::Path,
};

type Fields = BTreeMap<String, Data>;
type Types = BTreeMap<String, Shape>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Action {
    Call,
    List,
    Create,
    Get,
    Replace,
    Patch,
    Delete,
}

struct Endpoint {
    method: String,
    path: String,
    op: Operation,
    action: Action,
    params: Types,
    query: Types,
    body: Types,
    files: BTreeSet<String>,
    status: u16,
}

struct Policy {
    header: HeaderName,
    param: String,
    op: Operation,
}

pub struct Plan {
    routes: Vec<Endpoint>,
    policies: Vec<Policy>,
}

pub struct Service {
    plan: Plan,
    document: Bytes,
    db: Database,
}

impl Plan {
    pub fn bind(self, file: Option<&Path>) -> Result<Service, &'static str> {
        let db = file
            .map_or_else(Database::resource_memory, Database::open)
            .map_err(|_| "Cannot open REST database")?;
        Ok(Service {
            document: self.openapi().to_string().into(),
            plan: self,
            db,
        })
    }

    fn authorize(&self, req: &Parts) -> Result<(), Reply> {
        for policy in &self.policies {
            let value = one(req, policy.header.as_str())?.ok_or(Reply::Forbidden)?;
            let input = Fields::from([(policy.param.clone(), Data::Text(value.into()))]);
            match Reply::from(policy.op.call(Data::Record(input))) {
                Reply::Accepted(Data::Bool(true)) => (),
                error @ Reply::Fault(_) => return Err(error),
                _ => return Err(Reply::Forbidden),
            }
        }
        Ok(())
    }
}

fn wrong_method(allowed: &str) -> Output {
    let mut out = response(Reply::MethodNotAllowed);
    out.headers_mut()
        .insert(header::ALLOW, allowed.parse().expect("checked methods"));
    out
}

impl Service {
    pub(super) fn dispatch(&self, req: &Parts, bytes: Bytes, addr: SocketAddr) -> Output {
        self.handle(req, bytes, addr).unwrap_or_else(response)
    }

    fn handle(&self, req: &Parts, bytes: Bytes, addr: SocketAddr) -> Result<Output, Reply> {
        let host = local_host(req, addr)?;
        if one(req, "origin")?.is_some_and(|o| o != format!("http://{host}")) {
            return Err(Reply::Forbidden);
        }
        if req.headers.contains_key(header::CONTENT_ENCODING) {
            return Err(Reply::UnsupportedMediaType);
        }
        let parts = request::segments(req.uri.path())?;
        if parts == ["openapi.json"] {
            if req.method != "GET" {
                return Ok(wrong_method("GET"));
            }
            if !bytes.is_empty() || req.uri.query().is_some() {
                return Err(Reply::Malformed);
            }
            return Ok(json(200, self.document.clone()));
        }
        let mut allowed = vec![];
        for route in &self.plan.routes {
            if !route.matches(&parts) {
                continue;
            }
            if route.method != req.method.as_str() {
                allowed.push(route.method.as_str());
                continue;
            }
            self.plan.authorize(req)?;
            return route.run(req, &parts, bytes, &self.db);
        }
        if allowed.is_empty() {
            Err(Reply::NotFound)
        } else {
            Ok(wrong_method(&allowed.join(", ")))
        }
    }
}

impl Endpoint {
    fn run(
        &self,
        req: &Parts,
        parts: &[String],
        bytes: Bytes,
        db: &Database,
    ) -> Result<Output, Reply> {
        let collection = format!("rest:{}", self.path.trim_end_matches("/{id}"));
        if self.action == Action::List {
            if !bytes.is_empty() {
                return Err(Reply::Malformed);
            }
            let (after, limit) = request::page(req)?;
            let rows = db.page(&collection, after, limit)?;
            let items: Vec<_> = rows.iter().map(encode).collect();
            let page = serde_json::json!({"status":"Accepted","result":items});
            return Ok(json(200, page.to_string().into()));
        }
        let fields = self.bind(req, parts, bytes)?;
        let reply = match self.action {
            Action::Call => self.op.call(Data::Record(fields)).into(),
            Action::Get => Reply::Accepted(db.get(&collection, member(&fields)?)?),
            _ => db.transaction(|tx| match self.write(tx, &collection, fields) {
                Ok(record) => Reply::Accepted(record),
                Err(error) => error,
            }),
        };
        let Reply::Accepted(ref result) = reply else {
            return Err(reply);
        };
        if self.status == 204 {
            return Ok(hyper::Response::builder()
                .status(204)
                .header(header::CACHE_CONTROL, "no-store")
                .body(http_body_util::Full::new(Bytes::new()))
                .unwrap());
        }
        let mut out = json(self.status, reply.json().to_string().into());
        if self.action == Action::Create
            && let Data::Record(saved) = result
        {
            let location = format!("{}/{}", self.path, member(saved)?);
            out.headers_mut().insert(
                header::LOCATION,
                location.parse().expect("literal path and integer"),
            );
        }
        Ok(out)
    }

    fn write(&self, tx: &Records<'_>, collection: &str, mut fields: Fields) -> Result<Data, Reply> {
        let id = if self.action == Action::Create {
            let id = tx.allocate_id(collection)?;
            fields.insert("id".into(), Data::Int(id));
            id
        } else {
            let id = member(&fields)?;
            if self.action == Action::Delete {
                tx.remove(collection, id)?;
                return Ok(Data::Unit);
            }
            let Data::Record(mut current) = tx.get(collection, id)? else {
                return Err(Reply::Unavailable);
            };
            if self.action == Action::Patch {
                if fields.len() == 1 {
                    return Err(Reply::InvalidInput);
                }
                current.append(&mut fields);
                fields = current;
            }
            id
        };
        let record = self
            .op
            .call(Data::Record(fields))
            .map_err(|e| Reply::from(Err(e)))?;
        let Data::Record(ref updated) = record else {
            return Err(Reply::Fault("R4099"));
        };
        if updated.get("id") != Some(&Data::Int(id)) {
            return Err(Reply::Fault("R4099"));
        }
        if encode(&record).to_string().len() > BODY_LIMIT {
            return Err(Reply::TooLarge);
        }
        if self.action == Action::Create {
            tx.insert(collection, &record)?;
        } else {
            tx.replace(collection, id, &record)?;
        }
        Ok(record)
    }
}

fn member(fields: &Fields) -> Result<i64, Reply> {
    match fields.get("id") {
        Some(&Data::Int(id)) if id > 0 => Ok(id),
        _ => Err(Reply::InvalidInput),
    }
}
