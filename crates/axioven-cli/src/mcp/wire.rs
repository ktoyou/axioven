//! Decode untrusted JSON without accepting a second value for the same key.
use serde::{
    Deserialize, Deserializer,
    de::{self, MapAccess, SeqAccess, Visitor},
};
use serde_json::{Value, json};
use std::fmt;

pub(super) struct Message(pub Value);

impl<'de> Deserialize<'de> for Message {
    fn deserialize<D: Deserializer<'de>>(input: D) -> Result<Self, D::Error> {
        input.deserialize_any(Decoder)
    }
}
struct Decoder;
impl<'de> Visitor<'de> for Decoder {
    type Value = Message;
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a JSON value")
    }
    fn visit_map<A: MapAccess<'de>>(self, mut input: A) -> Result<Message, A::Error> {
        let mut fields = serde_json::Map::new();
        while let Some(key) = input.next_key::<String>()? {
            if fields.contains_key(&key) {
                return Err(de::Error::custom("Duplicate JSON key"));
            }
            fields.insert(key, input.next_value::<Message>()?.0);
        }
        Ok(Message(Value::Object(fields)))
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut input: A) -> Result<Message, A::Error> {
        let mut items = Vec::new();
        while let Some(item) = input.next_element::<Message>()? {
            items.push(item.0);
        }
        Ok(Message(Value::Array(items)))
    }
    fn visit_str<E>(self, s: &str) -> Result<Message, E> {
        Ok(Message(Value::String(s.into())))
    }
    fn visit_unit<E>(self) -> Result<Message, E> {
        Ok(Message(Value::Null))
    }
    fn visit_bool<E>(self, b: bool) -> Result<Message, E> {
        Ok(Message(Value::Bool(b)))
    }
    fn visit_i64<E>(self, n: i64) -> Result<Message, E> {
        Ok(Message(Value::from(n)))
    }
    fn visit_u64<E>(self, n: u64) -> Result<Message, E> {
        Ok(Message(Value::from(n)))
    }
    fn visit_f64<E>(self, n: f64) -> Result<Message, E> {
        Ok(Message(json!(n)))
    }
}
