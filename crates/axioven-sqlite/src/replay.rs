use super::{Records, Storage};
use axioven_app::{BODY_LIMIT, Reply, decode, encode};
use axiovenc::Data;
use rusqlite::{OptionalExtension, params};

pub(super) struct Scope {
    pub service: String,
    pub caller: String,
}

pub(super) struct Decision<'a> {
    pub scope: &'a Scope,
    pub operation: &'a str,
    pub key: &'a str,
    pub request: String,
}

impl Decision<'_> {
    pub fn lookup(&self, records: &Records<'_>) -> Storage<Option<Reply>> {
        let row = records
            .0
            .query_row(
                "SELECT request,receipt,reason FROM axioven_decisions
             WHERE service=?1 AND caller=?2 AND operation=?3 AND key=?4",
                params![
                    self.scope.service,
                    self.scope.caller,
                    self.operation,
                    self.key
                ],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, Option<String>>(1)?,
                        r.get::<_, Option<String>>(2)?,
                    ))
                },
            )
            .optional()
            .map_err(|_| Reply::Unavailable)?;
        let Some((request, receipt, reason)) = row else {
            return Ok(None);
        };
        if request != self.request {
            return Err(Reply::KeyConflict);
        }
        match (receipt, reason) {
            (Some(json), None) => Ok(Some(Reply::Accepted(
                decode(json.as_bytes()).map_err(|_| Reply::Unavailable)?,
            ))),
            (None, Some(reason)) => Ok(Some(Reply::Rejected(reason))),
            _ => Err(Reply::Unavailable),
        }
    }

    pub fn save(&self, records: &Records<'_>, reply: &Reply) -> Storage<()> {
        let (receipt, reason) = match reply {
            Reply::Accepted(data @ Data::Record(_)) => (Some(encode(data).to_string()), None),
            Reply::Rejected(reason) => (None, Some(reason)),
            _ => return Err(Reply::Unavailable),
        };
        if self.request.len() > BODY_LIMIT || receipt.as_ref().is_some_and(|s| s.len() > BODY_LIMIT)
        {
            return Err(Reply::TooLarge);
        }
        records
            .0
            .execute(
                "INSERT INTO axioven_decisions(service,caller,operation,key,request,receipt,reason)
            VALUES (?1,?2,?3,?4,?5,?6,?7)",
                params![
                    self.scope.service,
                    self.scope.caller,
                    self.operation,
                    self.key,
                    self.request,
                    receipt,
                    reason
                ],
            )
            .map_err(|_| Reply::Unavailable)?;
        Ok(())
    }
}
