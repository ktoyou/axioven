//! Lower expressions to mathematical values paired with a normal-execution guard.
//! The live condition tracks which paths can reach a construction or call.
mod data;
mod finite;
mod iteration;
use super::{Checked, Scalar};
use crate::{
    Program,
    domain::Kind,
    ir::{Function, Ty},
    tree::{Expr, Node, Op, Stmt},
};
use std::collections::{BTreeMap, BTreeSet};

pub(super) type Env = BTreeMap<String, String>;
pub(super) struct Term {
    pub value: String,
    pub safe: String,
}
impl Term {
    fn total(value: String) -> Self {
        Self {
            value,
            safe: "true".into(),
        }
    }
    pub fn holds(&self) -> String {
        format!("(and {} {})", self.safe, self.value)
    }
}
fn range(x: &str) -> String {
    format!("(and (<= (- 9223372036854775808) {x}) (<= {x} 9223372036854775807))")
}
pub(super) fn literal(x: Scalar) -> String {
    match x {
        Scalar::Int(n) if n < 0 => format!("(- {})", n.unsigned_abs()),
        Scalar::Int(n) => n.to_string(),
        Scalar::Bool(b) => b.to_string(),
    }
}

pub(super) struct Guard {
    pub selected: String,
    pub trap: String,
}
pub(super) struct Decision {
    pub success: String,
    pub guards: Vec<Guard>,
}
impl Decision {
    pub fn rejected(&self) -> String {
        let mut union = String::from("(or false");
        for guard in &self.guards {
            union.push(' ');
            union.push_str(&guard.selected);
        }
        union.push(')');
        union
    }
}

pub(super) struct Site {
    pub live: String,
    pub undefined: Option<String>,
    pub args: Vec<String>,
}

pub(super) struct Encoding<'a> {
    pub text: String,
    pub params: Vec<(String, Ty)>,
    program: &'a Program,
    records: BTreeSet<usize>,
    outcomes: BTreeSet<usize>,
    lists: BTreeSet<usize>,
    iteration_terms: Option<Vec<(String, String)>>,
    probe: Option<(crate::Span, Option<usize>)>,
    next: usize,
    depth: usize,
    frames: usize,
    target: Option<&'a Expr<Ty>>,
    captured: Option<Site>,
}
impl<'a> Encoding<'a> {
    pub fn new(program: &'a Program) -> Self {
        Self {
            text: String::new(),
            params: vec![],
            program,
            records: BTreeSet::new(),
            outcomes: BTreeSet::new(),
            lists: BTreeSet::new(),
            iteration_terms: None,
            probe: None,
            next: 0,
            depth: 0,
            frames: 0,
            target: None,
            captured: None,
        }
    }

    fn capture(&mut self, e: &Expr<Ty>, live: &str, safe: &str, args: Vec<String>) {
        if self.probe.is_none()
            && self.depth == 0
            && self.target.is_some_and(|target| std::ptr::eq(e, target))
        {
            self.captured = Some(Site {
                live: format!("(and {live} {safe})"),
                undefined: (safe != "true").then(|| format!("(and {live} (not {safe}))")),
                args,
            });
        }
    }

    // Only the prefix up to the target contributes to this proof. A later
    // unsupported expression cannot invalidate an already captured prefix.
    pub fn site(&mut self, f: &Function, e: &'a Expr<Ty>) -> Checked<Site> {
        let env = self.inputs(f)?;
        self.target = Some(e);
        let result = (|| -> Checked<()> {
            let paths = self.decision(f, &env, "true", f.branches.rejects.len())?;
            if f.branches
                .failure
                .iter()
                .any(|pred| crate::effects::contains(pred, e))
            {
                self.checked_rejection(f, &env, &paths)?;
            } else if !f.constructor {
                self.checked_return(f, &env, &paths.success)?;
            }
            Ok(())
        })();
        self.target = None;
        self.captured
            .take()
            .ok_or_else(|| result.err().unwrap_or("Untranslated site"))
    }

    pub fn domain(&mut self, f: &Function, env: &Env, live: &str) -> Checked<String> {
        Ok(self
            .decision(f, env, live, f.branches.rejects.len())?
            .success)
    }

