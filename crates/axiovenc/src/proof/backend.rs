//! Transport for a small SMT-LIB fragment. No source text enters the command line.
use super::{Checked, Scalar};
use crate::ir::Ty;
use std::{
    io::{Read, Write},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

#[derive(Debug, PartialEq)]
pub(super) enum Answer {
    Unsat,
    Sat(Vec<Scalar>),
}

pub(super) trait Solver {
    // None requests satisfiability only. Some requests a model on sat.
    fn query(
        &self,
        declarations: &str,
        formula: &str,
        inputs: Option<&[(String, Ty)]>,
    ) -> Checked<Answer>;
}
pub(super) struct Z3;

impl Z3 {
    fn run(&self, script: &str) -> Checked<String> {
        if script.len() > 512 * 1024 {
            return Err("Query size limit");
        }
        let mut child = Command::new("z3")
            .args(["-in", "-smt2"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| "Cannot start z3 on PATH")?;
        let mut input = child.stdin.take().ok_or("Solver input unavailable")?;
        let output = child.stdout.take().ok_or("Solver output unavailable")?;
        thread::scope(|scope| {
            let writer = scope.spawn(move || input.write_all(script.as_bytes()));
            let reader = scope.spawn(move || {
                let mut buf = String::new();
                output.take(65537).read_to_string(&mut buf).map(|_| buf)
            });
            let deadline = Instant::now() + Duration::from_secs(5);
            loop {
                match child.try_wait() {
                    Ok(Some(status)) if status.success() => break,
                    Ok(Some(_)) => return Err("Solver process failed"),
                    Ok(None) if Instant::now() < deadline => {
                        thread::sleep(Duration::from_millis(3))
                    }
                    _ => {
                        let _ = child.kill();
                        let _ = child.wait();
                        return Err("Solver deadline exceeded");
                    }
                }
            }
            writer
                .join()
                .ok()
                .and_then(Result::ok)
                .ok_or("Cannot send solver query")?;
            reader
                .join()
                .ok()
                .and_then(Result::ok)
                .filter(|s| s.len() <= 65536)
                .ok_or("Invalid solver output")
        })
    }
}
impl Solver for Z3 {
    fn query(
        &self,
        declarations: &str,
        formula: &str,
        inputs: Option<&[(String, Ty)]>,
    ) -> Checked<Answer> {
        let mut script = format!(
            "(set-option :timeout 2000)\n{declarations}\n(assert {formula})\n(check-sat)\n"
        );
        match self.run(&script)?.trim() {
            "unsat" => Ok(Answer::Unsat),
            "sat" => {
                let Some(params) = inputs.filter(|p| !p.is_empty()) else {
                    return Ok(Answer::Sat(vec![]));
                };
                let names = (0..params.len())
                    .map(|i| format!("p{i}"))
                    .collect::<Vec<_>>()
                    .join(" ");
                script.push_str(&format!("(get-value ({names}))\n"));
                parse_model(&self.run(&script)?, params)
                    .map(Answer::Sat)
                    .ok_or("Invalid or incomplete solver model")
            }
            "unknown" => Err("Solver returned unknown or timed out"),
            _ => Err("Unexpected solver response"),
        }
    }
}

// get-value returns ordered pairs. Accept only the expected names and scalar sorts.
fn parse_model(text: &str, params: &[(String, Ty)]) -> Option<Vec<Scalar>> {
    let words = text.replace('(', " ( ").replace(')', " ) ");
    let mut it = words.split_whitespace();
    fn expect(it: &mut std::str::SplitWhitespace<'_>, token: &str) -> Option<()> {
        (it.next()? == token).then_some(())
    }
    expect(&mut it, "sat")?;
    expect(&mut it, "(")?;
    let mut values = vec![];
    for (i, (_, ty)) in params.iter().enumerate() {
        expect(&mut it, "(")?;
        expect(&mut it, &format!("p{i}"))?;
        let token = it.next()?;
        let value = match ty {
            Ty::Bool => Scalar::Bool(token.parse().ok()?),
            Ty::Int if token == "(" => {
                expect(&mut it, "-")?;
                let magnitude = it.next()?.parse::<u64>().ok()?;
                expect(&mut it, ")")?;
                Scalar::Int((-i128::from(magnitude)).try_into().ok()?)
            }
            Ty::Int => Scalar::Int(token.parse().ok()?),
            _ => return None,
        };
        expect(&mut it, ")")?;
        values.push(value);
    }
    expect(&mut it, ")")?;
    it.next().is_none().then_some(values)
}

#[test]
fn exact_model_shape() {
    let params = [("x".into(), Ty::Int), ("b".into(), Ty::Bool)];
    assert_eq!(
        parse_model("sat\n((p0 (- 9223372036854775808)) (p1 false))", &params),
        Some(vec![Scalar::Int(i64::MIN), Scalar::Bool(false)])
    );
    for bad in [
        "sat ((p0 1))",
        "sat ((p0 9223372036854775808)(p1 true))",
        "sat ((p1 1)(p0 false))",
        "sat ((p0 1)(p1 true)) extra",
        "unknown",
    ] {
        assert!(parse_model(bad, &params).is_none());
    }
}
