use super::{Action, Endpoint, Plan, Policy, Types};
use axiovenc::{Operation, Program, Shape};
use hyper::header::HeaderName;
use std::{collections::BTreeSet, sync::Arc};

fn template(raw: &str) -> Option<&str> {
    let path = raw.strip_prefix('"')?.strip_suffix('"')?;
    if path.len() > 2048 || path == "/openapi.json" {
        return None;
    }
    let mut names = BTreeSet::new();
    for part in path.strip_prefix('/')?.split('/') {
        if let Some(name) = capture(part) {
            if name.is_empty()
                || !names.insert(name)
                || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
            {
                return None;
            }
        } else if matches!(part, "" | "." | "..")
            || !part
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-~".contains(&b))
        {
            return None;
        }
    }
    Some(path)
}

pub(super) fn capture(s: &str) -> Option<&str> {
    s.strip_prefix('{')?.strip_suffix('}')
}

fn overlap(a: &str, b: &str) -> bool {
    a.split('/').count() == b.split('/').count()
        && a.split('/')
            .zip(b.split('/'))
            .all(|(x, y)| x == y || capture(x).is_some() || capture(y).is_some())
}

fn scalar(shape: &Shape) -> bool {
    matches!(
        shape,
        Shape::Bool | Shape::Int | Shape::Decimal | Shape::String
    )
}

impl Endpoint {
    fn new(method: &str, path: &str, op: Operation, action: Action) -> Result<Self, &'static str> {
        let Shape::Record(fields) = op.input() else {
            return Err("Expected record inputs");
        };
        let mut body = fields.clone();
        let mut params = Types::new();
        for name in path.split('/').filter_map(capture) {
            let ty = body
                .remove(name)
                .filter(scalar)
                .ok_or("Path parameter needs a matching scalar input")?;
            params.insert(name.into(), ty);
        }
        let status = match action {
            Action::Create => {
                body.remove("id");
                201
            }
            Action::Delete => {
                body.clear();
                204
            }
            Action::Get | Action::List => {
                body.clear();
                200
            }
            _ => 200,
        };
        Ok(Self {
            method: method.into(),
            path: path.into(),
            op,
            action,
            params,
            body,
            query: Types::new(),
            files: BTreeSet::new(),
            status,
        })
    }

    fn option(&mut self, words: &[&str]) -> Result<(), &'static str> {
        match words {
            ["query", key] => {
                let ty = self
                    .body
                    .remove(*key)
                    .filter(scalar)
                    .ok_or("Expected a distinct scalar query input")?;
                self.query.insert((*key).into(), ty);
            }
            ["file", key]
                if self.body.get(*key) == Some(&Shape::String)
                    && self.files.insert((*key).into()) => {}
            ["respond", code @ ("201" | "202" | "204")]
                if self.status == 200 && self.method != "GET" =>
            {
                self.status = code.parse().unwrap();
            }
            _ => return Err("Invalid or duplicate route option"),
        }
        Ok(())
    }

    pub(super) fn operation_id(&self) -> String {
        match self.action {
            Action::Call => self.op.name().into(),
            _ => format!("{}.{:?}", self.op.name(), self.action),
        }
    }
}

impl Plan {
    fn add(&mut self, route: Endpoint) -> Result<(), &'static str> {
        if self.routes.len() >= 256 {
            return Err("Limit of 256 routes exceeded");
        }
        if overlap(&route.path, "/openapi.json")
            || self.routes.iter().any(|r| {
                (overlap(&r.path, &route.path)
                    && (r.path != route.path || r.method == route.method))
                    || r.operation_id() == route.operation_id()
            })
        {
            return Err("Duplicate operation ID or ambiguous path");
        }
        self.routes.push(route);
        Ok(())
    }

    fn declaration(
        &mut self,
        words: &[&str],
        program: &Arc<Program>,
    ) -> Result<bool, &'static str> {
        let resolve = |name: &str| {
            program
                .operation(name)
                .map_err(|_| "Expected a public pure operation")
        };
        match words {
            ["middleware", name, "header", header, "as", param]
                if self.routes.is_empty() && self.policies.len() < 16 =>
            {
                let op = resolve(name)?;
                let key = header
                    .strip_prefix('"')
                    .and_then(|s| s.strip_suffix('"'))
                    .ok_or("Expected quoted header name")?;
                let header = HeaderName::from_bytes(key.as_bytes())
                    .map_err(|_| "Invalid middleware header")?;
                if !header.as_str().starts_with("x-")
                    || header.as_str().starts_with("x-forwarded-")
                    || self.policies.iter().any(|p| p.header == header)
                    || op.input() != &Shape::Record(Types::from([((*param).into(), Shape::String)]))
                    || op.output() != &Shape::Bool
                {
                    return Err(
                        "Middleware requires a unique X- header and a String to Bool operation",
                    );
                }
                self.policies.push(Policy {
                    op,
                    header,
                    param: (*param).into(),
                });
            }
            [
                "route",
                verb @ ("GET" | "POST" | "PUT" | "PATCH" | "DELETE"),
                target,
                "handles",
                name,
            ] => {
                self.add(Endpoint::new(
                    verb,
                    template(target).ok_or("Invalid route template")?,
                    resolve(name)?,
                    Action::Call,
                )?)?;
                return Ok(true);
            }
            ["resource", target, "handles", name] => {
                let base = template(target)
                    .filter(|s| !s.contains('{'))
                    .ok_or("Expected a literal collection path")?;
                let op = resolve(name)?;
                let keyed = matches!(op.input(), Shape::Record(fields)
                    if fields.len() > 1 && fields.get("id") == Some(&Shape::Int));
                if !keyed || op.input() != op.output() {
                    return Err("Resource requires id: Int and matching input and output fields");
                }
                let item = format!("{base}/{{id}}");
                for (verb, path, action) in [
                    ("GET", base, Action::List),
                    ("POST", base, Action::Create),
                    ("GET", &item, Action::Get),
                    ("PUT", &item, Action::Replace),
                    ("PATCH", &item, Action::Patch),
                    ("DELETE", &item, Action::Delete),
                ] {
                    self.add(Endpoint::new(verb, path, op.clone(), action)?)?;
                }
            }
            _ => return Err("Expected route, resource or middleware declaration"),
        }
        Ok(false)
    }

    pub fn check(text: &str, program: &Arc<Program>) -> Result<Self, String> {
        let mut plan = Self {
            routes: vec![],
            policies: vec![],
        };
        let mut active = false;
        for (i, line) in text.lines().enumerate() {
            let at = |why: &str| format!("rest.axv:{}: {why}", i + 1);
            if line.len() > 4096 {
                return Err(at("Line exceeds 4096 bytes"));
            }
            let words: Vec<_> = line.split_whitespace().collect();
            if words.is_empty() || line.trim_start().starts_with('#') {
                continue;
            }
            if line.starts_with(char::is_whitespace) {
                if !active {
                    return Err(at("Options require a custom route"));
                }
                plan.routes.last_mut().unwrap().option(&words).map_err(at)?;
            } else {
                active = plan.declaration(&words, program).map_err(at)?;
            }
        }
        if plan.routes.is_empty() {
            return Err("rest.axv: expected routes".into());
        }
        for route in &plan.routes {
            if (route.method == "GET" && !route.body.is_empty())
                || (!route.files.is_empty()
                    && (!route.body.values().all(scalar)
                        || route.files.iter().any(|k| !route.body.contains_key(k))))
            {
                return Err(format!(
                    "rest.axv: {} {}: unbound GET input or invalid multipart fields",
                    route.method, route.path
                ));
            }
        }
        Ok(plan)
    }
}
