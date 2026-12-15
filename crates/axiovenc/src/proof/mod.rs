//! COMP-VERIFY-001. Proofs are opt-in and separate from runtime evidence.
mod backend;
mod encoding;

use crate::{
    Program, Sources,
    ir::{Function, Ty},
    tree::{Expr, Node},
};
use backend::{Answer, Solver, Z3};
use encoding::{Encoding, literal};
use serde_json::Value;
use std::collections::BTreeMap;

type Checked<T> = Result<T, &'static str>;
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Scalar {
    Int(i64),
    Bool(bool),
}

#[derive(Debug, PartialEq)]
pub(crate) enum Verdict {
    Proven,
    Violated(Value),
}

pub(crate) struct Proofs<'a> {
    pub ready: Checked<()>,
    program: &'a Program,
    sources: &'a Sources,
    solver: &'a dyn Solver,
    calls: BTreeMap<&'a str, Vec<&'a Expr<Ty>>>,
}
impl Proofs<'_> {
    fn callers(&self, name: &str) -> Checked<Vec<(Vec<Scalar>, crate::Span)>> {
        if self
            .program
            .0
            .cases
            .iter()
            .any(|c| c.operation.text == name)
        {
            return Err("Case calls are outside the literal caller proof");
        }
        let sites = self
            .calls
            .get(name)
            .ok_or("No explicit callers in this project")?;
        if sites.len() > 256 {
            return Err("Call site limit");
        }
        sites
            .iter()
            .map(|e| {
                let Node::Call(_, args) = &e.node else {
                    return Err("Invalid call site");
                };
                let tuple = args
                    .iter()
                    .map(|a| match a.node {
                        Node::Int(n) => Ok(Scalar::Int(n)),
                        Node::Bool(b) => Ok(Scalar::Bool(b)),
                        _ => Err("Nonliteral call arguments"),
                    })
                    .collect::<Checked<Vec<_>>>()?;
                Ok((tuple, e.span))
            })
            .collect()
    }
    pub fn check(&self, name: &str, f: &Function, index: usize) -> Checked<Verdict> {
        let (post, clause) = &f.contracts[index];
        let mut smt = Encoding::default();
        let mut env = smt.inputs(f)?;
        let params = Some(f.sig.params.as_slice());
        let mut sites = vec![];
        let answer = if *post {
            let mut domain = String::from("(and true");
            for (after, e) in &f.contracts {
                if !after {
                    domain.push(' ');
                    domain.push_str(&smt.expr(e, &env)?.holds())
                }
            }
            domain.push(')');
            if !matches!(self.solver.query(&smt.text, &domain, None)?, Answer::Sat(_)) {
                return Err("No input satisfies the preconditions");
            }
            let body = smt.body(f, &env)?;
            env.insert("result".into(), body.value);
            let pred = smt.expr(clause, &env)?;
            let safe = format!("(and {} {})", body.safe, pred.safe);
            // Prefer a wrong normal result over an arithmetic trap as a witness.
            let wrong = format!("(and {domain} {safe} (not {}))", pred.value);
            match self.solver.query(&smt.text, &wrong, params)? {
                Answer::Unsat => {
                    self.solver
                        .query(&smt.text, &format!("(and {domain} (not {safe}))"), params)?
                }
                sat => sat,
            }
        } else {
            sites = self.callers(name)?;
            let mut tuples = String::from("(or false");
            for (args, _) in &sites {
                tuples.push_str(" (and true");
                for (i, arg) in args.iter().enumerate() {
                    tuples.push_str(&format!(" (= p{i} {})", literal(*arg)));
                }
                tuples.push(')');
            }
            tuples.push(')');
            let pred = smt.expr(clause, &env)?;
            self.solver.query(
                &smt.text,
                &format!("(and {tuples} (not {}))", pred.holds()),
                params,
            )?
        };
        match answer {
            Answer::Unsat => Ok(Verdict::Proven),
            Answer::Sat(args) => {
                let mut witness = self
                    .program
                    .replay(f, index, &args, self.sources)
                    .ok_or("Solver witness did not reproduce in the interpreter")?;
                if !post {
                    let (_, span) = sites
                        .iter()
                        .find(|(tuple, _)| tuple == &args)
                        .ok_or("No matching call site")?;
                    witness["call"] = self.sources.location(*span);
                }
                Ok(Verdict::Violated(witness))
            }
        }
    }
}

impl<'a> Proofs<'a> {
    pub fn z3(program: &'a Program, sources: &'a Sources) -> Self {
        Self::new(program, sources, &Z3)
    }
    fn new(program: &'a Program, sources: &'a Sources, solver: &'a dyn Solver) -> Self {
        let ready = match solver.query("", "true", None) {
            Ok(Answer::Sat(_)) => Ok(()),
            Ok(Answer::Unsat) => Err("Invalid solver readiness response"),
            Err(reason) => Err(reason),
        };
        Self {
            program,
            sources,
            solver,
            ready,
            calls: crate::effects::call_sites(program),
        }
    }
}

#[test]
fn reject_unconfirmed_models_and_solver_failures() {
    struct Faulty(bool);
    impl Solver for Faulty {
        fn query(&self, _: &str, _: &str, inputs: Option<&[(String, Ty)]>) -> Checked<Answer> {
            if inputs.is_none() {
                return Ok(Answer::Sat(vec![]));
            }
            if self.0 {
                Err("Solver returned unknown or timed out")
            } else {
                Ok(Answer::Sat(vec![Scalar::Int(0)]))
            }
        }
    }
    let sources = crate::binding::pair(
        "spec fn f(x:Int)->Int{ensures result==x;}",
        "implement f(x:Int)->Int{return x;}",
    );
    let program = crate::check(&sources).unwrap();
    let f = &program.0.functions["f"];
    for (fault, reason) in [
        (Faulty(true), "Solver returned unknown or timed out"),
        (
            Faulty(false),
            "Solver witness did not reproduce in the interpreter",
        ),
    ] {
        let verifier = Proofs::new(&program, &sources, &fault);
        assert_eq!(verifier.check("f", f, 0), Err(reason));
    }
}