    // Stop at the requested prefix so a later unsupported guard cannot hide
    // an earlier fault. Only a normally false guard reaches its successor.
    pub fn decision(
        &mut self,
        f: &Function,
        env: &Env,
        live: &str,
        count: usize,
    ) -> Checked<Decision> {
        let mut path = live.to_owned();
        for (after, e) in &f.contracts {
            if !after {
                let pred = self.expr(e, env, &path)?;
                path = self.bind(Ty::Bool, format!("(and {path} {})", pred.holds()))?;
            }
        }
        let mut guards = vec![];
        for (_, e) in f.branches.rejects.iter().take(count) {
            let pred = self.expr(e, env, &path)?;
            guards.push(Guard {
                selected: format!("(and {path} {})", pred.holds()),
                trap: format!("(and {path} (not {}))", pred.safe),
            });
            path = self.bind(
                Ty::Bool,
                format!("(and {path} {} (not {}))", pred.safe, pred.value),
            )?;
        }
        Ok(Decision {
            success: path,
            guards,
        })
    }

    // A site or caller can only continue past earlier successful checks.
    // Individual proof obligations still check sibling predicates independently.
    fn checked_return(&mut self, f: &Function, env: &Env, live: &str) -> Checked<Term> {
        let mut term = self.body(f, env, live)?;
        let mut exit = env.clone();
        exit.insert("result".into(), term.value.clone());
        for (post, pred) in &f.contracts {
            if *post {
                let holds = self.expr(pred, &exit, &term.safe)?.holds();
                term.safe = self.bind(Ty::Bool, format!("(and {} {holds})", term.safe))?;
            }
        }
        Ok(term)
    }

    fn checked_rejection(&mut self, f: &Function, env: &Env, paths: &Decision) -> Checked<String> {
        let mut live = paths.rejected();
        for pred in &f.branches.failure {
            let holds = self.expr(pred, env, &live)?.holds();
            live = self.bind(Ty::Bool, format!("(and {live} {holds})"))?;
        }
        Ok(live)
    }

    // Sharing prevents exponential text growth for chains like let b = a + a.
    fn bind(&mut self, t: Ty, expr: String) -> Checked<String> {
        if self.next >= 4096 {
            return Err("Symbolic term limit");
        }
        let n = format!("v{}", self.next);
        self.next += 1;
        let sort = self.sort(t)?;
        if let Some(terms) = &mut self.iteration_terms {
            terms.push((n.clone(), expr.clone()));
        }
        if self.program.0.lists.contains_key(&t) {
            // Preserve list-valued branches as definitions so the solver
            // can simplify selectors before reasoning about their arrays.
            self.text
                .push_str(&format!("(define-fun {n} () {sort} {expr})\n"));
            return Ok(n);
        }
        self.text.push_str(&format!(
            "(declare-const {n} {})\n(assert (= {n} {expr}))\n",
            sort
        ));
        Ok(n)
    }
    fn call(
        &mut self,
        e: &Expr<Ty>,
        n: &str,
        args: &[Expr<Ty>],
        env: &Env,
        live: &str,
    ) -> Checked<Term> {
        if n == "protect" {
            return Err("Protected values are outside the solver model");
        }
        let mut path = live.to_owned();
        let mut values = vec![];
        for arg in args {
            let t = self.expr(arg, env, &path)?;
            path = self.bind(Ty::Bool, format!("(and {path} {})", t.safe))?;
            values.push(t.value);
        }
        self.capture(e, &path, "true", values.clone());
        if n == "len" {
            let (id, _) = self.list_type(args[0].ty)?;
            return Ok(Term {
                value: format!("(size{id} {})", values[0]),
                safe: path,
            });
        }
        // Site queries assume successful console output and never perform I/O.
        // Unit has one possible value, represented by false for equality.
        if n == "print" && self.target.is_some() {
            return Ok(Term {
                value: "false".into(),
                safe: path,
            });
        }
        let f = self
            .program
            .0
            .functions
            .get(n)
            .ok_or("Unsupported built-in")?;
        if self.depth >= 8 || f.sig.console || !f.sig.generics.is_empty() {
            return Err("Unsupported call or inline depth limit");
        }
        let local: Env = f
            .sig
            .params
            .iter()
            .map(|(n, _)| n.clone())
            .zip(values)
            .collect();
        self.depth += 1;
        let result = (|| -> Checked<Term> {
            let paths = self.decision(f, &local, &path, f.branches.rejects.len())?;
            if f.constructor {
                return Ok(Term {
                    value: self.construct(e.ty, &local)?,
                    safe: paths.success,
                });
            }
            let term = self.checked_return(f, &local, &paths.success)?;
            if paths.guards.is_empty() {
                Ok(term)
            } else {
                self.outcome(e.ty, f, &local, paths, term)
            }
        })();
        self.depth -= 1;
        result
    }

