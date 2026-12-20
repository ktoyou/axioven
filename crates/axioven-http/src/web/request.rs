use super::routes::{Route, Source, identity};
use axioven_app::{Reply, decode};
use axiovenc::Data;
use hyper::{Method, header, http::request::Parts};
use std::collections::BTreeMap;

pub(super) type Fields = BTreeMap<String, Data>;

pub(super) fn one<'a>(req: &'a Parts, name: &str) -> Result<Option<&'a str>, Reply> {
    let mut values = req.headers.get_all(name).iter();
    let first = values
        .next()
        .map(|v| v.to_str().map_err(|_| Reply::Malformed))
        .transpose()?;
    if values.next().is_some() {
        return Err(Reply::Malformed);
    }
    Ok(first)
}

pub(super) fn cookies(req: &Parts) -> Result<BTreeMap<&str, &str>, Reply> {
    let mut jar = BTreeMap::new();
    for line in req.headers.get_all(header::COOKIE) {
        for entry in line.to_str().map_err(|_| Reply::Malformed)?.split(';') {
            let (key, value) = entry.trim().split_once('=').ok_or(Reply::Malformed)?;
            if key.is_empty() || key.trim() != key || jar.insert(key, value).is_some() {
                return Err(Reply::Malformed);
            }
        }
    }
    Ok(jar)
}

fn pairs(bytes: &[u8]) -> Result<Fields, Reply> {
    let mut fields = Fields::new();
    for (name, value) in url::form_urlencoded::parse(bytes) {
        if name.contains('\u{fffd}')
            || value.contains('\u{fffd}')
            || fields
                .insert(name.into_owned(), Data::Text(value.into_owned()))
                .is_some()
        {
            return Err(Reply::Malformed);
        }
    }
    Ok(fields)
}

pub(super) fn body(req: &Parts, bytes: &[u8]) -> Result<Fields, Reply> {
    if req.headers.contains_key(header::CONTENT_ENCODING) {
        return Err(Reply::UnsupportedMediaType);
    }
    if bytes.is_empty() {
        return Ok(Fields::new());
    }
    if req.method == Method::GET {
        return Err(Reply::Malformed);
    }
    let mut parts = one(req, "content-type")?
        .ok_or(Reply::UnsupportedMediaType)?
        .split(';')
        .map(str::trim);
    let mime = parts.next().unwrap();
    if let Some(param) = parts.next()
        && (!param.eq_ignore_ascii_case("charset=utf-8") || parts.next().is_some())
    {
        return Err(Reply::UnsupportedMediaType);
    }
    if mime.eq_ignore_ascii_case("application/x-www-form-urlencoded") {
        return pairs(bytes);
    }
    if !mime.eq_ignore_ascii_case("application/json") {
        return Err(Reply::UnsupportedMediaType);
    }
    let Data::Record(fields) = decode(bytes)? else {
        return Err(Reply::Malformed);
    };
    Ok(fields)
}

pub(super) fn bind(
    route: &Route,
    req: &Parts,
    jar: &BTreeMap<&str, &str>,
    fields: &mut Fields,
) -> Result<(), Reply> {
    if fields.keys().any(|key| identity(key).is_some()) {
        return Err(Reply::InvalidInput);
    }
    let mut query = pairs(req.uri.query().unwrap_or("").as_bytes())?;
    for (key, source) in &route.inputs {
        let data = match source {
            Source::Cookie(name) => jar.get(name.as_str()).map(|v| Data::Text(v.to_string())),
            Source::Header(name) => one(req, name)?.map(|v| Data::Text(v.into())),
            Source::Query(name) => query.remove(name),
        }
        .ok_or(Reply::InvalidInput)?;
        if fields.insert(key.clone(), data).is_some() {
            return Err(Reply::InvalidInput);
        }
    }
    if !query.is_empty() {
        return Err(Reply::InvalidInput);
    }
    Ok(())
}
