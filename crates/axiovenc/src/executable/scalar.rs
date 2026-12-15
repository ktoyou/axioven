//! Scalar execution primitives. This module has no syntax tree or compiler state.
use crate::operator::Op;
use std::{borrow::Cow, io::Write};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Int,
    Bool,
    Decimal,
    Text,
    Unit,
    Writer,
}

#[derive(Debug, Clone, Copy)]
pub(super) enum Bound {
    Minimum(i64),
    Maximum(i64),
    Precision(u32),
    Nonempty,
    Length(usize),
}

#[derive(Debug)]
pub(super) struct Fault {
    pub code: &'static str,
    pub message: Cow<'static, str>,
    pub site: usize,
    pub related: Option<usize>,
    pub owner: Option<usize>,
}

pub(super) type Outcome<T> = Result<T, Fault>;

pub(super) fn fault(
    code: &'static str,
    message: impl Into<Cow<'static, str>>,
    site: usize,
) -> Fault {
    Fault {
        code,
        message: message.into(),
        site,
        related: None,
        owner: None,
    }
}
pub(super) fn frame(size: usize, site: usize) -> Outcome<Vec<i64>> {
    let mut v = vec![];
    v.try_reserve_exact(size)
        .map_err(|_| fault("R4004", "Cannot allocate executable frame", site))?;
    v.resize(size, 0);
    Ok(v)
}
pub(super) fn depth(level: usize, site: usize) -> Outcome<()> {
    if level >= 192 {
        Err(fault("R4003", "Evaluation depth exceeded", site))
    } else {
        Ok(())
    }
}
pub(super) fn contract(
    ok: i64,
    post: bool,
    site: usize,
    related: usize,
    owner: usize,
) -> Outcome<()> {
    if ok == 1 {
        return Ok(());
    }
    let mut f = if post {
        fault("R4102", "Postcondition violated", site)
    } else {
        fault("R4101", "Precondition violated", site)
    };
    f.related = Some(related);
    f.owner = Some(owner);
    Err(f)
}
pub(super) fn validate(
    value: i64,
    bound: Bound,
    rule: usize,
    site: usize,
    strings: &[impl AsRef<str>],
) -> Outcome<()> {
    let ok = match bound {
        Bound::Minimum(n) => value >= n,
        Bound::Maximum(n) => value <= n,
        Bound::Precision(p) => value % 10i64.pow(6 - p) == 0,
        Bound::Nonempty => !strings[value as usize].as_ref().is_empty(),
        Bound::Length(n) => strings[value as usize].as_ref().chars().count() <= n,
    };
    if ok {
        return Ok(());
    }
    let mut f = fault("R4105", "Value constraint violated", rule);
    f.related = Some(site);
    Err(f)
}

pub(super) fn unary(op: Op, x: i64, kind: Kind, site: usize) -> Outcome<i64> {
    if op == Op::Not {
        return Ok(i64::from(x == 0));
    }
    binary(Op::Sub, 0, x, kind, site)
}

pub(super) fn binary(op: Op, a: i64, b: i64, kind: Kind, site: usize) -> Outcome<i64> {
    use Op::*;
    let decimal = kind == Kind::Decimal;
    let overflow = || {
        fault(
            "R4001",
            if decimal {
                "Decimal overflow"
            } else {
                "Int overflow"
            },
            site,
        )
    };
    let scale = if decimal { 1_000_000i128 } else { 1 };
    let (a, b) = (i128::from(a), i128::from(b));
    let (num, den) = match op {
        Eq => return Ok(i64::from(a == b)),
        Ne => return Ok(i64::from(a != b)),
        Lt => return Ok(i64::from(a < b)),
        Le => return Ok(i64::from(a <= b)),
        Gt => return Ok(i64::from(a > b)),
        Ge => return Ok(i64::from(a >= b)),
        Add => (a + b, 1),
        Sub => (a - b, 1),
        Mul => (a * b, scale),
        Div | Rem if b == 0 => {
            return Err(fault(
                "R4002",
                if decimal {
                    "Decimal division by zero"
                } else {
                    "Division or remainder by zero"
                },
                site,
            ));
        }
        Div | Rem if !decimal && a == i128::from(i64::MIN) && b == -1 => return Err(overflow()),
        Div => (a * scale, b),
        Rem => (a % b, 1),
        _ => return Err(fault("R4099", "Invalid scalar instruction", site)),
    };
    if decimal && num % den != 0 {
        return Err(fault(
            "R4006",
            "Inexact Decimal result exceeds six fractional digits",
            site,
        ));
    }
    i64::try_from(num / den).map_err(|_| overflow())
}

pub(super) fn print(
    out: &mut dyn Write,
    writer: Option<i64>,
    kind: Kind,
    value: i64,
    strings: &[impl AsRef<str>],
    site: usize,
) -> Outcome<()> {
    if writer.is_some_and(|v| v != 1) {
        return Err(fault("R4099", "Invalid console writer", site));
    }
    match kind {
        Kind::Int => writeln!(out, "{value}"),
        Kind::Bool => writeln!(out, "{}", value == 1),
        Kind::Text => writeln!(out, "{}", strings[value as usize].as_ref()),
        Kind::Unit => writeln!(out, "()"),
        Kind::Writer => writeln!(out, "<ConsoleWriter>"),
        Kind::Decimal => {
            let magnitude = value.unsigned_abs();
            let sign = if value < 0 { "-" } else { "" };
            let mut frac = magnitude % 1_000_000;
            let mut digits = 6;
            while digits > 2 && frac.is_multiple_of(10) {
                frac /= 10;
                digits -= 1
            }
            writeln!(out, "{sign}{}.{frac:0digits$}", magnitude / 1_000_000)
        }
    }
    .map_err(|e| fault("R4004", e.to_string(), site))
}
