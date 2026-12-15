use crate::{
    Result, Span, error,
    ir::{Program, Ty},
    tree::{Expr, Node, Op, Stmt},
};
use std::{collections::BTreeMap, io::Write, sync::Arc, thread};
#[derive(Clone, Debug, PartialEq, Eq)]
enum Value {
    Int(i64),
    Bool(bool),
    Str(String),
    Unit,
    Entity(String, Arc<Env>),
}
impl std::fmt::Display for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Int(i) => write!(f, "{i}"),
            Self::Bool(b) => write!(f, "{b}"),
            Self::Str(s) => f.write_str(s),
            Self::Entity(name, fields) => {
                write!(f, "{name} {{")?;
                for (i, (k, v)) in fields.iter().enumerate() {
                    if i > 0 {
                        f.write_str(", ")?
                    }
                    write!(f, "{k}: {v}")?;
                }
                f.write_str("}")
            }
            Self::Unit => f.write_str("()"),
        }
    }
}
type Env = BTreeMap<String, Value>;
fn invalid(span: Span) -> Box<crate::Diagnostic> {
    error("R4099", "runtime", span, "Invalid typed instruction")
}
fn number(x: Option<i64>, span: Span) -> Result<Value> {
    x.map(Value::Int)
        .ok_or_else(|| error("R4001", "runtime", span, "Int overflow"))
}
fn binary(op: Op, l: Value, r: Value, s: Span) -> Result<Value> {
    use Op::*;
    use Value::*;
    match (op, l, r) {
        (Eq, a, b) => Ok(Bool(a == b)),
        (Ne, a, b) => Ok(Bool(a != b)),
        (And | Or, Bool(_), Bool(b)) => Ok(Bool(b)),
        (op, Int(a), Int(b)) => match op {
            Add => number(a.checked_add(b), s),
            Sub => number(a.checked_sub(b), s),
            Mul => number(a.checked_mul(b), s),
            Div | Rem if b == 0 => Err(error(
                "R4002",
                "runtime",
                s,
                "Division or remainder by zero",
            )),
            Div => number(a.checked_div(b), s),
            Rem => number(a.checked_rem(b), s),
            Lt => Ok(Bool(a < b)),
            Le => Ok(Bool(a <= b)),
            Gt => Ok(Bool(a > b)),
            Ge => Ok(Bool(a >= b)),
            _ => Err(invalid(s)),
        },
        _ => Err(invalid(s)),
    }
}
struct Machine<'a> {
    program: &'a Program,
    out: &'a mut dyn Write,
}
fn guard(depth: usize, s: Span) -> Result<()> {
    if depth >= 192 {
        return Err(error("R4003", "runtime", s, "Evaluation depth exceeded"));
    }
    Ok(())
}
impl Machine<'_> {
    fn call(&mut self, n: &str, args: Vec<Value>, site: Span, d: usize) -> Result<Value> {
        guard(d, site)?;
        if n == "print" {
            let value = args.first().ok_or_else(|| invalid(site))?;
            writeln!(self.out, "{value}")
                .map_err(|e| error("R4004", "runtime", site, e.to_string()))?;
            return Ok(Value::Unit);
        }
        let f = self.program.0.get(n).ok_or_else(|| invalid(site))?;
        let mut env: Env = f
            .sig
            .params
            .iter()
            .map(|(name, _)| name.clone())
            .zip(args)
            .collect();
        // Entities are immutable. Every value enters the program through this guard.
        if f.constructor {
            for (_, pred) in &f.contracts {
                if self.eval(pred, &env, d + 1)? != Value::Bool(true) {
                    let mut err = error("R4103", "runtime", pred.span, "Entity invariant violated");
                    err.related = Some(site);
                    err.symbol = Some(n.into());
                    err.details = serde_json::json!({"evidence":"Violated"});
                    return Err(err);
                }
            }
            return Ok(Value::Entity(n.into(), Arc::new(env)));
        }
        for post in [false, true] {
            if post {
                let v = self.block(&f.body, &mut env, d + 1)?.unwrap_or(Value::Unit);
                env.insert("result".into(), v);
            }
            for (after, e) in &f.contracts {
                if *after == post && self.eval(e, &env, d + 1)? != Value::Bool(true) {
                    let mut err = if post {
                        error("R4102", "runtime", e.span, "Postcondition violated")
                    } else {
                        error("R4101", "runtime", e.span, "Precondition violated")
                    };
                    err.related = Some(if post { f.sig.span } else { site });
                    err.symbol = Some(n.into());
                    err.details = serde_json::json!({"evidence":"Violated"});
                    return Err(err);
                }
            }
        }
        Ok(env.remove("result").unwrap_or(Value::Unit))
    }
    fn block(&mut self, b: &[Stmt<Ty>], env: &mut Env, d: usize) -> Result<Option<Value>> {
        for s in b {
            match s {
                Stmt::Let(n, e) => {
                    let v = self.eval(e, env, d + 1)?;
                    env.insert(n.text.clone(), v);
                }
                Stmt::Eval(e) => {
                    self.eval(e, env, d + 1)?;
                }
                Stmt::Return(_, e) => {
                    return Ok(Some(match e {
                        Some(x) => self.eval(x, env, d + 1)?,
                        None => Value::Unit,
                    }));
                }
                Stmt::If(c, a, b) => {
                    guard(d, c.span)?;
                    let branch = if self.eval(c, env, d + 1)? == Value::Bool(true) {
                        a
                    } else {
                        b
                    };
                    if let Some(v) = self.block(branch, &mut env.clone(), d + 1)? {
                        return Ok(Some(v));
                    }
                }
            }
        }
        Ok(None)
    }
    fn eval(&mut self, e: &Expr<Ty>, env: &Env, d: usize) -> Result<Value> {
        let s = e.span;
        guard(d, s)?;
        match &e.node {
            Node::Bool(b) => Ok(Value::Bool(*b)),
            Node::Int(i) => Ok(Value::Int(*i)),
            Node::Str(t) => Ok(Value::Str(t.clone())),
            Node::Field(base, key) => match self.eval(base, env, d + 1)? {
                Value::Entity(_, fields) => fields.get(key).cloned().ok_or_else(|| invalid(s)),
                _ => Err(invalid(s)),
            },
            Node::Name(n) => env.get(n).cloned().ok_or_else(|| invalid(s)),
            Node::Call(n, args) => {
                let args = args
                    .iter()
                    .map(|a| self.eval(a, env, d + 1))
                    .collect::<Result<Vec<_>>>()?;
                self.call(n, args, s, d + 1)
            }
            Node::Unary(op, x) => match (op, self.eval(x, env, d + 1)?) {
                (Op::Not, Value::Bool(b)) => Ok(Value::Bool(!b)),
                (Op::Sub, Value::Int(i)) => number(i.checked_neg(), s),
                _ => Err(invalid(s)),
            },
            Node::Binary(op, l, r) => {
                let a = self.eval(l, env, d + 1)?;
                if (*op == Op::And && a == Value::Bool(false))
                    || (*op == Op::Or && a == Value::Bool(true))
                {
                    return Ok(a);
                }
                binary(*op, a, self.eval(r, env, d + 1)?, s)
            }
        }
    }
}
impl Program {
    /// Run a parameterless Unit main. Bound combined call, branch and expression depth.
    pub fn run(&self, out: &mut (impl Write + Send)) -> Result<()> {
        let Some(main) = self.0.get("main") else {
            return Err(error(
                "R4000",
                "runtime",
                Span::NONE,
                "Missing main function",
            ));
        };
        let span = main.sig.span;
        if !main.sig.params.is_empty() || main.sig.output != Ty::Unit {
            return Err(error(
                "R4000",
                "runtime",
                span,
                "Expected fn main() -> Unit",
            ));
        }
        thread::scope(|scope| {
            let worker = thread::Builder::new()
                .stack_size(16 * 1024 * 1024)
                .spawn_scoped(scope, move || {
                    Machine { program: self, out }
                        .call("main", vec![], span, 0)
                        .map(|_| ())
                })
                .map_err(|e| error("R4004", "runtime", span, e.to_string()))?;
            worker.join().map_err(|_| invalid(span))?
        })
    }
}
#[test]
fn execution() {
    use crate::{binding::pair, check};
    fn run(body: &str) -> Result<String> {
        let p = check(&pair(
            "",
            &format!("fn main()->Unit effects [Console.Write]{{{body}}}"),
        ))?;
        let mut buf = vec![];
        p.run(&mut buf)?;
        Ok(String::from_utf8(buf).unwrap())
    }
    assert_eq!(run(r#"let x=7/2; if !false && x==3 {let x="ok";print(x);} print(x);print(true || 1/0==0);print(-7%2);"#).unwrap(),"ok\n3\ntrue\n-1\n");
    for (s, c) in [
        ("1/0;", "R4002"),
        ("9223372036854775807+1;", "R4001"),
        ("-9223372036854775808/-1;", "R4001"),
        ("main();", "R4003"),
    ] {
        assert_eq!(run(s).unwrap_err().code, c)
    }
}
#[test]
fn contracts() {
    for (arg, op, code) in [(0, "-", "R4101"), (2, "+", "R4102")] {
        let files = crate::binding::pair(
            "spec fn f(x:Int)->Int{requires x>0;ensures result==x-1;}",
            &format!("implement f(x:Int)->Int{{return x{op}1;}}fn main()->Unit{{f({arg});}}"),
        );
        assert_eq!(
            crate::check(&files)
                .unwrap()
                .run(&mut vec![])
                .unwrap_err()
                .code,
            code
        )
    }
}

#[test]
fn nested_predicates_and_early_returns() {
    let files = crate::binding::pair(
        "spec fn abs(x:Int)->Int{requires allowed(x);ensures result>=0; ensures allowed(result);}",
        "fn allowed(x:Int)->Bool{return x!=0;} implement abs(x:Int)->Int{if x<0{return -x;}return x;} fn main()->Unit effects [Console.Write]{print(abs(-5));print(abs(4));}",
    );
    let mut out = vec![];
    crate::check(&files).unwrap().run(&mut out).unwrap();
    assert_eq!(out, b"5\n4\n");
}
#[test]
fn recursive_contract_is_bounded() {
    let files = crate::binding::pair(
        "spec fn f()->Bool{requires f();}",
        "implement f()->Bool{return true;} fn main()->Unit{f();}",
    );
    assert_eq!(
        crate::check(&files)
            .unwrap()
            .run(&mut vec![])
            .unwrap_err()
            .code,
        "R4003"
    );
}
