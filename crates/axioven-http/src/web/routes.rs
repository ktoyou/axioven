//! Root web.axv is opt-in. No web keywords are reserved in ordinary sources.
use super::session;
use axiovenc::{Operation, Program, Shape};
use hyper::header::{HeaderName, HeaderValue};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
    time::Duration,
};

pub(super) const SESSION: &str = "__Host-axioven";
pub(super) const CSRF: &str = "/csrf";
pub(super) type Routes = BTreeMap<String, BTreeMap<String, Route>>;

#[derive(Default)]
pub(super) struct Route {
    pub required: bool,
    pub role: Option<String>,
    pub guest: Option<String>,
    pub handler: Option<Operation>,
    pub policy: Option<Operation>,
    pub login: Option<Duration>,
    pub logout: bool,
    pub form: Option<(bool, String)>,
    pub redirect: Option<(u16, String)>,
    pub status: Option<u16>,
    pub inputs: BTreeMap<String, Source>,
    pub cookies: BTreeMap<String, Cookie>,
    pub headers: BTreeMap<String, HeaderValue>,
}

pub(super) enum Cookie {
    Delete,
    Literal(String),
    Result,
}
pub(super) enum Source {
    Cookie(String),
    Header(String),
    Query(String),
}

fn literal(s: &str) -> Option<&str> {
    let v = s.strip_prefix('"')?.strip_suffix('"')?;
    (!v.contains('"') && v.is_ascii()).then_some(v)
}

fn path(s: &str) -> Option<&str> {
    let s = literal(s)?;
    (s.len() <= 2048
        && (s == "/"
            || s.strip_prefix('/')?.split('/').all(|part| {
                !matches!(part, "" | "." | "..")
                    && part
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
            })))
    .then_some(s)
}

fn cookie(s: &str) -> Option<String> {
    let s = literal(s)?;
    (session::name(s) && !s.contains('@') && !s.starts_with("__") && !s.starts_with('$'))
        .then(|| s.into())
}

pub(super) fn cookie_value(s: &str) -> bool {
    s.len() <= 2048
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-~".contains(&b))
}

fn header(s: &str) -> Option<String> {
    let name = HeaderName::from_bytes(literal(s)?.as_bytes())
        .ok()?
        .to_string();
    (name.len() <= 128
        && name.starts_with("x-")
        && !name.starts_with("x-forwarded-")
        && !matches!(
            name.as_str(),
            "x-csrf-token" | "x-frame-options" | "x-content-type-options" | "x-real-ip"
        ))
    .then_some(name)
}

fn origin(s: &str) -> Option<String> {
    let value = literal(s)?;
    let url = url::Url::parse(value).ok()?;
    let local = matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
    ((url.scheme() == "https" || (url.scheme() == "http" && local))
        && url.origin().ascii_serialization() == value)
        .then(|| value.into())
}

pub(super) fn identity(field: &str) -> Option<Shape> {
    match field {
        "user" | "role" => Some(Shape::String),
        "blocked" => Some(Shape::Bool),
        _ => None,
    }
}

fn duration(n: &str, unit: &str) -> Option<Duration> {
    let scale = match unit {
        "seconds" => 1,
        "minutes" => 60,
        "hours" => 3600,
        "days" => 86400,
        _ => return None,
    };
    let seconds = n.parse::<u64>().ok()?.checked_mul(scale)?;
    (1..=31 * 86400)
        .contains(&seconds)
        .then(|| Duration::from_secs(seconds))
}

