//! Credentials stay in the host. Session lookups use a digest of the cookie.
use ring::{
    digest, hmac, pbkdf2,
    rand::{SecureRandom, SystemRandom},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    num::NonZeroU32,
    sync::Mutex,
    time::{Duration, Instant},
};

const ROUNDS: NonZeroU32 = NonZeroU32::new(600_000).unwrap();
const CAPACITY: usize = 4096;
const INVALID: &str = "Invalid user record or duplicate user";

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Account {
    user: String,
    role: String,
    blocked: bool,
    salt: String,
    pbkdf2_sha256_600000: String,
}

pub(super) fn name(s: &str) -> bool {
    (1..=128).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-@".contains(&b))
}

fn random<const N: usize>() -> Result<[u8; N], &'static str> {
    let mut value = [0; N];
    SystemRandom::new()
        .fill(&mut value)
        .map_err(|_| "Randomness unavailable")?;
    Ok(value)
}

fn hex(value: &[u8]) -> String {
    use std::fmt::Write;
    let mut text = String::with_capacity(value.len() * 2);
    for byte in value {
        write!(text, "{byte:02x}").unwrap();
    }
    text
}

fn bytes<const N: usize>(text: &str) -> Option<[u8; N]> {
    if text.len() != N * 2 || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut out = [0; N];
    for (i, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(out)
}

/// A private JSON line for the host's user file. Never print the password.
pub fn user_record(
    user: &str,
    role: &str,
    blocked: bool,
    password: &[u8],
) -> Result<String, &'static str> {
    if !name(user)
        || !name(role)
        || !(12..=1024).contains(&password.len())
        || password.iter().any(|b| matches!(b, b'\r' | b'\n'))
    {
        return Err("Expected a user and role, and one password of 12 to 1024 bytes on stdin");
    }
    let salt = random::<16>()?;
    let mut hash = [0; 32];
    pbkdf2::derive(
        pbkdf2::PBKDF2_HMAC_SHA256,
        ROUNDS,
        &salt,
        password,
        &mut hash,
    );
    serde_json::to_string(&Account {
        user: user.into(),
        role: role.into(),
        blocked,
        salt: hex(&salt),
        pbkdf2_sha256_600000: hex(&hash),
    })
    .map_err(|_| INVALID)
}

#[derive(Clone)]
pub(super) struct Principal {
    pub user: String,
    pub role: String,
    pub blocked: bool,
}

struct Credential {
    principal: Principal,
    salt: [u8; 16],
    hash: [u8; 32],
}

#[derive(Default)]
pub(super) struct Users(HashMap<String, Credential>);

impl Users {
    pub fn parse(text: &str) -> Result<Self, &'static str> {
        let mut users = HashMap::new();
        for line in text.lines() {
            let item: Account = serde_json::from_str(line).map_err(|_| INVALID)?;
            if !name(&item.user) || !name(&item.role) || users.contains_key(&item.user) {
                return Err(INVALID);
            }
            users.insert(
                item.user.clone(),
                Credential {
                    principal: Principal {
                        user: item.user,
                        role: item.role,
                        blocked: item.blocked,
                    },
                    salt: bytes(&item.salt).ok_or(INVALID)?,
                    hash: bytes(&item.pbkdf2_sha256_600000).ok_or(INVALID)?,
                },
            );
        }
        if users.is_empty() {
            return Err("Expected a non-empty user file");
        }
        Ok(Self(users))
    }

    pub fn authenticate(&self, user: &str, password: &str) -> Option<&Principal> {
        if password.len() > 1024 {
            return None;
        }
        let account = self.0.get(user);
        // Unknown users still pay for one full verification.
        let (salt, hash) = account
            .map(|a| (&a.salt, &a.hash))
            .unwrap_or((&[0; 16], &[0; 32]));
        pbkdf2::verify(
            pbkdf2::PBKDF2_HMAC_SHA256,
            ROUNDS,
            salt,
            password.as_bytes(),
            hash,
        )
        .ok()?;
        account.map(|a| &a.principal)
    }
}

