use crate::{Application, Handler, Reply};
use axiovenc::Shape;
use serde_json::{Map, Value, json};

fn record(fields: Map<String, Value>) -> Value {
    json!({"type":"object","additionalProperties":false,
        "required":fields.keys().collect::<Vec<_>>(),"properties":fields})
}
pub fn schema(shape: &Shape) -> Value {
    match shape {
        Shape::Bool => json!({"type":"boolean"}),
        Shape::String => json!({"type":"string"}),
        Shape::Int => {
            json!({"type":"integer","format":"int64","minimum":i64::MIN,"maximum":i64::MAX})
        }
        Shape::Unit => json!({"type":"null"}),
        Shape::Decimal => {
            json!({"type":"string","format":"decimal","pattern":r"^-?(0|[1-9][0-9]*)(\.[0-9]{1,6})?$",
            "description":"Exact signed millionths. Domain constraints are checked on invocation."})
        }
        Shape::Record(fields) => {
            record(fields.iter().map(|(k, s)| (k.clone(), schema(s))).collect())
        }
    }
}
fn content(schema: Value) -> Value {
    json!({"application/json":{"schema":schema}})
}

pub fn response(status: &str, extra: Option<(&str, Value)>) -> Value {
    let mut fields = Map::new();
    fields.insert("status".into(), json!({"type":"string","const":status}));
    if let Some((k, s)) = extra {
        fields.insert(k.into(), s);
    }
    json!({"description":status,"content":content(record(fields))})
}
fn post(handler: &dyn Handler) -> Value {
    let op = handler.operation();
    let mut responses = Map::new();
    responses.insert(
        "200".into(),
        response("Accepted", Some(("result", schema(op.output())))),
    );
    if !op.rejections().is_empty() {
        responses.insert(
            "409".into(),
            response(
                "Rejected",
                Some(("reason", json!({"type":"string","enum":op.rejections()}))),
            ),
        );
    }
    for reply in [
        Reply::Malformed,
        Reply::Forbidden,
        Reply::NotFound,
        Reply::Timeout,
        Reply::TooLarge,
        Reply::UnsupportedMediaType,
        Reply::InvalidInput,
        Reply::Fault(""),
        Reply::Unavailable,
    ] {
        let label = reply.json();
        let extra = matches!(reply, Reply::Fault(_)).then(|| ("code", json!({"type":"string"})));
        responses.insert(
            reply.status().to_string(),
            response(label["status"].as_str().unwrap(), extra),
        );
    }
    let mut post = json!({"operationId":op.name(),"requestBody":{"required":true,"content":content(schema(&handler.input()))}});
    if handler.supports_replay() {
        post["parameters"] = json!([{"name":"Idempotency-Key","in":"header","required":false,
            "schema":{"type":"string","pattern":"^[a-zA-Z0-9._-]{1,128}$"}}]);
        let mut conflict = response("KeyConflict", None);
        if let Some(rejection) = responses.remove("409") {
            let schema = &mut conflict["content"]["application/json"]["schema"];
            *schema = json!({"oneOf":[schema,rejection["content"]["application/json"]["schema"]]});
            conflict["description"] = json!("Rejected or conflicting key");
        }
        responses.insert("409".into(), conflict);
    }
    post["responses"] = Value::Object(responses);
    post
}

impl Application {
    pub fn openapi(&self) -> Value {
        let paths = self
            .routes
            .iter()
            .map(|(path, h)| (path.clone(), json!({"post":post(h.as_ref())})))
            .collect::<Map<_, _>>();
        json!({"openapi":"3.1.0","info":{"title":"Axioven application","version":env!("CARGO_PKG_VERSION")},"paths":paths})
    }
}