impl Route {
    fn clause(&mut self, words: &[&str], program: &Arc<Program>) -> Option<()> {
        match words {
            ["requires", "authenticated", "user"] if !self.required => self.required = true,
            ["requires", "role", v] if !self.required => {
                let role = literal(v)?;
                if !session::name(role) {
                    return None;
                }
                self.required = true;
                self.role = Some(role.into());
            }
            ["otherwise", "redirect", "to", v] if self.guest.is_none() => {
                self.guest = Some(path(v)?.into())
            }
            ["handles", v] if self.handler.is_none() => {
                self.handler = Some(program.operation(v).ok()?)
            }
            ["authorize", v] if self.policy.is_none() => {
                self.policy = Some(program.operation(v).ok()?)
            }
            ["create", "session", "for", n, unit] if self.login.is_none() => {
                self.login = Some(duration(n, unit)?)
            }
            ["revoke", "current", "session"] if !self.logout => self.logout = true,
            [kind @ ("login" | "logout"), "form", v] if self.form.is_none() => {
                self.form = Some((*kind == "logout", path(v)?.into()))
            }
            ["redirect", "to", v, "status", code] if self.redirect.is_none() => {
                let n = code.parse().ok()?;
                if !matches!(n, 301 | 302 | 303 | 307 | 308) {
                    return None;
                }
                self.redirect = Some((n, path(v)?.into()));
            }
            ["respond", code] if self.status.is_none() => {
                let n = code.parse().ok()?;
                if !matches!(n, 200..=299 | 400..=599) {
                    return None;
                }
                self.status = Some(n);
            }
            ["read", kind, v, "as", param] if !self.inputs.contains_key(*param) => {
                let src = match *kind {
                    "cookie" => Source::Cookie(cookie(v)?),
                    "header" => Source::Header(header(v)?),
                    "query" => Source::Query(literal(v)?.into()),
                    _ => return None,
                };
                self.inputs.insert(param.to_string(), src);
            }
            ["set", "header", k, "to", v] => {
                let key = header(k)?;
                let val = HeaderValue::from_str(literal(v)?).ok()?;
                if self.headers.insert(key, val).is_some() {
                    return None;
                }
            }
            ["set", "cookie", k, "to", v] => {
                let data = if *v == "result" {
                    Cookie::Result
                } else {
                    let s = literal(v)?;
                    if !cookie_value(s) {
                        return None;
                    }
                    Cookie::Literal(s.into())
                };
                if self.cookies.insert(cookie(k)?, data).is_some() {
                    return None;
                }
            }
            ["delete", "cookie", k] => {
                if self.cookies.insert(cookie(k)?, Cookie::Delete).is_some() {
                    return None;
                }
            }
            _ => return None,
        }
        Some(())
    }

