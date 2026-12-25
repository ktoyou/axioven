use super::{Endpoint, Fields, routes::capture};
use axioven_app::{Reply, decode};
use axiovenc::{Data, Shape};
use base64::{Engine, engine::general_purpose::STANDARD};
use hyper::{body::Bytes, header, http::request::Parts};
use percent_encoding::percent_decode_str;
use std::collections::BTreeMap;

use crate::transport::one;

fn unescape(s: &str) -> Result<String, Reply> {
    for (i, _) in s.match_indices('%') {
        if !s
            .as_bytes()
            .get(i + 1..i + 3)
            .is_some_and(|pair| pair.iter().all(u8::is_ascii_hexdigit))
        {
            return Err(Reply::Malformed);
        }
    }
    percent_decode_str(s)
        .decode_utf8()
        .map(|s| s.into_owned())
        .map_err(|_| Reply::Malformed)
}

pub(super) fn segments(path: &str) -> Result<Vec<String>, Reply> {
    path.strip_prefix('/')
        .ok_or(Reply::Malformed)?
        .split('/')
        .map(|s| {
            let text = unescape(s)?;
            if matches!(text.as_str(), "." | "..")
                || text.contains(['/', '\\'])
                || text.chars().any(char::is_control)
            {
                return Err(Reply::Malformed);
            }
            Ok(text)
        })
        .collect()
}

fn pairs(req: &Parts) -> Result<BTreeMap<String, String>, Reply> {
    let mut map = BTreeMap::new();
    if let Some(query) = req.uri.query().filter(|s| !s.is_empty()) {
        for pair in query.split('&') {
            let (key, value) = pair.split_once('=').ok_or(Reply::Malformed)?;
            let decode = |s: &str| unescape(&s.replace('+', " "));
            if key.is_empty() || map.insert(decode(key)?, decode(value)?).is_some() {
                return Err(Reply::Malformed);
            }
        }
    }
    Ok(map)
}

pub(super) fn page(req: &Parts) -> Result<(i64, u8), Reply> {
    let mut map = pairs(req)?;
    let after = map
        .remove("after")
        .as_deref()
        .unwrap_or("0")
        .parse()
        .map_err(|_| Reply::InvalidInput)?;
    let limit = map
        .remove("limit")
        .as_deref()
        .unwrap_or("20")
        .parse()
        .map_err(|_| Reply::InvalidInput)?;
    if !map.is_empty() || after < 0 || !(1..=100).contains(&limit) {
        return Err(Reply::InvalidInput);
    }
    Ok((after, limit))
}

fn scalar(shape: &Shape, s: &str) -> Result<Data, Reply> {
    match shape {
        Shape::String | Shape::Decimal => Ok(Data::Text(s.into())),
        Shape::Int if !s.starts_with('+') => {
            s.parse().map(Data::Int).map_err(|_| Reply::InvalidInput)
        }
        Shape::Bool => s.parse().map(Data::Bool).map_err(|_| Reply::InvalidInput),
        _ => Err(Reply::InvalidInput),
    }
}

impl Endpoint {
    pub(super) fn matches(&self, parts: &[String]) -> bool {
        let mut path = self.path[1..].split('/');
        parts
            .iter()
            .all(|s| !s.is_empty() && path.next().is_some_and(|p| p == s || capture(p).is_some()))
            && path.next().is_none()
    }

    pub(super) fn bind(
        &self,
        req: &Parts,
        parts: &[String],
        bytes: Bytes,
    ) -> Result<Fields, Reply> {
        let mut fields = self.body_fields(req, bytes)?;
        if fields.keys().any(|k| !self.body.contains_key(k)) {
            return Err(Reply::InvalidInput);
        }
        for (part, value) in self.path[1..].split('/').zip(parts) {
            if let Some(key) = capture(part) {
                fields.insert(key.into(), scalar(&self.params[key], value)?);
            }
        }
        let mut map = pairs(req)?;
        for (key, ty) in &self.query {
            let value = map.remove(key).ok_or(Reply::InvalidInput)?;
            fields.insert(key.clone(), scalar(ty, &value)?);
        }
        if !map.is_empty() {
            return Err(Reply::InvalidInput);
        }
        Ok(fields)
    }

    fn body_fields(&self, req: &Parts, bytes: Bytes) -> Result<Fields, Reply> {
        if self.body.is_empty() {
            return if bytes.is_empty() {
                Ok(Fields::new())
            } else {
                Err(Reply::Malformed)
            };
        }
        let media = one(req, "content-type")?
            .ok_or(Reply::UnsupportedMediaType)?
            .parse::<mime::Mime>()
            .map_err(|_| Reply::UnsupportedMediaType)?;
        if !self.files.is_empty() {
            let boundary = media
                .get_param(mime::BOUNDARY)
                .ok_or(Reply::UnsupportedMediaType)?
                .as_str();
            if media.essence_str() != "multipart/form-data"
                || media.params().count() != 1
                || !(1..=70).contains(&boundary.len())
                || !boundary.bytes().all(|b| b.is_ascii_graphic())
            {
                return Err(Reply::UnsupportedMediaType);
            }
            // The HTTP host has already bounded and fully buffered this request.
            return tokio::runtime::Handle::current().block_on(self.multipart(bytes, boundary));
        }
        if media.essence_str() != "application/json"
            || media.params().count() > 1
            || media
                .params()
                .any(|(k, v)| k != mime::CHARSET || v != mime::UTF_8)
        {
            return Err(Reply::UnsupportedMediaType);
        }
        let Data::Record(fields) = decode(&bytes)? else {
            return Err(Reply::Malformed);
        };
        Ok(fields)
    }

    async fn multipart(&self, bytes: Bytes, boundary: &str) -> Result<Fields, Reply> {
        let stream = futures_util::stream::once(async move { Ok::<_, std::io::Error>(bytes) });
        let mut form = multer::Multipart::new(stream, boundary);
        let mut fields = Fields::new();
        while let Some(field) = form.next_field().await.map_err(|_| Reply::Malformed)? {
            let key = field.name().ok_or(Reply::Malformed)?.to_owned();
            let shape = self.body.get(&key).ok_or(Reply::InvalidInput)?;
            if fields.contains_key(&key)
                || field
                    .headers()
                    .get_all(header::CONTENT_DISPOSITION)
                    .iter()
                    .count()
                    != 1
                || field.headers().contains_key(header::CONTENT_ENCODING)
                || field.headers().contains_key("content-transfer-encoding")
            {
                return Err(Reply::Malformed);
            }
            let file = self.files.contains(&key);
            if file != field.file_name().is_some() {
                return Err(Reply::InvalidInput);
            }
            let bytes = field.bytes().await.map_err(|_| Reply::Malformed)?;
            let value = if file {
                Data::Text(STANDARD.encode(bytes))
            } else {
                scalar(
                    shape,
                    std::str::from_utf8(&bytes).map_err(|_| Reply::Malformed)?,
                )?
            };
            fields.insert(key, value);
        }
        Ok(fields)
    }
}