type Index = [u8; 32];
fn index(token: &str) -> Index {
    digest::digest(&digest::SHA256, token.as_bytes())
        .as_ref()
        .try_into()
        .unwrap()
}

struct Entry {
    principal: Principal,
    expires: Instant,
}
pub(super) struct Sessions {
    live: Mutex<HashMap<Index, Entry>>,
    csrf: hmac::Key,
}

impl Sessions {
    pub fn new() -> Result<Self, &'static str> {
        Ok(Self {
            live: Mutex::default(),
            csrf: hmac::Key::new(hmac::HMAC_SHA256, &random::<32>()?),
        })
    }
    pub fn token(&self, id: &str) -> String {
        hex(hmac::sign(&self.csrf, id.as_bytes()).as_ref())
    }
    pub fn valid_token(&self, id: &str, token: &str) -> bool {
        bytes::<32>(token).is_some_and(|tag| hmac::verify(&self.csrf, id.as_bytes(), &tag).is_ok())
    }
    pub fn issue(
        &self,
        old: Option<&str>,
        principal: &Principal,
        lifetime: Duration,
        now: Instant,
    ) -> Option<String> {
        if principal.blocked {
            return None;
        }
        let id = hex(&random::<32>().ok()?);
        let mut live = self.live.lock().ok()?;
        live.retain(|_, entry| entry.expires > now);
        if let Some(old) = old {
            live.remove(&index(old));
        }
        if live.len() >= CAPACITY {
            return None;
        }
        live.insert(
            index(&id),
            Entry {
                principal: principal.clone(),
                expires: now + lifetime,
            },
        );
        Some(id)
    }
    pub fn lookup(&self, id: &str, now: Instant) -> Option<Principal> {
        let mut live = self.live.lock().ok()?;
        let key = index(id);
        let entry = live.get(&key)?;
        if entry.expires <= now {
            live.remove(&key);
            return None;
        }
        Some(entry.principal.clone())
    }
    pub fn revoke(&self, id: &str) -> bool {
        self.live
            .lock()
            .is_ok_and(|mut live| live.remove(&index(id)).is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_table_rejects_overflow_and_reuses_expired_slots() {
        let sessions = Sessions::new().unwrap();
        let person = Principal {
            user: "amy".into(),
            role: "member".into(),
            blocked: false,
        };
        let now = Instant::now();
        let ttl = Duration::from_secs(2);
        {
            let mut live = sessions.live.lock().unwrap();
            for i in 0..CAPACITY {
                live.insert(
                    index(&i.to_string()),
                    Entry {
                        principal: person.clone(),
                        expires: now + ttl,
                    },
                );
            }
        }
        assert!(sessions.issue(None, &person, ttl, now).is_none());
        assert!(sessions.lookup("0", now).is_some());
        assert!(sessions.issue(Some("0"), &person, ttl, now).is_some());
        assert!(sessions.issue(None, &person, ttl, now + ttl).is_some());
    }

    #[test]
    fn exact_expiry_rotation_revocation_and_isolation() {
        let a = Sessions::new().unwrap();
        let b = Sessions::new().unwrap();
        let who = Principal {
            user: "amy".into(),
            role: "member".into(),
            blocked: false,
        };
        let now = Instant::now();
        let ttl = Duration::from_secs(5);
        let first = a.issue(None, &who, ttl, now).unwrap();
        assert!(b.lookup(&first, now).is_none());
        assert!(a.lookup(&first, now + ttl).is_none());
        let old = a.issue(None, &who, ttl, now).unwrap();
        let next = a.issue(Some(&old), &who, ttl, now).unwrap();
        assert_ne!(old, next);
        assert!(a.lookup(&old, now).is_none());
        assert!(!a.valid_token(&next, &a.token(&old)));
        assert!(a.valid_token(&next, &a.token(&next)));
        assert_eq!(a.lookup(&next, now).unwrap().user, "amy");
        assert!(a.revoke(&next));
        assert!(!a.revoke(&next));
        assert!(a.lookup(&next, now).is_none());
    }
}
