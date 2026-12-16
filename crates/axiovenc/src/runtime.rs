pub(crate) mod debug;
pub(crate) mod host;
use crate::{
    Result, Span, error,
    ir::{Program, Ty},
    tree::{Expr, Node, Op, Stmt},
};
use crate::{
    decimal::Decimal,
    domain::{Bound, Case, Kind},
};
use std::{collections::BTreeMap, io::Write, sync::Arc, thread};
#[derive(Clone, PartialEq, Eq)]
struct Protected(Arc<Value>);

impl std::fmt::Debug for Protected {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("<protected>")
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Value {
    ConsoleWriter,
    Secret(Protected),
    Int(i64),
    Decimal(Decimal),
    Variant(String),
    List(Arc<Vec<Value>>),
    Tag(String, Option<Arc<Value>>),
    Outcome(std::result::Result<Arc<Value>, String>),
    Bool(bool),
    Str(String),
    Unit,
    Entity(String, Arc<Env>),
}
impl std::fmt::Display for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Secret(_) => f.write_str("<protected>"),
            Self::ConsoleWriter => f.write_str("<ConsoleWriter>"),
            Self::Decimal(n) => write!(f, "{n}"),
            Self::Tag(name, Some(payload)) => write!(f, "{name}({payload})"),
            Self::Tag(name, None) => f.write_str(name),
            Self::List(items) => {
                f.write_str("[")?;
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        f.write_str(", ")?
                    }
                    write!(f, "{item}")?
                }
                f.write_str("]")
            }
            Self::Variant(n) => f.write_str(n),
            Self::Outcome(Ok(v)) => write!(f, "Accepted({v})"),
            Self::Outcome(Err(n)) => write!(f, "Rejected({n})"),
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
// Keep resource limits, I/O errors and interpreter faults out of formal evidence.
fn replayable_trap(code: &str) -> bool {
    matches!(
        code,
        "R4001"
            | "R4002"
            | "R4006"
            | "R4101"
            | "R4102"
            | "R4103"
            | "R4104"
            | "R4105"
            | "R4201"
            | "R4301"
    )
}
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
        (op, Decimal(a), Decimal(b)) => match op {
            Lt => Ok(Bool(a < b)),
            Le => Ok(Bool(a <= b)),
            Gt => Ok(Bool(a > b)),
            Ge => Ok(Bool(a >= b)),
            _ => a.arithmetic(op, b, s).map(Decimal),
        },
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
type Observed = std::cell::RefCell<std::collections::BTreeSet<Span>>;
struct Machine<'a> {
    observed: Option<&'a Observed>,
    debug: Option<debug::Trace<'a>>,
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
    fn observe(&self, site: Span) {
        if let Some(trace) = self.observed {
            trace.borrow_mut().insert(site);
        }
    }
    fn first_match(
        &mut self,
        guards: &[(crate::lexer::Token, Expr<Ty>)],
        env: &Env,
        d: usize,
    ) -> Result<Option<usize>> {
        for (i, (_, condition)) in guards.iter().enumerate() {
            self.observe(condition.span);
            self.visit(condition.span, env)?;
            if self.eval(condition, env, d)? == Value::Bool(true) {
                return Ok(Some(i));
            }
        }
        Ok(None)
    }
    fn check_failure(
        &mut self,
        pred: &Expr<Ty>,
        selected: &(crate::lexer::Token, Expr<Ty>),
        env: &Env,
        d: usize,
    ) -> Result<()> {
        self.observe(pred.span);
        self.visit(pred.span, env)?;
        if self.eval(pred, env, d)? == Value::Bool(true) {
            return Ok(());
        }
        let mut err = error("R4104", "runtime", pred.span, "Failure condition violated");
        err.related = Some(selected.1.span);
        err.details = serde_json::json!({"evidence":"Violated","reason":selected.0.text});
        Err(err)
    }
    fn call(&mut self, n: &str, args: Vec<Value>, site: Span, d: usize) -> Result<Value> {
        guard(d, site)?;
        if n == "protect" {
            let [value]: [Value; 1] = args.try_into().map_err(|_| invalid(site))?;
            return Ok(Value::Secret(Protected(Arc::new(value))));
        }
        if n == "len" || n == "get" {
            return match args.as_slice() {
                [Value::List(items)] => Ok(Value::Int(items.len() as i64)),
                [Value::List(items), Value::Int(i)] => {
                    Ok(match usize::try_from(*i).ok().and_then(|i| items.get(i)) {
                        Some(v) => Value::Tag("Some".into(), Some(Arc::new(v.clone()))),
                        None => Value::Tag("None".into(), None),
                    })
                }
                _ => Err(invalid(site)),
            };
        }
        if n == "print" {
            let value = match (self.program.explicit_console(), args.as_slice()) {
                (true, [Value::ConsoleWriter, value]) | (false, [value]) => value,
                _ => return Err(invalid(site)),
            };
            let out: &mut dyn Write = match &mut self.debug {
                Some(trace) => trace.observer,
                None => self.out,
            };
            writeln!(out, "{value}").map_err(|e| error("R4004", "runtime", site, e.to_string()))?;
            return Ok(Value::Unit);
        }
        if let Some(trace) = &mut self.debug {
            trace.frames.push(debug::DebugFrame {
                name: n.trim_start_matches('@').into(),
                ..Default::default()
            });
        }
        let result = self.invoke(n, args, site, d);
        if let Some(trace) = &mut self.debug {
            trace.frames.pop();
        }
        result
    }
    fn invoke(&mut self, n: &str, args: Vec<Value>, site: Span, d: usize) -> Result<Value> {
        let f = self
            .program
            .0
            .functions
            .get(n)
            .ok_or_else(|| invalid(site))?;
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
                self.observe(pred.span);
                self.visit(pred.span, &env)?;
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
                if let Some(i) = self.first_match(&f.branches.rejects, &env, d + 1)? {
                    let selected = &f.branches.rejects[i];
                    for pred in &f.branches.failure {
                        self.check_failure(pred, selected, &env, d + 1)
                            .map_err(|mut err| {
                                if err.code == "R4104" {
                                    err.symbol = Some(n.into())
                                }
                                err
                            })?;
                    }
                    return Ok(Value::Outcome(Err(format!("{n}Error.{}", selected.0.text))));
                }
                let v = self.block(&f.body, &mut env, d + 1)?.unwrap_or(Value::Unit);
                env.insert("result".into(), v);
            }
            for (after, e) in &f.contracts {
                if *after != post {
                    continue;
                }
                self.observe(e.span);
                self.visit(e.span, &env)?;
                if self.eval(e, &env, d + 1)? != Value::Bool(true) {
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
        let result = env.remove("result").unwrap_or(Value::Unit);
        if f.branches.rejects.is_empty() {
            Ok(result)
        } else {
            Ok(Value::Outcome(Ok(Arc::new(result))))
        }
    }
    fn block(&mut self, b: &[Stmt<Ty>], env: &mut Env, d: usize) -> Result<Option<Value>> {
        for s in b {
            self.visit(debug::statement(s), env)?;
            match s {
                Stmt::For(loop_) => {
                    let Value::List(items) = self.eval(&loop_.list, env, d + 1)? else {
                        return Err(invalid(loop_.list.span));
                    };
                    for index in 0..=items.len() {
                        let mut inner = env.clone();
                        if let Some(cursor) = &loop_.cursor {
                            inner.insert(cursor.text.clone(), Value::Int(index as i64));
                        }
                        for pred in &loop_.invariants {
                            self.observe(pred.span);
                            self.visit(pred.span, &inner)?;
                            let checked = self.eval(pred, &inner, d + 1).map_err(|mut err| {
                                err.loop_predicate = Some(pred.span);
                                err.details["index"] = serde_json::json!(index);
                                err.details["length"] = serde_json::json!(items.len());
                                err
                            })?;
                            if checked != Value::Bool(true) {
                                let mut err =
                                    error("R4301", "runtime", pred.span, "Loop invariant violated");
                                err.related = Some(loop_.span);
                                err.loop_predicate = Some(pred.span);
                                err.details = serde_json::json!({"evidence":"Violated","index":index,"length":items.len()});
                                return Err(err);
                            }
                        }
                        let Some(item) = items.get(index) else { break };
                        inner.insert(loop_.item.text.clone(), item.clone());
                        if let Some(value) = self.block(&loop_.body, &mut inner, d + 1)? {
                            return Ok(Some(value));
                        }
                    }
                }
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
    fn step(&self, e: &Expr<Ty>, state: Value, target: &str) -> Result<Value> {
        let s = e.span;
        let Value::Variant(state) = state else {
            return Err(invalid(s));
        };
        let Some((name, from)) = state.rsplit_once('.') else {
            return Err(invalid(s));
        };
        let Some(Kind::Lifecycle(graph)) = self.program.0.domain.kind(e.ty) else {
            return Err(invalid(s));
        };
        self.observe(s);
        if !graph.allows(from, target) {
            let mut failure = error(
                "R4201",
                "runtime",
                s,
                format!("Forbidden transition {from} -> {target}"),
            );
            failure.symbol = Some(name.into());
            failure.details = serde_json::json!({"evidence":"Violated","from":from,"to":target});
            return Err(failure);
        }
        if self.observed.is_some()
            && let Some(&edge) = graph.edges.get(&(from.to_owned(), target.to_owned()))
        {
            self.observe(edge);
        }
        Ok(Value::Variant(format!("{name}.{target}")))
    }
    fn eval(&mut self, e: &Expr<Ty>, env: &Env, d: usize) -> Result<Value> {
        let s = e.span;
        guard(d, s)?;
        match &e.node {
            Node::PrefixCount(xs, check) => {
                let Value::List(items) = self.eval(xs, env, d + 1)? else {
                    return Err(invalid(s));
                };
                let mut local = env.clone();
                for (i, item) in items.iter().enumerate() {
                    local.insert("@item".into(), item.clone());
                    if self.eval(check, &local, d + 1)? == Value::Bool(false) {
                        return Ok(Value::Int(i as i64));
                    }
                }
                Ok(Value::Int(items.len() as i64))
            }
            Node::InState(subject, label) => {
                let Value::Variant(state) = self.eval(subject, env, d + 1)? else {
                    return Err(invalid(s));
                };
                Ok(Value::Bool(
                    state.rsplit('.').next() == Some(label.text.as_str()),
                ))
            }
            Node::Transition(base, target) => {
                let state = self.eval(base, env, d + 1)?;
                self.step(e, state, target)
            }
            Node::Ascribe(..) => Err(invalid(s)),
            Node::Tag(name, arg) => Ok(Value::Tag(
                name.clone(),
                arg.as_ref()
                    .map(|a| self.eval(a, env, d + 1).map(Arc::new))
                    .transpose()?,
            )),
            Node::List(items) => Ok(Value::List(Arc::new(
                items
                    .iter()
                    .map(|a| self.eval(a, env, d + 1))
                    .collect::<Result<_>>()?,
            ))),
            Node::Match(subject, arms) => {
                let (label, payload) = match self.eval(subject, env, d + 1)? {
                    Value::Tag(n, p) => (n, p),
                    Value::Bool(b) => (b.to_string(), None),
                    Value::Variant(n) => (n.rsplit('.').next().unwrap_or_default().into(), None),
                    Value::Outcome(Ok(v)) => ("Ok".into(), Some(v)),
                    Value::Outcome(Err(n)) => ("Err".into(), Some(Arc::new(Value::Variant(n)))),
                    _ => return Err(invalid(s)),
                };
                let arm = arms
                    .iter()
                    .find(|arm| arm.label.text == label)
                    .ok_or_else(|| invalid(s))?;
                if let (Some(n), Some(value)) = (&arm.binding, payload) {
                    let mut inner = env.clone();
                    inner.insert(n.text.clone(), (*value).clone());
                    self.eval(&arm.value, &inner, d + 1)
                } else {
                    self.eval(&arm.value, env, d + 1)
                }
            }
            Node::Decimal(n) => Ok(Value::Decimal(*n)),
            Node::Variant(n) => Ok(Value::Variant(n.clone())),
            Node::Wrap(arg) => {
                let value = self.eval(arg, env, d + 1)?;
                self.validate(e.ty, value, s)
            }
            Node::Bool(b) => Ok(Value::Bool(*b)),
            Node::Int(i) => Ok(Value::Int(*i)),
            Node::Str(t) => Ok(Value::Str(t.clone())),
            Node::Field(base, key) => match self.eval(base, env, d + 1)? {
                Value::Outcome(payload) => match (key.as_str(), payload) {
                    ("accepted", p) => Ok(Value::Bool(p.is_ok())),
                    ("value", Ok(v)) => Ok((*v).clone()),
                    ("error", Err(name)) => Ok(Value::Variant(name)),
                    _ => Err(error(
                        "R4007",
                        "runtime",
                        s,
                        "Inactive outcome field. Check accepted first",
                    )),
                },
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
                (Op::Sub, Value::Int(i)) => self.validate(e.ty, number(i.checked_neg(), s)?, s),
                (Op::Sub, Value::Decimal(i)) => self.validate(
                    e.ty,
                    Value::Decimal(Decimal(0).arithmetic(Op::Sub, i, s)?),
                    s,
                ),
                _ => Err(invalid(s)),
            },
            Node::Binary(op, l, r) => {
                let a = self.eval(l, env, d + 1)?;
                if (*op == Op::And && a == Value::Bool(false))
                    || (*op == Op::Or && a == Value::Bool(true))
                {
                    return Ok(a);
                }
                let result = binary(*op, a, self.eval(r, env, d + 1)?, s)?;
                self.validate(e.ty, result, s)
            }
        }
    }
}
impl Program {
    /// Run the Unit entry point, supplying only capabilities granted at the root.
    pub fn run(&self, out: &mut (impl Write + Send)) -> Result<()> {
        self.execute(out, None)
    }
    fn execute<'a>(
        &'a self,
        out: &'a mut (impl Write + Send),
        debug: Option<debug::Trace<'a>>,
    ) -> Result<()> {
        let Some((entry, main)) = self
            .0
            .functions
            .iter()
            .find(|(n, _)| !n.starts_with('@') && n.rsplit('.').next() == Some("main"))
        else {
            return Err(error(
                "R4000",
                "runtime",
                Span::NONE,
                "Missing main function",
            ));
        };
        let span = main.sig.span;
        let args = if self.explicit_console() {
            vec![Value::ConsoleWriter]
        } else {
            vec![]
        };
        if main.sig.params.len() != args.len()
            || main.sig.output != Ty::Unit
            || !main.branches.rejects.is_empty()
        {
            return Err(error(
                "R4000",
                "runtime",
                span,
                "Expected a non-rejecting fn main() -> Unit",
            ));
        }
        thread::scope(|scope| {
            let worker = thread::Builder::new()
                .stack_size(16 * 1024 * 1024)
                .spawn_scoped(scope, move || {
                    Machine {
                        observed: None,
                        program: self,
                        out,
                        debug,
                    }
                    .call(entry, args, span, 0)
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

impl<'a> Machine<'a> {
    fn validate(&self, ty: Ty, value: Value, site: Span) -> Result<Value> {
        if let Some(Kind::Refined { checks, .. }) = self.program.0.domain.kind(ty) {
            for check in checks {
                self.observe(check.span);
                let ok = match (&check.kind, &value) {
                    (Bound::Minimum(m), Value::Int(i) | Value::Decimal(Decimal(i))) => i >= m,
                    (Bound::Maximum(m), Value::Int(i) | Value::Decimal(Decimal(i))) => i <= m,
                    (Bound::Precision(p), Value::Decimal(Decimal(i))) => i % 10i64.pow(6 - p) == 0,
                    (Bound::Nonempty, Value::Str(t)) => !t.is_empty(),
                    (Bound::Length(max), Value::Str(t)) => t.chars().count() <= *max,
                    _ => return Err(invalid(site)),
                };
                if !ok {
                    let mut e = error("R4105", "runtime", check.span, "Value constraint violated");
                    e.related = Some(site);
                    e.details = serde_json::json!({"evidence":"Violated"});
                    return Err(e);
                }
            }
        }
        Ok(value)
    }

    fn case(&mut self, case: &Case<Ty>, observed: Option<&'a Observed>) -> Result<()> {
        let mut env = Env::new();
        let mut args = vec![];
        for (name, expr) in &case.given {
            let value = self.eval(expr, &env, 0)?;
            env.insert(name.text.clone(), value.clone());
            args.push(value)
        }
        let name = &case.operation.text;
        self.observed = observed;
        let result = self.call(name, args, case.name.span, 0)?;
        self.observed = None;
        match (&case.rejection, result) {
            (Some(reason), Value::Outcome(Err(actual)))
                if actual == format!("{name}Error.{}", reason.text) => {}
            (_, Value::Outcome(Err(actual))) => {
                return Err(error(
                    "T5001",
                    "test",
                    case.name.span,
                    format!("Unexpected rejection {actual}"),
                ));
            }
            (Some(reason), _) => {
                return Err(error(
                    "T5001",
                    "test",
                    reason.span,
                    format!("Expected rejection {}", reason.text),
                ));
            }
            (None, Value::Outcome(Ok(value))) => {
                env.insert(case.alias.clone(), (*value).clone());
            }
            (None, value) => {
                env.insert(case.alias.clone(), value);
            }
        }
        for pred in &case.expected {
            if self.eval(pred, &env, 0)? != Value::Bool(true) {
                let mut failure = error("T5002", "test", pred.span, "Expectation failed");
                failure.related = Some(case.name.span);
                failure.details = serde_json::json!({"evidence":"Violated"});
                return Err(failure);
            }
        }
        Ok(())
    }
}
impl Program {
    /// Run declared cases without calling main. Collect every failure in source order.
    pub fn test(&self, sources: &crate::Sources) -> Result<serde_json::Value> {
        self.run_cases(sources, false)
    }

    /// Run cases and record reached check sites only while invoking the operation under test.
    pub fn observed_tests(&self, sources: &crate::Sources) -> Result<serde_json::Value> {
        self.run_cases(sources, true)
    }

    fn run_cases(&self, sources: &crate::Sources, observe: bool) -> Result<serde_json::Value> {
        thread::scope(|scope| {
            let worker = thread::Builder::new()
                .stack_size(16 * 1024 * 1024)
                .spawn_scoped(scope, || self.case_report(sources, observe))
                .map_err(|e| error("R4004", "test", Span::NONE, e.to_string()))?;
            worker.join().map_err(|_| invalid(Span::NONE))
        })
    }

    fn case_report(&self, sources: &crate::Sources, observe: bool) -> serde_json::Value {
        let mut results = vec![];
        let mut failed = 0;
        for case in &self.0.cases {
            let mut output = std::io::sink();
            let observed = observe.then(Observed::default);
            let failure = Machine {
                observed: None,
                debug: None,
                program: self,
                out: &mut output,
            }
            .case(case, observed.as_ref())
            .err();
            if failure.is_some() {
                failed += 1;
            }
            let mut row = serde_json::json!({
                "operation": case.operation.text,
                "case": case.name.text,
                "location": sources.location(case.name.span),
                "status": if failure.is_some() { "Failed" } else { "Tested" },
                "staticUnchangedInputs": case.unchanged.iter().map(|t| &t.text).collect::<Vec<_>>(),
                "diagnostic": failure.map(|e| e.json(sources))
            });
            if let Some(checks) = observed {
                row["observed"] = serde_json::Value::Array(
                    checks
                        .into_inner()
                        .into_iter()
                        .map(|site| sources.location(site))
                        .collect(),
                );
            }
            results.push(row);
        }
        serde_json::json!({
            "schemaVersion": 1,
            "total": results.len(),
            "failed": failed,
            "cases": results
        })
    }
}

#[test]
fn runtime_print_requires_the_host_writer_when_granted() {
    let files = crate::binding::pair(
        "architecture Test\n    layer Entry\n        modules app\n        dependencies none\n        effects Console.Write\n    composition root app\n        grant Console.Write to main",
        "module app\nfn main(out:ConsoleWriter)->Unit effects [Console.Write]{}",
    );
    let program = crate::check(&files).unwrap();
    let mut buffer = vec![];
    let mut machine = Machine {
        observed: None,
        debug: None,
        program: &program,
        out: &mut buffer,
    };
    for args in [vec![Value::Int(7)], vec![Value::Bool(true), Value::Int(7)]] {
        assert_eq!(
            machine.call("print", args, Span::NONE, 0).unwrap_err().code,
            "R4099"
        );
    }
    assert!(buffer.is_empty());
}

#[test]
fn protected_payloads_never_render_or_enter_replay_models() {
    let payload = Value::Secret(Protected(Arc::new(Value::Str("private fixture".into()))));
    let nested = Value::List(Arc::new(vec![payload]));
    assert_eq!(nested.to_string(), "[<protected>]");
    assert!(!format!("{nested:?}").contains("private fixture"));
    assert!(nested.model_json().is_none());
}

impl Value {
    fn model_json(&self) -> Option<serde_json::Value> {
        use serde_json::json;
        Some(match self {
            Self::Int(n) => json!(n),
            Self::Bool(b) => json!(b),
            Self::Variant(n) => json!(n),
            Self::List(items) => serde_json::Value::Array(
                items.iter().map(Value::model_json).collect::<Option<_>>()?,
            ),
            Self::Decimal(n) => json!(n.to_string()),
            Self::Entity(_, fields) => {
                let mut record = serde_json::Map::new();
                for (n, v) in fields.iter() {
                    record.insert(n.clone(), v.model_json()?);
                }
                serde_json::Value::Object(record)
            }
            _ => return None,
        })
    }
}
impl Machine<'_> {
    fn model_inputs(
        &mut self,
        f: &crate::ir::Function,
        args: &[crate::proof::Scalar],
    ) -> Option<(Env, serde_json::Value)> {
        let mut env = Env::new();
        let mut inputs = serde_json::Map::new();
        let mut leaves = args.iter();
        for (name, ty) in &f.sig.params {
            let value = self.decode(*ty, &mut leaves)?;
            inputs.insert(name.clone(), value.model_json()?);
            env.insert(name.clone(), value);
        }
        if leaves.next().is_some() {
            return None;
        }
        Some((env, serde_json::Value::Object(inputs)))
    }
    fn decode(
        &mut self,
        ty: Ty,
        leaves: &mut std::slice::Iter<'_, crate::proof::Scalar>,
    ) -> Option<Value> {
        use crate::proof::Scalar;
        if let Some(element) = self.program.0.lists.get(&ty) {
            let Scalar::Int(length) = *leaves.next()? else {
                return None;
            };
            let count = usize::try_from(length).ok()?;
            if count > crate::proof::REPLAY_ITEMS {
                return None;
            }
            let values = (0..count)
                .map(|_| self.decode(*element, leaves))
                .collect::<Option<Vec<_>>>()?;
            for _ in count..crate::proof::REPLAY_ITEMS {
                leaves.next()?;
            }
            return Some(Value::List(Arc::new(values)));
        }
        if matches!(ty, Ty::Entity(_)) {
            let (name, f) = self.program.constructor(ty).ok()?;
            let args = f
                .sig
                .params
                .iter()
                .map(|(_, ty)| self.decode(*ty, leaves))
                .collect::<Option<Vec<_>>>()?;
            return self.call(name, args, f.sig.span, 0).ok();
        }
        let domain = &self.program.0.domain;
        let v = match (domain.base(ty), *leaves.next()?) {
            (Ty::Int, Scalar::Int(n)) => Value::Int(n),
            (Ty::Bool, Scalar::Bool(b)) => Value::Bool(b),
            (Ty::Decimal, Scalar::Int(n)) => Value::Decimal(Decimal(n)),
            (Ty::Named(_), Scalar::Int(index)) => {
                let label = domain
                    .labels(ty)?
                    .iter()
                    .nth(usize::try_from(index).ok()?)?;
                let (name, _) = domain.names.iter().find(|(_, t)| **t == ty)?;
                Value::Variant(format!("{name}.{label}"))
            }
            _ => return None,
        };
        self.validate(ty, v, Span::NONE).ok()
    }
}
impl Program {
    pub(crate) fn caller_inputs(
        &self,
        f: &crate::ir::Function,
        args: &[crate::proof::Scalar],
    ) -> Option<serde_json::Value> {
        let mut sink = std::io::sink();
        let mut machine = Machine {
            observed: None,
            debug: None,
            program: self,
            out: &mut sink,
        };
        Some(machine.model_inputs(f, args)?.1)
    }
    /// Validate the solver-projected source through the same graph check as
    /// normal execution. The caller itself, including main, is never invoked.
    pub(crate) fn replay_transition(
        &self,
        e: &Expr<Ty>,
        source: crate::proof::Scalar,
        expected_from: Option<&str>,
        sources: &crate::Sources,
    ) -> Option<serde_json::Value> {
        use serde_json::json;
        let Node::Transition(_, target) = &e.node else {
            return None;
        };
        let mut sink = std::io::sink();
        let mut machine = Machine {
            observed: None,
            debug: None,
            program: self,
            out: &mut sink,
        };
        let state = machine.decode(e.ty, &mut std::slice::from_ref(&source).iter())?;
        let Value::Variant(name) = &state else {
            return None;
        };
        let (family, from) = name.rsplit_once('.')?;
        let mut w = json!({"replayed":true, "inputs":{"state":name}, "from":from, "to":target,
                            "call":sources.location(e.span)});
        match (expected_from, machine.step(e, state.clone(), target)) {
            (Some(expected), Ok(Value::Variant(result)))
                if expected == from && result == format!("{family}.{target}") =>
            {
                w["result"] = json!(result);
            }
            (None, Err(err)) if err.code == "R4201" => {
                w["code"] = json!(err.code);
                w["trap"] = err.json(sources);
            }
            _ => return None,
        }
        Some(w)
    }

    pub(crate) fn replay_iteration(
        &self,
        f: &crate::ir::Function,
        pred: Span,
        args: &[crate::proof::Scalar],
        sources: &crate::Sources,
    ) -> Option<serde_json::Value> {
        let mut sink = std::io::sink();
        let mut machine = Machine {
            observed: None,
            debug: None,
            program: self,
            out: &mut sink,
        };
        let (mut env, inputs) = machine.model_inputs(f, args)?;
        for (post, e) in &f.contracts {
            if !post && machine.eval(e, &env, 1).ok()? != Value::Bool(true) {
                return None;
            }
        }
        if machine
            .first_match(&f.branches.rejects, &env, 1)
            .ok()?
            .is_some()
        {
            return None;
        }
        let err = machine.block(&f.body, &mut env, 1).err()?;
        if err.loop_predicate != Some(pred) || !replayable_trap(err.code) {
            return None;
        }
        Some(
            serde_json::json!({"inputs":inputs,"index":err.details["index"],"length":err.details["length"],
            "code":err.code,"trap":err.json(sources),"replayed":true}),
        )
    }

    pub(crate) fn replay_constraint(
        &self,
        ty: Ty,
        index: usize,
        args: &[crate::proof::Scalar],
        site: Span,
        sources: &crate::Sources,
    ) -> Option<serde_json::Value> {
        let [crate::proof::Scalar::Int(raw)] = args else {
            return None;
        };
        let Kind::Refined { base, checks } = self.0.domain.kind(ty)? else {
            return None;
        };
        let value = match base {
            Ty::Int => Value::Int(*raw),
            Ty::Decimal => Value::Decimal(Decimal(*raw)),
            _ => return None,
        };
        let mut sink = std::io::sink();
        let machine = Machine {
            observed: None,
            debug: None,
            program: self,
            out: &mut sink,
        };
        let err = machine.validate(ty, value.clone(), site).err()?;
        let diagnostic = err.json(sources);
        if err.code != "R4105" || diagnostic["location"] != sources.location(checks[index].span) {
            return None;
        }
        Some(
            serde_json::json!({"replayed":true,"code":err.code,"inputs":{"value":value.model_json()?},"trap":diagnostic}),
        )
    }

    /// Re-evaluate the exact rejection prefix. A guard witness confirms dispatch
    /// only. A failure witness tests one clause on the original input snapshot.
    pub(crate) fn replay_branch(
        &self,
        f: &crate::ir::Function,
        branch: crate::proof::Branch,
        args: &[crate::proof::Scalar],
        sources: &crate::Sources,
        violation: bool,
    ) -> Option<serde_json::Value> {
        use crate::proof::Branch;
        use serde_json::json;
        let mut sink = std::io::sink();
        let mut machine = Machine {
            observed: None,
            debug: None,
            program: self,
            out: &mut sink,
        };
        let (env, inputs) = machine.model_inputs(f, args)?;
        for (post, e) in &f.contracts {
            if !post && machine.eval(e, &env, 1).ok()? != Value::Bool(true) {
                return None;
            }
        }
        let guards = &f.branches.rejects;
        let (index, e) = match branch {
            Branch::Reject(i) => {
                if machine.first_match(&guards[..i], &env, 1).ok()?.is_some() {
                    return None;
                }
                (i, &guards[i].1)
            }
            Branch::Failure(i) => {
                let first = machine.first_match(guards, &env, 1).ok()??;
                (first, &f.branches.failure[i])
            }
        };
        let (reason, guard) = &guards[index];
        let mut w = json!({"inputs":inputs,"replayed":true,"guardIndex":index+1,"guard":sources.location(guard.span)});
        let fault = match branch {
            Branch::Reject(_) => match machine.eval(e, &env, 1) {
                Ok(Value::Bool(true)) if !violation => {
                    w["reason"] = json!(reason.text);
                    return Some(w);
                }
                Err(err) if violation => err,
                _ => return None,
            },
            Branch::Failure(_) if violation => {
                w["reason"] = json!(reason.text);
                machine.check_failure(e, &guards[index], &env, 1).err()?
            }
            _ => return None,
        };
        if !replayable_trap(fault.code) {
            return None;
        }
        w["code"] = json!(fault.code);
        w["trap"] = fault.json(sources);
        Some(w)
    }

    // Replay one translated obligation. Earlier exit predicates must not mask
    // this predicate. A site witness checks only the projected argument tuple.
    pub(crate) fn replay(
        &self,
        f: &crate::ir::Function,
        index: usize,
        args: &[crate::proof::Scalar],
        sources: &crate::Sources,
    ) -> Option<serde_json::Value> {
        use serde_json::json;
        let (post, predicate) = f.contracts.get(index)?;
        let mut sink = std::io::sink();
        let mut machine = Machine {
            observed: None,
            debug: None,
            program: self,
            out: &mut sink,
        };
        let (mut env, inputs) = machine.model_inputs(f, args)?;
        if *post {
            for (after, e) in &f.contracts {
                if !after && machine.eval(e, &env, 1).ok()? != Value::Bool(true) {
                    return None;
                }
            }
            for (_, pred) in &f.branches.rejects {
                if machine.eval(pred, &env, 1).ok()? != Value::Bool(false) {
                    return None;
                }
            }
        }
        let mut witness = json!({"inputs":inputs,"replayed":true});
        let mut evaluate = || -> Result<Value> {
            if *post {
                let result = machine
                    .block(&f.body, &mut env, 1)?
                    .ok_or_else(|| invalid(f.sig.span))?;
                witness["result"] = result.model_json().ok_or_else(|| invalid(f.sig.span))?;
                env.insert("result".into(), result);
            }
            machine.eval(predicate, &env, 1)
        };
        match evaluate() {
            Ok(Value::Bool(false)) => {
                witness["code"] = json!(if f.constructor {
                    "R4103"
                } else if *post {
                    "R4102"
                } else {
                    "R4101"
                })
            }
            Err(err) if replayable_trap(err.code) => {
                witness["code"] = json!(err.code);
                witness["trap"] = err.json(sources);
            }
            _ => return None,
        }
        Some(witness)
    }
}
