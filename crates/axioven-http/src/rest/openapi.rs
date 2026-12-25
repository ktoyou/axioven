use super::{Action, Endpoint, Plan};
use axioven_app::{Reply, response_schema, schema};
use axiovenc::Shape;
use serde_json::{Value, json};

impl Plan {
    pub fn openapi(&self) -> Value {
        let mut paths = json!({});
        for route in &self.routes {
            let mut params = vec![];
            for policy in &self.policies {
                params.push(json!({"in":"header","name":policy.header.as_str(),"required":true,"schema":{"type":"string"}}));
            }
            for (source, fields) in [("path", &route.params), ("query", &route.query)] {
                for (key, ty) in fields {
                    let mut shape = schema(ty);
                    if route.action != Action::Call {
                        shape["minimum"] = json!(1);
                    }
                    params.push(json!({"in":source,"name":key,"required":true,"schema":shape}));
                }
            }
            if route.action == Action::List {
                params.push(json!({"in":"query","name":"after","schema":{"type":"integer","minimum":0,"default":0,"maximum":i64::MAX}}));
                params.push(json!({"in":"query","name":"limit","schema":{"type":"integer","minimum":1,"maximum":100,"default":20}}));
            }
            let mut operation = json!({"operationId":route.operation_id(),"parameters":params,"responses":route.responses()});
            if !route.body.is_empty() {
                let mut shape = schema(&Shape::Record(route.body.clone()));
                if route.action == Action::Patch {
                    shape.as_object_mut().unwrap().remove("required");
                    shape["minProperties"] = json!(1);
                }
                let media = if route.files.is_empty() {
                    "application/json"
                } else {
                    "multipart/form-data"
                };
                for key in &route.files {
                    shape["properties"][key] = json!({"type":"string","format":"binary"});
                }
                operation["requestBody"] =
                    json!({"required":true,"content":{(media):{"schema":shape}}});
            }
            paths[&route.path][route.method.to_ascii_lowercase()] = operation;
        }
        json!({"openapi":"3.1.0","info":{"title":"Axioven REST","version":env!("CARGO_PKG_VERSION")},"paths":paths})
    }
}

impl Endpoint {
    fn responses(&self) -> Value {
        let mut out = json!({});
        for reply in [
            Reply::Malformed,
            Reply::Forbidden,
            Reply::NotFound,
            Reply::MethodNotAllowed,
            Reply::Timeout,
            Reply::TooLarge,
            Reply::UnsupportedMediaType,
            Reply::InvalidInput,
            Reply::Fault(""),
            Reply::Unavailable,
        ] {
            let extra =
                matches!(reply, Reply::Fault(_)).then(|| ("code", json!({"type":"string"})));
            out[reply.status().to_string()] =
                response_schema(reply.json()["status"].as_str().unwrap(), extra);
        }
        if !self.op.rejections().is_empty()
            && matches!(
                self.action,
                Action::Create | Action::Replace | Action::Patch | Action::Call
            )
        {
            out["409"] = response_schema(
                "Rejected",
                Some((
                    "reason",
                    json!({"type":"string","enum":self.op.rejections()}),
                )),
            );
        }
        let mut result = schema(self.op.output());
        if self.action == Action::List {
            result = json!({"type":"array","maxItems":100,"items":result});
        }
        let mut success = if self.status == 204 {
            json!({"description":"No content"})
        } else {
            response_schema("Accepted", Some(("result", result)))
        };
        if self.action == Action::Create {
            success["headers"] = json!({"Location":{"required":true,"schema":{"type":"string","format":"uri-reference"}}});
        }
        out[self.status.to_string()] = success;
        out
    }
}
