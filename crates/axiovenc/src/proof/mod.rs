//! COMP-VERIFY-001 through COMP-VERIFY-004. Proofs are opt-in and separate from runtime evidence.
mod backend;
mod iteration;
mod lifecycle;
pub(crate) const REPLAY_ITEMS: usize = 16;
mod rejection;
pub(crate) use rejection::Branch;
mod encoding;

use crate::{
    Program, Sources,
    ir::{Function, Ty},
    tree::{Expr, Node},
};
use backend::{Answer, Solver, Z3};
use encoding::{Encoding, Env, Site, literal};
use serde_json::{Value, json};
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

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Target {
    Call(String),
    Bound(Ty),
}
#[derive(Clone, Copy)]
pub(crate) struct Occurrence<'a> {
    owner: &'a Function,
    pub name: &'a str,
    pub e: &'a Expr<Ty>,
}

pub(crate) struct Proofs<'a> {
    pub ready: Checked<()>,
    program: &'a Program,
    sources: &'a Sources,
    solver: &'a dyn Solver,
    sites: BTreeMap<Target, Vec<Occurrence<'a>>>,
    pub steps: BTreeMap<Ty, Vec<Occurrence<'a>>>,
}

impl Proofs<'_> {
    pub fn check(&self, name: &str, f: &Function, index: usize) -> Checked<Verdict> {
        let (post, clause) = &f.contracts[index];
        if !post || f.constructor {
            return self.at_sites(Target::Call(name.into()), index);
        }
        if f.sig.console {
            return Err("Effectful body");
        }
        let mut smt = Encoding::new(self.program);
        let mut env = smt.inputs(f)?;
        let domain = smt.domain(f, &env, "true")?;
        if self.solver.query(&smt.text, &domain, None)? == Answer::Unsat {
            return Err("No input satisfies the success conditions");
        }
        let body = smt.body(f, &env, &domain)?;
        env.insert("result".into(), body.value);
        let pred = smt.expr(clause, &env, &body.safe)?;
        let safe = format!("(and {} {})", body.safe, pred.safe);
        // Prefer a wrong normal result over an arithmetic trap as a witness.
        let wrong = format!("(and {domain} {safe} (not {}))", pred.value);
        let answer = match self.solver.query(&smt.text, &wrong, Some(&smt.params))? {
            Answer::Unsat => self.solver.query(
                &smt.text,
                &format!("(and {domain} (not {safe}))"),
                Some(&smt.params),
            )?,
            sat => sat,
        };
        match answer {
            Answer::Unsat => Ok(Verdict::Proven),
            Answer::Sat(args) => self
                .program
                .replay(f, index, &args, self.sources)
                .map(Verdict::Violated)
                .ok_or("Solver witness did not reproduce in the interpreter"),
        }
    }

    pub fn constraint(&self, ty: Ty, index: usize) -> Checked<Verdict> {
        self.at_sites(Target::Bound(ty), index)
    }

    fn at_sites(&self, target: Target, index: usize) -> Checked<Verdict> {
        let sites = self.sites.get(&target).ok_or("No production sites")?;
        if sites.len() > 256 {
            return Err("Program site limit");
        }
        let mut pending = None;
        let mut feasible = false;
        for site in sites {
            match self.at_site(&target, index, site) {
                Ok(Some(Verdict::Violated(witness))) => return Ok(Verdict::Violated(witness)),
                Ok(Some(Verdict::Proven)) => feasible = true,
                Ok(None) => (),
                Err(reason) => pending = Some(reason),
            }
        }
        if let Some(reason) = pending {
            return Err(reason);
        }
        if !feasible {
            return Err("No feasible production site");
        }
        Ok(Verdict::Proven)
    }

    fn at_site(
        &self,
        target: &Target,
        index: usize,
        site: &Occurrence,
    ) -> Checked<Option<Verdict>> {
        let mut smt = Encoding::new(self.program);
        // Preserve the unconditional check for direct scalar literals, including dead code.
        let literals = match &site.e.node {
            Node::Call(_, args) => args
                .iter()
                .map(|e| match e.node {
                    Node::Int(n) => Some(literal(Scalar::Int(n))),
                    Node::Bool(b) => Some(literal(Scalar::Bool(b))),
                    _ => None,
                })
                .collect::<Option<Vec<_>>>(),
            _ => None,
        };
        let Site {
            live,
            args,
            undefined,
        } = if let Some(values) = literals {
            Site {
                live: "true".into(),
                undefined: None,
                args: values,
            }
        } else {
            smt.site(site.owner, site.e)?
        };
        let prefix = smt.params.len();
        let valid = match target {
            Target::Call(name) => {
                let f = &self.program.0.functions[name];
                if !f.sig.generics.is_empty() || f.sig.params.len() != args.len() {
                    return Err("Unsupported parameter list");
                }
                let mut env = Env::new();
                for ((n, t), arg) in f.sig.params.iter().zip(args) {
                    smt.observe(*t, &arg)?;
                    env.insert(n.clone(), arg);
                }
                smt.expr(&f.contracts[index].1, &env, &live)?.holds()
            }
            Target::Bound(ty) => {
                smt.observe(*ty, &args[0])?;
                smt.bound(*ty, index, &args[0])?
            }
        };
        // An undefined arithmetic result never reaches validate(). Do not let a
        // different valid site turn this pre-validation trap into a green proof.
        let partial = if let Some(trap) = undefined {
            self.solver.query(&smt.text, &trap, None)? != Answer::Unsat
        } else {
            false
        };
        if !partial && self.solver.query(&smt.text, &live, None)? == Answer::Unsat {
            return Ok(None);
        }
        let invalid = format!("(and {live} (not {valid}))");
        let verdict = match self.solver.query(&smt.text, &invalid, Some(&smt.params))? {
            Answer::Unsat if partial => return Err("Value can trap before constraint validation"),
            Answer::Unsat => Verdict::Proven,
            Answer::Sat(model) => {
                let args = model.get(prefix..).ok_or("Incomplete site model")?;
                let mut w = match target {
                    Target::Call(n) => {
                        self.program
                            .replay(&self.program.0.functions[n], index, args, self.sources)
                    }
                    Target::Bound(ty) => {
                        self.program
                            .replay_constraint(*ty, index, args, site.e.span, self.sources)
                    }
                }
                .ok_or("Projected model did not reproduce in the interpreter")?;
                w["call"] = self.sources.location(site.e.span);
                w["caller"] = json!(site.name);
                if prefix > 0 {
                    w["callerInputs"] = self
                        .program
                        .caller_inputs(site.owner, &model[..prefix])
                        .ok_or("Invalid caller inputs")?;
                }
                Verdict::Violated(w)
            }
        };
        Ok(Some(verdict))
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
        let mut sites: BTreeMap<Target, Vec<Occurrence>> = BTreeMap::new();
        let mut steps: BTreeMap<Ty, Vec<Occurrence>> = BTreeMap::new();
        for (name, owner) in &program.0.functions {
            crate::effects::expressions(owner, |e| {
                let key = match &e.node {
                    Node::Transition(..) => {
                        steps
                            .entry(e.ty)
                            .or_default()
                            .push(Occurrence { owner, name, e });
                        return;
                    }
                    Node::Call(n, _) => Target::Call(n.clone()),
                    Node::Wrap(_) | Node::Unary(..) | Node::Binary(..)
                        if matches!(e.ty, Ty::Named(_)) =>
                    {
                        Target::Bound(e.ty)
                    }
                    _ => return,
                };
                sites
                    .entry(key)
                    .or_default()
                    .push(Occurrence { owner, name, e });
            });
        }
        Self {
            program,
            sources,
            solver,
            ready,
            sites,
            steps,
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
