//! RUNTIME-WEB-012. Browser effects are available only in the opt-in HTTP host.
mod output;
mod request;
mod routes;
mod session;

use crate::transport::{Output, json, response};
use axioven_app::Reply;
use axiovenc::{Data, Operation, Program, Shape};
use hyper::{
    Method,
    header::{self, HeaderValue},
    http::request::Parts,
};
use output::{empty, redirect, unauthorized};
use request::{Fields, one};
use routes::{CSRF, Routes, SESSION, Source};
pub use session::user_record;
use session::{Principal, Sessions, Users};
use std::{collections::BTreeSet, net::SocketAddr, sync::Arc, time::Instant};

pub struct Plan {
    routes: Routes,
    origins: BTreeSet<String>,
}

pub struct Web {
    plan: Plan,
    users: Users,
    sessions: Sessions,
}

impl Plan {
    pub fn check(text: &str, program: &Arc<Program>) -> Result<Self, String> {
        let (routes, origins) = routes::parse(text, program)?;
        Ok(Self { routes, origins })
    }

    pub fn bind(self, records: Option<&str>) -> Result<Web, &'static str> {
        let users = match records {
            Some(data) => Users::parse(data)?,
            None if self
                .routes
                .values()
                .flat_map(|m| m.values())
                .any(|r| r.login.is_some()) =>
            {
                return Err("Session creation requires --users FILE");
            }
            None => Users::default(),
        };
        Ok(Web {
            plan: self,
            users,
            sessions: Sessions::new()?,
        })
    }
}

fn invoke(
    op: &Operation,
    mut fields: Fields,
    principal: Option<&Principal>,
) -> Result<Data, Reply> {
    if let Some(person) = principal
        && let Shape::Record(params) = op.input()
    {
        for key in params.keys() {
            let value = match key.as_str() {
                "user" => Data::Text(person.user.clone()),
                "role" => Data::Text(person.role.clone()),
                "blocked" => Data::Bool(person.blocked),
                _ => continue,
            };
            if fields.insert(key.clone(), value).is_some() {
                return Err(Reply::InvalidInput);
            }
        }
    }
    op.call(Data::Record(fields))
        .map_err(|error| Reply::from(Err(error)))
}

fn allow(op: &Operation, principal: &Principal) -> Result<(), Reply> {
    match invoke(op, Fields::new(), Some(principal)) {
        Ok(Data::Bool(true)) if !principal.blocked => Ok(()),
        Err(err @ (Reply::Fault(_) | Reply::Unavailable)) => Err(err),
        _ => Err(Reply::Forbidden),
    }
}

