//! A term has a mathematical value and a separate normal-evaluation condition.
//! Invalid arithmetic can have an arbitrary SMT value, never a successful return.
use super::{Checked, Scalar};
use crate::{
    ir::{Function, Ty},
    tree::{Expr, Node, Op, Stmt},
};
use std::collections::BTreeMap;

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
fn sort(t: Ty) -> Checked<&'static str> {
    match t {
        Ty::Bool => Ok("Bool"),
        Ty::Int => Ok("Int"),
        _ => Err("Only Int and Bool are supported"),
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

#[derive(Default)]
pub(super) struct Encoding {
    pub text: String,
    next: usize,
}
impl Encoding {
    pub fn inputs(&mut self, f: &Function) -> Checked<Env> {
        if f.constructor
            || f.sig.console
            || !f.sig.generics.is_empty()
            || !f.branches.rejects.is_empty()
        {
            return Err("Requires a pure monomorphic operation without rejection");
        }
        sort(f.sig.output)?;
        if f.sig.params.len() > 128 {
            return Err("Parameter limit");
        }
        let mut env = Env::new();
        for (i, (n, t)) in f.sig.params.iter().enumerate() {
            let name = format!("p{i}");
            self.text
                .push_str(&format!("(declare-const {name} {})\n", sort(*t)?));
            if *t == Ty::Int {
                self.text.push_str(&format!("(assert {})\n", range(&name)))
            }
            env.insert(n.clone(), name);
        }
        Ok(env)
    }

    // Sharing prevents exponential text growth for chains like let b = a + a.
    fn bind(&mut self, t: Ty, expr: String) -> Checked<String> {
        if self.next >= 4096 {
            return Err("Symbolic term limit");
        }
        let n = format!("v{}", self.next);
        self.next += 1;
        self.text.push_str(&format!(
            "(declare-const {n} {})\n(assert (= {n} {expr}))\n",
            sort(t)?
        ));
        Ok(n)
    }
    pub fn expr(&mut self, e: &Expr<Ty>, env: &Env) -> Checked<Term> {
        use Op::*;
        sort(e.ty)?;
        match &e.node {
            Node::Int(n) => Ok(Term::total(literal(Scalar::Int(*n)))),
            Node::Bool(b) => Ok(Term::total(b.to_string())),
            Node::Name(n) => Ok(Term::total(
                env.get(n).ok_or("Unknown symbolic binding")?.clone(),
            )),
            Node::Ascribe(_, inner) => self.expr(inner, env),
            Node::Unary(op, x) => {
                let a = self.expr(x, env)?;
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
                let left = self.expr(l, env)?;
                let right = self.expr(r, env)?;
                let (a, b) = (left.value, right.value);
                let mut guard = match op {
                    And => format!("(=> {a} {})", right.safe),
                    Or => format!("(=> (not {a}) {})", right.safe),
                    _ => right.safe,
                };
                let formula = match op {
                    Div | Rem => {
                        // SMT div rounds down for positive divisors. Divide magnitudes first.
                        let abs = |x: &str| format!("(ite (< {x} 0) (- {x}) {x})");
                        let q = self.bind(Ty::Int, format!("(div {} {})", abs(&a), abs(&b)))?;
                        let trunc = self.bind(
                            Ty::Int,
                            format!("(ite (= (< {a} 0) (< {b} 0)) {q} (- {q}))"),
                        )?;
                        guard = format!("(and {guard} (distinct {b} 0) {})", range(&trunc));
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
                            Eq => "=",
                            Ne => "distinct",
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
                if e.ty == Ty::Int {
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
        mut env: Env,
        mut live: String,
        returns: &mut Vec<(String, String)>,
    ) -> Checked<String> {
        for stmt in body {
            match stmt {
                Stmt::If(c, yes, no) => {
                    let cond = self.expr(c, &env)?;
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
                    let term = self.expr(e, &env)?;
                    live = self.bind(Ty::Bool, format!("(and {live} {})", term.safe))?;
                    if let Stmt::Let(n, _) = stmt {
                        env.insert(n.text.clone(), term.value);
                    } else if matches!(stmt, Stmt::Return(..)) {
                        returns.push((live, term.value));
                        return Ok("false".into());
                    }
                }
                _ => return Err("Loops and unit returns are unsupported"),
            }
        }
        Ok(live)
    }
    pub fn body(&mut self, f: &Function, env: &Env) -> Checked<Term> {
        let mut returns = vec![];
        self.block(&f.body, env.clone(), "true".into(), &mut returns)?;
        let mut value = if f.sig.output == Ty::Int {
            "0"
        } else {
            "false"
        }
        .to_owned();
        let mut safe = "false".to_owned();
        for (guard, v) in returns {
            value = self.bind(f.sig.output, format!("(ite {guard} {v} {value})"))?;
            safe = self.bind(Ty::Bool, format!("(or {guard} {safe})"))?;
        }
        Ok(Term { value, safe })
    }
}