    pub fn expr(&mut self, e: &Expr<Ty>, env: &Env, live: &str) -> Checked<Term> {
        // Bound combined depth across inlined bodies below the runtime budget.
        if self.frames >= 128 {
            return Err("Symbolic evaluation depth limit");
        }
        self.frames += 1;
        let raw = self.raw(e, env, live);
        self.frames -= 1;
        let mut term = raw?;
        if matches!(e.node, Node::Wrap(_) | Node::Unary(..) | Node::Binary(..))
            && matches!(self.program.0.domain.kind(e.ty), Some(Kind::Refined { .. }))
        {
            self.capture(e, live, &term.safe, vec![term.value.clone()]);
            term.safe = self.bind(
                Ty::Bool,
                format!("(and {} {})", term.safe, self.valid(e.ty, &term.value)?),
            )?;
        }
        Ok(term)
    }
    fn raw(&mut self, e: &Expr<Ty>, env: &Env, live: &str) -> Checked<Term> {
        use Op::*;
        match &e.node {
            Node::List(items) => self.list_literal(e.ty, items, env, live),
            Node::PrefixCount(xs, check) => self.prefix_count(xs, check, env, live),
            Node::Call(n, args) => self.call(e, n, args, env, live),
            Node::InState(subject, label) => {
                let t = self.expr(subject, env, live)?;
                let state = self.label(subject.ty, &label.text)?;
                Ok(Term {
                    value: format!("(= {} {state})", t.value),
                    safe: t.safe,
                })
            }
            Node::Transition(base, to) => {
                let t = self.expr(base, env, live)?;
                self.capture(e, live, &t.safe, vec![t.value.clone()]);
                let allowed = self.allowed(e.ty, &t.value, to)?;
                Ok(Term {
                    value: self.label(e.ty, to)?.to_string(),
                    safe: self.bind(Ty::Bool, format!("(and {} {allowed})", t.safe))?,
                })
            }
            Node::Match(subject, arms) => self.selection(subject, arms, env, live),
            // A payload is evaluated before constructing the generic tag.
            // Site queries can stop there even when the wrapper is unsupported.
            Node::Tag(_, Some(payload)) if self.target.is_some() => {
                self.expr(payload, env, live)?;
                Err("Unsupported generic constructor")
            }
            Node::Field(base, key) => {
                let t = self.expr(base, env, live)?;
                Ok(Term {
                    value: self.project(base.ty, key, &t.value)?,
                    safe: t.safe,
                })
            }
            Node::Wrap(arg) => self.expr(arg, env, live),
            Node::Decimal(n) => Ok(Term::total(literal(Scalar::Int(n.0)))),
            Node::Variant(name) => {
                let label = name.rsplit('.').next().ok_or("Unknown variant")?;
                Ok(Term::total(self.label(e.ty, label)?.to_string()))
            }
            Node::Int(n) => Ok(Term::total(literal(Scalar::Int(*n)))),
            Node::Bool(b) => Ok(Term::total(b.to_string())),
            Node::Name(n) => Ok(Term::total(
                env.get(n).ok_or("Unknown symbolic binding")?.clone(),
            )),
            Node::Ascribe(_, inner) => self.expr(inner, env, live),
            Node::Unary(op, x) => {
                let a = self.expr(x, env, live)?;
                let symbol = match op {
                    Sub => "-",
                    Not => "not",
                    _ => return Err("Unsupported unary operation"),
                };
                let value = self.bind(e.ty, format!("({symbol} {})", a.value))?;
                let safe = if *op == Sub {
                    self.bind(Ty::Bool, format!("(and {} {})", a.safe, range(&value)))?
                } else {
                    a.safe
                };
                Ok(Term { value, safe })
            }
            Node::Binary(op, l, r) => {
                let left = self.expr(l, env, live)?;
                let taken = match op {
                    And => left.value.clone(),
                    Or => format!("(not {})", left.value),
                    _ => "true".into(),
                };
                let right_path =
                    self.bind(Ty::Bool, format!("(and {live} {} {taken})", left.safe))?;
                let right = self.expr(r, env, &right_path)?;
                let (a, b) = (left.value, right.value);
                let mut guard = match op {
                    And => format!("(=> {a} {})", right.safe),
                    Or => format!("(=> (not {a}) {})", right.safe),
                    _ => right.safe,
                };
                let formula = match op {
                    Eq | Ne => {
                        let same = self.equality(l.ty, &a, &b)?;
                        if *op == Eq {
                            same
                        } else {
                            format!("(not {same})")
                        }
                    }
                    Mul | Div if e.ty == Ty::Decimal => {
                        let (num, den) = if *op == Mul {
                            (format!("(* {a} {b})"), "1000000".to_owned())
                        } else {
                            (format!("(* {a} 1000000)"), b.clone())
                        };
                        guard = format!("(and {guard} (distinct {den} 0) (= (mod {num} {den}) 0))");
                        format!("(div {num} {den})")
                    }
                    Div | Rem => {
                        // SMT div rounds down for positive divisors. Divide magnitudes first.
                        let abs = |x: &str| format!("(ite (< {x} 0) (- {x}) {x})");
                        let q = self.bind(Ty::Int, format!("(div {} {})", abs(&a), abs(&b)))?;
                        let trunc = self.bind(
                            Ty::Int,
                            format!("(ite (= (< {a} 0) (< {b} 0)) {q} (- {q}))"),
                        )?;
                        let fits = if e.ty == Ty::Decimal {
                            "true".into()
                        } else {
                            range(&trunc)
                        };
                        guard = format!("(and {guard} (distinct {b} 0) {fits})");
                        if *op == Div {
                            trunc
                        } else {
                            format!("(- {a} (* {b} {trunc}))")
                        }
                    }
                    _ => {
                        let symbol = match op {
                            Add => "+",
                            Sub => "-",
                            Mul => "*",
                            Lt => "<",
                            Le => "<=",
                            Gt => ">",
                            Ge => ">=",
                            And => "and",
                            Or => "or",
                            _ => return Err("Unsupported binary operation"),
                        };
                        format!("({symbol} {a} {b})")
                    }
                };
                let value = self.bind(e.ty, formula)?;
                if e.ty != Ty::Bool {
                    guard = format!("(and {guard} {})", range(&value))
                }
                let safe = self.bind(Ty::Bool, format!("(and {} {guard})", left.safe))?;
                Ok(Term { value, safe })
            }
            _ => Err("Unsupported expression or call"),
        }
    }

