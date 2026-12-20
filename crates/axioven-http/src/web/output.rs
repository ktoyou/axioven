use super::routes::{Cookie, Route, SESSION, cookie_value};
use crate::transport::{Output, json};
use axioven_app::Reply;
use axiovenc::Data;
use http_body_util::Full;
use hyper::{
    Response,
    body::Bytes,
    header::{self, HeaderName, HeaderValue},
};
use serde_json::json;

pub(super) fn empty(status: u16) -> Output {
    Response::builder()
        .status(status)
        .body(Full::new(Bytes::new()))
        .unwrap()
}

pub(super) fn unauthorized() -> Output {
    json(401, json!({"status":"Unauthorized"}).to_string().into())
}

pub(super) fn redirect(code: u16, path: &str) -> Output {
    let mut res = empty(code);
    res.headers_mut().insert(
        header::LOCATION,
        HeaderValue::from_str(path).expect("checked path"),
    );
    res
}

pub(super) fn form(target: &str, csrf: Option<String>) -> Output {
    // Both interpolations are restricted to literal paths or hexadecimal tokens.
    let fields = if let Some(token) = csrf {
        format!(r#"<input type="hidden" name="csrf" value="{token}"><button>Sign out</button>"#)
    } else {
        r#"<label>Username <input name="username" autocomplete="username" required></label>
<label>Password <input type="password" name="password" autocomplete="current-password" required></label>
<button>Sign in</button>"#.into()
    };
    let html = format!(
        r#"<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Axioven</title><form method="post" action="{target}">{fields}</form></html>"#
    );
    Response::builder()
        .status(200)
        .header(header::CONTENT_TYPE, "text/html; charset=utf-8")
        .header(
            header::CONTENT_SECURITY_POLICY,
            "default-src 'none'; form-action 'self'; frame-ancestors 'none'; base-uri 'none'",
        )
        .body(Full::new(html.into()))
        .unwrap()
}

fn cookie(out: &mut Output, name: &str, value: &str, age: Option<u64>) {
    let age = age.map(|n| format!("; Max-Age={n}")).unwrap_or_default();
    let line = format!("{name}={value}; Path=/; Secure; HttpOnly; SameSite=Lax{age}");
    out.headers_mut().append(
        header::SET_COOKIE,
        HeaderValue::from_str(&line).expect("validated cookie"),
    );
}

pub(super) fn session(out: &mut Output, id: &str, seconds: u64) {
    cookie(out, SESSION, id, Some(seconds))
}

pub(super) fn success(route: &Route, result: Data, csrf: Option<String>) -> Result<Output, Reply> {
    let code = route.status.unwrap_or(200);
    let mut out = if let Some((code, target)) = &route.redirect {
        redirect(*code, target)
    } else if let Some((logout, target)) = &route.form {
        form(target, if *logout { csrf } else { None })
    } else if matches!(code, 204 | 205) || route.handler.is_none() {
        empty(code)
    } else {
        let body = Reply::Accepted(result.clone()).json();
        json(code, body.to_string().into())
    };
    for (name, value) in &route.headers {
        out.headers_mut().insert(
            HeaderName::from_bytes(name.as_bytes()).expect("validated header"),
            value.clone(),
        );
    }
    if !route.headers.is_empty() {
        let names = route.headers.keys().cloned().collect::<Vec<_>>().join(", ");
        out.headers_mut().insert(
            header::ACCESS_CONTROL_EXPOSE_HEADERS,
            HeaderValue::from_str(&names).expect("checked header names"),
        );
    }
    for (name, action) in &route.cookies {
        match action {
            Cookie::Delete => cookie(&mut out, name, "", Some(0)),
            Cookie::Literal(s) => cookie(&mut out, name, s, None),
            Cookie::Result => match &result {
                Data::Text(s) if cookie_value(s) => cookie(&mut out, name, s, None),
                _ => return Err(Reply::InvalidInput),
            },
        }
    }
    Ok(out)
}
