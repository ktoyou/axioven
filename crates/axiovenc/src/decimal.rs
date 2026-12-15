//! Exact signed millionths. Widen before scaling or multiplying two i64 values.
use crate::{Result, Span, error, tree::Op};
use std::fmt;
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct Decimal(pub i64);
const SCALE: i128 = 1_000_000;
impl Decimal {
    pub fn parse(text: &str, span: Span) -> Result<Self> {
        let bad = || {
            error(
                "E1103",
                "parser",
                span,
                "Expected a representable Decimal with at most six fractional digits",
            )
        };
        let (whole, frac) = text
            .trim_start_matches('-')
            .split_once('.')
            .unwrap_or((text.trim_start_matches('-'), ""));
        if frac.len() > 6 {
            return Err(bad());
        }
        let mut units = i128::from(whole.parse::<i64>().map_err(|_| bad())?) * SCALE;
        if !frac.is_empty() {
            units += frac.parse::<i128>().map_err(|_| bad())? * 10i128.pow(6 - frac.len() as u32)
        }
        if text.starts_with('-') {
            units = -units
        }
        Ok(Self(units.try_into().map_err(|_| bad())?))
    }
    pub fn arithmetic(self, op: Op, other: Self, s: Span) -> Result<Self> {
        let (a, b) = (i128::from(self.0), i128::from(other.0));
        let (num, den) = match op {
            Op::Add => (a + b, 1),
            Op::Sub => (a - b, 1),
            Op::Mul => (a * b, SCALE),
            Op::Div | Op::Rem if b == 0 => {
                return Err(error("R4002", "runtime", s, "Decimal division by zero"));
            }
            Op::Div => (a * SCALE, b),
            Op::Rem => (a % b, 1),
            _ => return Err(error("R4099", "runtime", s, "Invalid Decimal operator")),
        };
        if num % den != 0 {
            return Err(error(
                "R4006",
                "runtime",
                s,
                "Inexact Decimal result exceeds six fractional digits",
            ));
        }
        Ok(Self((num / den).try_into().map_err(|_| {
            error("R4001", "runtime", s, "Decimal overflow")
        })?))
    }
}
impl fmt::Display for Decimal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let n = self.0.unsigned_abs();
        let frac = format!("{:06}", n % 1_000_000);
        let width = frac.trim_end_matches('0').len().max(2);
        let sign = if self.0 < 0 { "-" } else { "" };
        write!(f, "{sign}{}.{:.*}", n / 1_000_000, width, frac)
    }
}