impl Web {
    fn origin<'a>(&self, req: &'a Parts, local: SocketAddr) -> Result<Option<&'a str>, Reply> {
        let host = one(req, "host")?.ok_or(Reply::Malformed)?;
        let port = local.port();
        let suffix = if port == 80 {
            String::new()
        } else {
            format!(":{port}")
        };
        let ip = if local.is_ipv6() {
            format!("[{}]", local.ip())
        } else {
            local.ip().to_string()
        };
        if host != format!("localhost{suffix}") && host != format!("{ip}{suffix}") {
            return Err(Reply::Forbidden);
        }
        let origin = one(req, "origin")?;
        match origin {
            Some(value)
                if value == format!("http://{host}") || self.plan.origins.contains(value) =>
            {
                Ok(origin)
            }
            None if req.method == Method::GET => Ok(None),
            _ => Err(Reply::Forbidden),
        }
    }

    pub(super) fn dispatch(&self, req: &Parts, bytes: &[u8], local: SocketAddr) -> Output {
        let origin = match self.origin(req, local) {
            Ok(value) => value,
            Err(error) => return response(error),
        };
        let mut out = self.handle(req, bytes).unwrap_or_else(response);
        let headers = out.headers_mut();
        headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
        headers.insert(
            header::VARY,
            HeaderValue::from_static(
                "Origin, Access-Control-Request-Method, Access-Control-Request-Headers",
            ),
        );
        headers.insert(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        );
        if let Some(value) = origin {
            headers.insert(
                header::ACCESS_CONTROL_ALLOW_ORIGIN,
                HeaderValue::from_str(value).expect("checked origin"),
            );
            headers.insert(
                header::ACCESS_CONTROL_ALLOW_CREDENTIALS,
                HeaderValue::from_static("true"),
            );
        }
        out
    }

    fn preflight(&self, req: &Parts) -> Result<Output, Reply> {
        let path = req.uri.path();
        let verb = one(req, "access-control-request-method")?.ok_or(Reply::Malformed)?;
        let route = self
            .plan
            .routes
            .get(path)
            .and_then(|methods| methods.get(verb));
        if route.is_none() && !(path == CSRF && verb == "GET") {
            return Err(Reply::Forbidden);
        }
        let mut out = empty(204);
        if let Some(raw) = one(req, "access-control-request-headers")? {
            for field in raw.split(',') {
                let name = field.trim().to_ascii_lowercase();
                if !matches!(name.as_str(), "content-type" | "x-csrf-token")
                    && !route.is_some_and(|r| {
                        r.inputs
                            .values()
                            .any(|src| matches!(src, Source::Header(k) if k == &name))
                    })
                {
                    return Err(Reply::Forbidden);
                }
            }
            out.headers_mut().insert(
                header::ACCESS_CONTROL_ALLOW_HEADERS,
                HeaderValue::from_str(raw).map_err(|_| Reply::Malformed)?,
            );
        }
        out.headers_mut().insert(
            header::ACCESS_CONTROL_ALLOW_METHODS,
            HeaderValue::from_str(verb).expect("checked method"),
        );
        Ok(out)
    }

    fn handle(&self, req: &Parts, bytes: &[u8]) -> Result<Output, Reply> {
        if req.method == Method::OPTIONS {
            return self.preflight(req);
        }
        let path = req.uri.path();
        let jar = request::cookies(req)?;
        let id = jar.get(SESSION).copied();
        let current = id.and_then(|id| self.sessions.lookup(id, Instant::now()));
        if path == CSRF {
            if req.method != Method::GET {
                return Ok(methods("GET"));
            }
            return match (id, current) {
                (Some(id), Some(_)) => Ok(json(
                    200,
                    serde_json::json!({"csrf": self.sessions.token(id)})
                        .to_string()
                        .into(),
                )),
                _ => Ok(unauthorized()),
            };
        }
        let routes = self.plan.routes.get(path).ok_or(Reply::NotFound)?;
        let Some(route) = routes.get(req.method.as_str()) else {
            return Ok(methods(
                &routes.keys().cloned().collect::<Vec<_>>().join(", "),
            ));
        };
        let mut fields = request::body(req, bytes)?;
        if let Some(ttl) = route.login {
            if req.uri.query().is_some() || fields.len() != 2 {
                return Err(Reply::InvalidInput);
            }
            let (Some(Data::Text(user)), Some(Data::Text(password))) =
                (fields.get("username"), fields.get("password"))
            else {
                return Err(Reply::InvalidInput);
            };
            let Some(person) = self.users.authenticate(user, password) else {
                return Ok(unauthorized());
            };
            allow(route.handler.as_ref().expect("checked login"), person)?;
            let mut out = output::success(route, Data::Bool(true), None)?;
            let new = self
                .sessions
                .issue(id, person, ttl, Instant::now())
                .ok_or(Reply::Unavailable)?;
            output::session(&mut out, &new, ttl.as_secs());
            return Ok(out);
        }

        let principal = if route.required {
            let (Some(person), Some(id)) = (current.as_ref(), id) else {
                return Ok(route
                    .guest
                    .as_ref()
                    .map_or_else(unauthorized, |target| redirect(303, target)));
            };
            if route.role.as_ref().is_some_and(|role| role != &person.role) {
                return Err(Reply::Forbidden);
            }
            if req.method != Method::GET {
                let field = fields.remove("csrf");
                let token = match (one(req, "x-csrf-token")?, field.as_ref()) {
                    (Some(token), None) => token,
                    (None, Some(Data::Text(token))) => token.as_str(),
                    _ => return Err(Reply::Forbidden),
                };
                if !self.sessions.valid_token(id, token) {
                    return Err(Reply::Forbidden);
                }
            }
            if let Some(policy) = &route.policy {
                allow(policy, person)?;
            }
            Some(person)
        } else {
            None
        };
        request::bind(route, req, &jar, &mut fields)?;
        let result = if let Some(op) = &route.handler {
            invoke(op, fields, principal)?
        } else if fields.is_empty() {
            Data::Unit
        } else {
            return Err(Reply::InvalidInput);
        };
        let csrf = if matches!(route.form, Some((true, _))) {
            id.map(|v| self.sessions.token(v))
        } else {
            None
        };
        let mut out = output::success(route, result, csrf)?;
        if route.logout {
            if !self.sessions.revoke(id.expect("checked session")) {
                return Ok(unauthorized());
            }
            output::session(&mut out, "", 0);
        }
        Ok(out)
    }
}

fn methods(allowed: &str) -> Output {
    let mut out = response(Reply::MethodNotAllowed);
    out.headers_mut().insert(
        header::ALLOW,
        HeaderValue::from_str(allowed).expect("checked methods"),
    );
    out
}