    // live means execution reached the next statement without a trap or return.
    fn block(
        &mut self,
        body: &[Stmt<Ty>],
        env: Env,
        live: String,
        returns: &mut Vec<(String, String)>,
    ) -> Checked<String> {
        if self.frames >= 128 {
            return Err("Symbolic evaluation depth limit");
        }
        self.frames += 1;
        let result = self.statements(body, env, live, returns);
        self.frames -= 1;
        result
    }
    fn statements(
        &mut self,
        body: &[Stmt<Ty>],
        mut env: Env,
        mut live: String,
        returns: &mut Vec<(String, String)>,
    ) -> Checked<String> {
        for stmt in body {
            match stmt {
                Stmt::If(c, yes, no) => {
                    let cond = self.expr(c, &env, &live)?;
                    let branch = self.bind(Ty::Bool, format!("(and {live} {})", cond.safe))?;
                    let a = self.block(
                        yes,
                        env.clone(),
                        format!("(and {branch} {})", cond.value),
                        returns,
                    )?;
                    let b = self.block(
                        no,
                        env.clone(),
                        format!("(and {branch} (not {}))", cond.value),
                        returns,
                    )?;
                    live = self.bind(Ty::Bool, format!("(or {a} {b})"))?;
                }
                Stmt::Let(_, e) | Stmt::Eval(e) | Stmt::Return(_, Some(e)) => {
                    let term = self.expr(e, &env, &live)?;
                    live = self.bind(Ty::Bool, format!("(and {live} {})", term.safe))?;
                    if let Stmt::Let(n, _) = stmt {
                        env.insert(n.text.clone(), term.value);
                    } else if matches!(stmt, Stmt::Return(..)) {
                        returns.push((live, term.value));
                        return Ok("false".into());
                    }
                }
                Stmt::Return(_, None) => return Ok("false".into()),
                Stmt::For(loop_) => live = self.iterate(loop_, &env, &live, returns)?,
            }
        }
        Ok(live)
    }
    pub fn body(&mut self, f: &Function, env: &Env, live: &str) -> Checked<Term> {
        let mut returns = vec![];
        self.block(&f.body, env.clone(), live.to_owned(), &mut returns)?;
        let (mut safe, mut value) = returns.pop().ok_or("No supported return")?;
        for (guard, v) in returns {
            value = self.bind(f.sig.output, format!("(ite {guard} {v} {value})"))?;
            safe = self.bind(Ty::Bool, format!("(or {guard} {safe})"))?;
        }
        Ok(Term { value, safe })
    }
}
