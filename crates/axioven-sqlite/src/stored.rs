use super::replay::{Decision, Scope};
use super::{Database, Records, Storage};
use axioven_app::{Handler, Metadata, Reply, encode};
use axiovenc::{Data, Operation, Shape};
use std::collections::{BTreeMap, BTreeSet};

/// Resolve selected input records by id and persist matching receipt fields.
pub struct Stored {
    operation: Operation,
    db: Database,
    records: Vec<(String, String)>,
    constants: BTreeMap<String, Data>,
    input: Shape,
    scope: Option<Scope>,
    publication: Option<(String, String)>,
}

fn matches_shape(data: &Data, shape: &Shape) -> bool {
    match (data, shape) {
        (Data::Int(_), Shape::Int)
        | (Data::Bool(_), Shape::Bool)
        | (Data::Text(_), Shape::Decimal | Shape::String) => true,
        (Data::Record(items), Shape::Record(fields)) => {
            items.len() == fields.len()
                && fields
                    .iter()
                    .all(|(k, f)| items.get(k).is_some_and(|v| matches_shape(v, f)))
        }
        _ => false,
    }
}

impl Stored {
    pub fn new(
        operation: Operation,
        db: Database,
        bindings: &[(&str, &str)],
        constants: &[(&str, Data)],
    ) -> Result<Self, &'static str> {
        let (Shape::Record(mut fields), Shape::Record(output)) =
            (operation.input().clone(), operation.output())
        else {
            return Err("Expected record inputs and a receipt");
        };
        if bindings.is_empty() {
            return Err("Expected at least one stored record");
        }
        let mut records = vec![];
        for &(name, collection) in bindings {
            let Some(shape @ Shape::Record(parts)) = fields.get(name) else {
                return Err("Expected a record parameter");
            };
            if collection.is_empty()
                || parts.get("id") != Some(&Shape::Int)
                || output.get(name) != Some(shape)
            {
                return Err("Expected a collection and matching receipt field with integer id");
            }
            records.push((name.to_owned(), collection.to_owned()));
            fields.insert(name.into(), Shape::Int);
        }
        let mut fixed = BTreeMap::new();
        for (name, data) in constants {
            if bindings.iter().any(|(param, _)| param == name)
                || !fields
                    .remove(*name)
                    .is_some_and(|shape| matches_shape(data, &shape))
            {
                return Err("Invalid host-supplied argument");
            }
            fixed.insert((*name).into(), data.clone());
        }
        operation
            .validate_fields(&fixed)
            .map_err(|_| "Invalid host-supplied argument")?;
        Ok(Self {
            operation,
            db,
            records,
            constants: fixed,
            input: Shape::Record(fields),
            scope: None,
            publication: None,
        })
    }

    /// Identity must be supplied by the trusted host, independent of request data.
    pub fn with_replay(mut self, service: &str, caller: &str) -> Result<Self, &'static str> {
        if [service, caller]
            .iter()
            .any(|id| id.trim().is_empty() || id.len() > 128)
        {
            return Err("Invalid replay scope");
        }
        self.scope = Some(Scope {
            service: service.into(),
            caller: caller.into(),
        });
        Ok(self)
    }

    /// Partition accepted receipts by one of the stored input identifiers.
    pub fn publish(mut self, topic: &str, by: &str) -> Result<Self, &'static str> {
        if !crate::events::valid_topic(topic) || !self.records.iter().any(|(field, _)| field == by)
        {
            return Err("Invalid topic or record partition");
        }
        self.publication = Some((topic.into(), by.into()));
        Ok(self)
    }

    fn execute(&self, store: &Records<'_>, mut args: BTreeMap<String, Data>) -> Storage<Data> {
        let mut keys = vec![];
        let mut loaded = BTreeMap::new();
        for (name, collection) in &self.records {
            let Some(Data::Int(id)) = args.remove(name) else {
                return Err(Reply::InvalidInput);
            };
            loaded.insert(name.clone(), store.get(collection, id)?);
            keys.push((name, collection, id));
        }
        self.operation
            .validate_fields(&loaded)
            .map_err(|_| Reply::Unavailable)?;
        args.extend(loaded);
        args.extend(self.constants.clone());
        let result = self
            .operation
            .call(Data::Record(args))
            .map_err(|e| Reply::from(Err(e)))?;
        let Data::Record(receipt) = &result else {
            return Err(Reply::Unavailable);
        };
        let mut writes = BTreeSet::new();
        for (name, collection, id) in keys {
            if !writes.insert((collection, id)) {
                return Err(Reply::Unavailable);
            }
            store.replace(collection, id, receipt.get(name).ok_or(Reply::Unavailable)?)?;
        }
        Ok(result)
    }
}

impl Handler for Stored {
    fn operation(&self) -> &Operation {
        &self.operation
    }
    fn input(&self) -> Shape {
        self.input.clone()
    }
    fn handle(&self, request: Data) -> Reply {
        self.handle_with(request, &Metadata::default())
    }

    fn supports_replay(&self) -> bool {
        self.scope.is_some()
    }

    fn handle_with(&self, request: Data, meta: &Metadata) -> Reply {
        let decision = match (meta.key(), self.scope.as_ref()) {
            (Some(key), Some(scope)) => Some(Decision {
                scope,
                operation: self.operation.name(),
                key,
                request: encode(&request).to_string(),
            }),
            (Some(_), None) => return Reply::InvalidInput,
            _ => None,
        };
        self.db
            .immediate(|tx| {
                if let Some(d) = &decision
                    && let Some(reply) = d.lookup(tx)?
                {
                    return Ok(reply);
                }
                if !matches_shape(&request, &self.input) {
                    return Err(Reply::InvalidInput);
                }
                let Data::Record(args) = request else {
                    return Err(Reply::InvalidInput);
                };
                let publication = if let Some((topic, by)) = &self.publication {
                    let Some(Data::Int(id)) = args.get(by) else {
                        return Err(Reply::InvalidInput);
                    };
                    let trace = match meta.trace() {
                        Some(t) => t.clone(),
                        None => axioven_app::trace::Trace::start(None)?,
                    };
                    Some((topic, id.to_string(), trace))
                } else {
                    None
                };
                let reply = match self.execute(tx, args) {
                    Ok(data) => {
                        if let Some((topic, partition, trace)) = publication {
                            tx.enqueue(topic, &partition, &data, &trace)?;
                            tx.span(&trace, self.operation.name(), "accepted")?;
                        }
                        Reply::Accepted(data)
                    }
                    // The checked operation decides before the first record replacement.
                    Err(reply @ Reply::Rejected(_)) if decision.is_some() => reply,
                    Err(reply) => return Err(reply),
                };
                if let Some(d) = decision {
                    d.save(tx, &reply)?;
                }
                Ok(reply)
            })
            .unwrap_or_else(|e| e)
    }
}
