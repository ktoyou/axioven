mod common;
use axioven_app::{Application, Handler, Middleware, Next, Reply, RequestCount, RouteInfo};
use axiovenc::{Data, Operation};
use common::{program, transfer};
use serde_json::json;
use std::sync::{Arc, Mutex};

type Log = Arc<Mutex<Vec<&'static str>>>;
struct Service {
    op: Operation,
    log: Log,
}
impl Handler for Service {
    fn operation(&self) -> &Operation {
        &self.op
    }
    fn handle(&self, data: Data) -> Reply {
        self.log.lock().unwrap().push("call");
        self.op.call(data).into()
    }
}
struct Layer(Log, &'static str, bool);
impl Middleware for Layer {
    fn handle(&self, info: RouteInfo<'_>, next: Next<'_>) -> Reply {
        assert_eq!((info.path, info.operation), ("/v1/balance", "double"));
        self.0.lock().unwrap().push(self.1);
        let reply = if self.2 { next.run() } else { Reply::Forbidden };
        self.0.lock().unwrap().push(self.1);
        reply
    }
}
fn double() -> Operation {
    program(
        "spec fn double(x:Int)->Int{}",
        "implement double(x:Int)->Int{return x*2;}",
    )
    .operation("double")
    .unwrap()
}
fn service(forward: bool) -> (Application, Log, RequestCount) {
    let mut app = Application::default();
    let log = Log::default();
    let count = RequestCount::default();
    app.mount(
        "/v1/balance",
        Service {
            op: double(),
            log: log.clone(),
        },
    )
    .unwrap();
    app.layer(count.clone());
    app.layer(Layer(log.clone(), "outer", true));
    app.layer(Layer(log.clone(), "inner", forward));
    (app, log, count)
}

#[test]
fn injected_state_is_local_layers_wrap_once_and_may_deny() {
    let (a, log, count) = service(true);
    let (b, denied, count_b) = service(false);
    assert_eq!(a.dispatch("/v1/unknown", b"{}"), Reply::NotFound);
    assert_eq!(a.dispatch("/v1/balance", b"{"), Reply::Malformed);
    assert_eq!(
        a.dispatch("/v1/balance", br#"{"x":4}"#),
        Reply::Accepted(Data::Int(8))
    );
    assert_eq!(count.get(), 1);
    assert_eq!(
        *log.lock().unwrap(),
        ["outer", "inner", "call", "inner", "outer"]
    );
    assert_eq!(count_b.get(), 0);
    assert_eq!(b.dispatch("/v1/balance", br#"{"x":4}"#), Reply::Forbidden);
    assert_eq!(
        *denied.lock().unwrap(),
        ["outer", "inner", "inner", "outer"]
    );
    assert_eq!(count_b.get(), 1);
}

#[test]
fn explicit_unique_routes_and_names_no_partial_replacement() {
    let mut app = Application::default();
    let op = double();
    for path in [
        "",
        "/",
        "/x//y",
        "/x/..",
        "x",
        "/x/",
        "/x?y",
        "/openapi.json",
        "/{name}",
    ] {
        assert!(app.mount(path, op.clone()).is_err());
    }
    app.mount("/double", op.clone()).unwrap();
    assert!(app.mount("/alias", op).is_err());
    assert!(app.mount("/double", transfer()).is_err());
    assert_eq!(
        app.dispatch("/double", br#"{"x":7}"#).json(),
        json!({"status":"Accepted","result":14})
    );
}

#[test]
fn document_matches_real_checked_shapes_and_rejections_without_executing() {
    let (mut app, log, count) = service(true);
    let op = transfer();
    app.mount("/send", op.clone()).unwrap();
    let doc = app.openapi();
    assert_eq!(doc.to_string(), app.openapi().to_string());
    assert!(log.lock().unwrap().is_empty() && count.get() == 0);
    let post = &doc["paths"]["/send"]["post"];
    assert_eq!(post["operationId"], "Transfer");
    let input = &post["requestBody"]["content"]["application/json"]["schema"];
    assert_eq!(
        input["required"],
        json!(["amount", "limit", "receiver", "sender"])
    );
    assert_eq!(
        input["properties"]["receiver"]["additionalProperties"],
        false
    );
    assert_eq!(
        input["properties"]["sender"]["properties"]["balance"]["format"],
        "decimal"
    );
    let responses = &post["responses"];
    assert_eq!(
        responses["200"]["content"]["application/json"]["schema"]["properties"]["result"]["properties"]
            ["sender"]["properties"]["id"]["format"],
        "int64"
    );
    let reasons =
        &responses["409"]["content"]["application/json"]["schema"]["properties"]["reason"]["enum"];
    assert_eq!(reasons, &json!(op.rejections()));
    let response=axioven_app::invoke(&op,br#"{"sender":{"id":1,"balance":"1"},"receiver":{"id":2,"balance":"0"},"limit":"100","amount":"2"}"#);
    assert_eq!(response.status(), 409);
    assert!(
        reasons
            .as_array()
            .unwrap()
            .contains(&response.json()["reason"])
    );
    let scalar = &doc["paths"]["/v1/balance"]["post"]["responses"];
    assert!(scalar.get("409").is_none());
    for code in [
        "200", "400", "403", "404", "408", "413", "415", "422", "500", "503",
    ] {
        assert!(scalar[code]["content"]["application/json"]["schema"].is_object());
    }
}
