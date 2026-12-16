//! Host-side application library. Domain code has no access to the transport.
#![forbid(unsafe_code)]
use axiovenc::{Data, InvocationError, Operation};
use serde::de::{self, Deserialize, Deserializer, MapAccess, Visitor};
use serde_json::{Value, json};
use std::{collections::BTreeMap, fmt};

pub const BODY_LIMIT: usize = 64 * 1024;

#[derive(Debug, PartialEq, Eq)]
pub enum Reply {
    Accepted(Data),
    Rejected(String),
    Malformed,
    TooLarge,
    InvalidInput,
    Fault(&'static str),
}

fn encode(data: &Data) -> Value {
    match data {
        Data::Int(n) => json!(n),
        Data::Bool(b) => json!(b),
        Data::Text(s) => json!(s),
        Data::Unit => Value::Null,
        Data::Record(fields) => {
            Value::Object(fields.iter().map(|(k, v)| (k.clone(), encode(v))).collect())
        }
    }
}

impl Reply {
    pub fn completed(&self) -> bool {
        matches!(self, Self::Accepted(_) | Self::Rejected(_))
    }

    pub fn json(&self) -> Value {
        match self {
            Self::Accepted(data) => json!({"status":"Accepted","result": encode(data)}),
            Self::Rejected(reason) => json!({"status":"Rejected","reason":reason}),
            Self::Malformed => json!({"status":"Malformed"}),
            Self::TooLarge => json!({"status":"TooLarge"}),
            Self::InvalidInput => json!({"status":"InvalidInput"}),
            Self::Fault(code) => json!({"status":"Fault","code":code}),
        }
    }
}

impl From<Result<Data, InvocationError>> for Reply {
    fn from(value: Result<Data, InvocationError>) -> Self {
        match value {
            Ok(data) => Self::Accepted(data),
            Err(InvocationError::InvalidInput) => Self::InvalidInput,
            Err(InvocationError::Rejected(reason)) => Self::Rejected(reason),
            Err(InvocationError::Fault(code)) => Self::Fault(code),
        }
    }
}

// Decode directly. A JSON map built before this visitor would lose duplicate keys.
struct Request(Data);
struct Decoder;

impl<'de> Deserialize<'de> for Request {
    fn deserialize<D: Deserializer<'de>>(decoder: D) -> Result<Self, D::Error> {
        decoder.deserialize_any(Decoder)
    }
}
impl<'de> Visitor<'de> for Decoder {
    type Value = Request;
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("immutable record, integer, boolean or string")
    }
    fn visit_i64<E: de::Error>(self, n: i64) -> Result<Request, E> {
        Ok(Request(Data::Int(n)))
    }
    fn visit_u64<E: de::Error>(self, n: u64) -> Result<Request, E> {
        self.visit_i64(n.try_into().map_err(|_| E::custom("integer overflow"))?)
    }
    fn visit_str<E: de::Error>(self, s: &str) -> Result<Request, E> {
        Ok(Request(Data::Text(s.into())))
    }
    fn visit_bool<E: de::Error>(self, b: bool) -> Result<Request, E> {
        Ok(Request(Data::Bool(b)))
    }
    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Request, A::Error> {
        let mut fields = BTreeMap::new();
        while let Some(key) = map.next_key::<String>()? {
            if fields.contains_key(&key) {
                return Err(de::Error::custom("duplicate field"));
            }
            fields.insert(key, map.next_value::<Request>()?.0);
        }
        Ok(Request(Data::Record(fields)))
    }
}

pub fn decode(bytes: &[u8]) -> Result<Data, Reply> {
    if bytes.len() > BODY_LIMIT {
        return Err(Reply::TooLarge);
    }
    match serde_json::from_slice::<Request>(bytes) {
        Ok(Request(data @ Data::Record(_))) => Ok(data),
        _ => Err(Reply::Malformed),
    }
}

pub fn invoke(operation: &Operation, bytes: &[u8]) -> Reply {
    match decode(bytes) {
        Ok(request) => operation.call(request).into(),
        Err(reply) => reply,
    }
}