    fn validate(&self, method: &str, routes: &Routes) -> Result<(), &'static str> {
        if self.headers.len() > 32 || self.cookies.len() > 16 {
            return Err("Expected at most 32 response headers and 16 cookie changes");
        }
        let mut queries = BTreeSet::new();
        for src in self.inputs.values() {
            if let Source::Query(key) = src
                && (key.is_empty() || !queries.insert(key))
            {
                return Err("Expected distinct non-empty query names");
            }
        }
        let login = self.login.is_some();
        if login
            && (method != "POST"
                || self.required
                || self.logout
                || self.handler.is_none()
                || !self.inputs.is_empty())
        {
            return Err("Login requires POST and a Bool handler over verified identity fields");
        }
        if self.logout && (method != "POST" || !self.required || self.handler.is_some()) {
            return Err("Logout requires an authenticated POST without a handler");
        }
        if (self.guest.is_some() || self.policy.is_some()) && !self.required {
            return Err("Guest redirects and authorization require authentication");
        }
        if let Some((logout, target)) = &self.form {
            let post = routes.get(target).and_then(|r| r.get("POST"));
            if method != "GET"
                || self.required != *logout
                || self.handler.is_some()
                || self.redirect.is_some()
                || self.status.is_some()
                || !post.is_some_and(|r| if *logout { r.logout } else { r.login.is_some() })
            {
                return Err("Form requires a matching POST action and authentication policy");
            }
        }
        if self.redirect.as_ref().is_some_and(|(code, _)| {
            self.status.is_some() || ((login || self.logout) && *code != 303)
        }) {
            return Err("Conflicting status or unsafe session redirect");
        }
        if self.status.is_some_and(|n| n >= 400)
            && (login || self.logout || !self.cookies.is_empty() || self.handler.is_some())
        {
            return Err("Error status must be a standalone response");
        }
        if self.handler.is_none()
            && (!self.inputs.is_empty()
                || (!self.logout
                    && self.form.is_none()
                    && self.redirect.is_none()
                    && self.status.is_none()))
        {
            return Err("Missing handler or response");
        }
        if method == "GET" && !self.cookies.is_empty() {
            return Err("Cookie changes require an unsafe method with Origin validation");
        }
        if self.cookies.values().any(|v| matches!(v, Cookie::Result))
            && !self
                .handler
                .as_ref()
                .is_some_and(|op| op.output() == &Shape::String)
        {
            return Err("Cookie result requires a String handler");
        }
        if let Some(op) = &self.policy {
            self.check_inputs(op, true, method)?;
        }
        if let Some(op) = &self.handler {
            self.check_inputs(op, login, method)?;
        }
        Ok(())
    }

    fn check_inputs(&self, op: &Operation, policy: bool, method: &str) -> Result<(), &'static str> {
        let Shape::Record(fields) = op.input() else {
            return Err("Expected record parameters");
        };
        if policy && op.output() != &Shape::Bool {
            return Err("Expected a Bool policy");
        }
        if !policy
            && self
                .inputs
                .keys()
                .any(|k| !fields.contains_key(k) || identity(k).is_some())
        {
            return Err("Unknown or reserved input binding");
        }
        for (key, shape) in fields {
            if let Some(expected) = identity(key) {
                if (!self.required && self.login.is_none()) || expected != *shape {
                    return Err("Invalid principal parameter");
                }
            } else if policy {
                return Err("Policies may read only user, role and blocked");
            } else if self.inputs.contains_key(key) {
                if shape != &Shape::String {
                    return Err("Request bindings must target String parameters");
                }
            } else if method == "GET" {
                return Err("GET parameters require explicit request bindings");
            }
        }
        Ok(())
    }
}

pub(super) fn parse(
    text: &str,
    program: &Arc<Program>,
) -> Result<(Routes, BTreeSet<String>), String> {
    let mut routes = Routes::new();
    let mut origins = BTreeSet::new();
    let mut active = None;
    let mut count = 0;
    for (i, line) in text.lines().enumerate() {
        let words: Vec<_> = line.split_whitespace().collect();
        if words.is_empty() || line.trim_start().starts_with('#') {
            continue;
        }
        let error = || {
            format!(
                "web.axv:{}: invalid or duplicate declaration, path or operation",
                i + 1
            )
        };
        if line.len() > 4096 {
            return Err(format!("web.axv:{}: line exceeds 4096 bytes", i + 1));
        }
        if line.starts_with(char::is_whitespace) {
            let route: &mut Route = active.as_deref_mut().ok_or_else(error)?;
            route.clause(&words, program).ok_or_else(error)?;
            continue;
        }
        active = None;
        match words.as_slice() {
            ["allow", "origin", value] if routes.is_empty() => {
                if !origins.insert(origin(value).ok_or_else(error)?) {
                    return Err(error());
                }
            }
            [
                "route",
                verb @ ("GET" | "POST" | "PUT" | "PATCH" | "DELETE"),
                target,
            ] => {
                count += 1;
                if count > 256 {
                    return Err("web.axv: limit of 256 routes exceeded".into());
                }
                let key = path(target).ok_or_else(error)?;
                if key == CSRF || key == "/openapi.json" {
                    return Err(error());
                }
                let methods = routes.entry(key.into()).or_default();
                if methods.contains_key(*verb) {
                    return Err(error());
                }
                active = Some(methods.entry(verb.to_string()).or_default());
            }
            _ => return Err(error()),
        }
    }
    if routes.is_empty() {
        return Err("web.axv: expected at least one route".into());
    }
    for (path, methods) in &routes {
        for (method, route) in methods {
            route
                .validate(method, &routes)
                .map_err(|why| format!("web.axv: {method} {path}: {why}"))?;
        }
    }
    Ok((routes, origins))
}
