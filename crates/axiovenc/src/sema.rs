use crate::{Result, Span, error, ir::*, lexer::Token, tree::*};
use std::collections::{BTreeMap, BTreeSet};
pub type Symbols = BTreeMap<String, Signature>;
type Scope = BTreeMap<String, Ty>;
#[derive(Default)]
pub struct Types {
    names: BTreeMap<String, usize>,
    fields: Vec<BTreeMap<String, Ty>>,
}
impl Types {
    pub fn collect(decls: &BTreeMap<String, Decl>) -> Result<Self> {
        let mut types = Self::default();
        let entities: Vec<_> = decls.values().filter(|d| d.role == Role::Entity).collect();
        for (i, d) in entities.iter().enumerate() {
            if matches!(d.name.text.as_str(), "Int" | "String" | "Bool" | "Unit") {
                return Err(error(
                    "E2002",
                    "types",
                    d.name.span,
                    "Cannot redefine a built-in type",
                ));
            }
            types.names.insert(d.name.text.clone(), i);
        }
        for d in &entities {
            let fields = types.signature(d)?.params.into_iter().collect();
            types.fields.push(fields);
        }
        // A finite immutable value requires a finite layout.
        let mut ready = BTreeSet::new();
        for _ in 0..64 {
            let mut next = ready.clone();
            for (i, fields) in types.fields.iter().enumerate() {
                if fields
                    .values()
                    .all(|t| !matches!(t,Ty::Entity(j) if !ready.contains(j)))
                {
                    next.insert(i);
                }
            }
            if next == ready {
                break;
            }
            ready = next;
        }
        if let Some((_, d)) = entities
            .iter()
            .enumerate()
            .find(|(i, _)| !ready.contains(i))
        {
            return Err(error(
                "E2010",
                "types",
                d.name.span,
                "Recursive entity or layout deeper than 64 levels",
            ));
        }
        Ok(types)
    }
    fn ty(&self, t: &Token) -> Result<Ty> {
        match t.text.as_str() {
            "Int" => Ok(Ty::Int),
            "String" => Ok(Ty::String),
            "Bool" => Ok(Ty::Bool),
            "Unit" => Ok(Ty::Unit),
            n => self
                .names
                .get(n)
                .copied()
                .map(Ty::Entity)
                .ok_or_else(|| error("E2001", "types", t.span, format!("Unknown type {n}"))),
        }
    }
    pub fn signature(&self, d: &Decl) -> Result<Signature> {
        let mut seen = BTreeSet::new();
        let mut params = vec![];
        for (n, t) in &d.args {
            if !seen.insert(&n.text) {
                return Err(error("E2002", "resolution", n.span, "Duplicate parameter"));
            }
            params.push((n.text.clone(), self.ty(t)?))
        }
        Ok(Signature {
            params,
            output: self.ty(&d.output)?,
            span: d.name.span,
            console: false,
        })
    }
}
impl Types {
    fn describe(&self, t: Ty) -> String {
        match t {
            Ty::Entity(id) => self
                .names
                .iter()
                .find(|(_, i)| **i == id)
                .map(|(n, _)| n.clone())
                .unwrap_or_default(),
            _ => format!("{t:?}"),
        }
    }
    fn expect(&self, span: Span, actual: Ty, want: Ty) -> Result<()> {
        if actual != want {
            return Err(error(
                "E2003",
                "types",
                span,
                format!(
                    "Expected {}, found {}",
                    self.describe(want),
                    self.describe(actual)
                ),
            ));
        }
        Ok(())
    }
}
pub struct Checker<'a> {
    symbols: &'a Symbols,
    types: &'a Types,
    scopes: Vec<Scope>,
    output: Ty,
}
impl<'a> Checker<'a> {
    pub fn new(symbols: &'a Symbols, sig: &Signature, types: &'a Types) -> Self {
        Self {
            symbols,
            types,
            scopes: vec![sig.params.iter().cloned().collect()],
            output: sig.output,
        }
    }
    fn expr(&self, e: Expr) -> Result<Expr<Ty>> {
        use Op::*;
        let span = e.span;
        let (node, ty) = match e.node {
            Node::Int(i) => (Node::Int(i), Ty::Int),
            Node::Bool(b) => (Node::Bool(b), Ty::Bool),
            Node::Str(s) => (Node::Str(s), Ty::String),
            Node::Name(n) => {
                let t = self
                    .scopes
                    .iter()
                    .rev()
                    .find_map(|s| s.get(&n))
                    .copied()
                    .ok_or_else(|| {
                        error("E2004", "resolution", span, format!("Unknown binding {n}"))
                    })?;
                (Node::Name(n), t)
            }
            Node::Field(base, key) => {
                let base = self.expr(*base)?;
                let Ty::Entity(id) = base.ty else {
                    return Err(error(
                        "E2008",
                        "types",
                        span,
                        "Field access requires an entity",
                    ));
                };
                let field = self
                    .types
                    .fields
                    .get(id)
                    .and_then(|fields| fields.get(&key))
                    .copied()
                    .ok_or_else(|| error("E2008", "types", span, format!("Unknown field {key}")))?;
                (Node::Field(Box::new(base), key), field)
            }
            Node::Call(n, args) => {
                let sig = if n == "print" {
                    None
                } else {
                    Some(self.symbols.get(&n).ok_or_else(|| {
                        if let Some(name) = n.strip_prefix('@') {
                            error(
                                "E2009",
                                "resolution",
                                span,
                                format!("Unknown concept {name}"),
                            )
                        } else {
                            error("E2005", "resolution", span, format!("Unknown function {n}"))
                        }
                    })?)
                };
                let arity = sig.map_or(1, |s| s.params.len());
                if arity != args.len() {
                    return Err(error(
                        "E2006",
                        "types",
                        span,
                        if let Some(name) = n.strip_prefix('@') {
                            format!(
                                "Concept {name} expects {} additional inputs, found {}",
                                arity.saturating_sub(1),
                                args.len().saturating_sub(1)
                            )
                        } else {
                            format!("{n} expects {arity} arguments, found {}", args.len())
                        },
                    ));
                }
                let args = args
                    .into_iter()
                    .map(|a| self.expr(a))
                    .collect::<Result<Vec<_>>>()?;
                if let Some(s) = sig {
                    for (a, (_, t)) in args.iter().zip(&s.params) {
                        self.types.expect(a.span, a.ty, *t)?
                    }
                }
                (Node::Call(n, args), sig.map_or(Ty::Unit, |s| s.output))
            }
            Node::Unary(op, x) => {
                let x = self.expr(*x)?;
                let t = if op == Not { Ty::Bool } else { Ty::Int };
                self.types.expect(x.span, x.ty, t)?;
                (Node::Unary(op, Box::new(x)), t)
            }
            Node::Binary(op, l, r) => {
                let l = self.expr(*l)?;
                let r = self.expr(*r)?;
                let (arg, out) = match op {
                    Eq | Ne => (l.ty, Ty::Bool),
                    And | Or => (Ty::Bool, Ty::Bool),
                    Lt | Le | Gt | Ge => (Ty::Int, Ty::Bool),
                    _ => (Ty::Int, Ty::Int),
                };
                self.types.expect(l.span, l.ty, arg)?;
                self.types.expect(r.span, r.ty, arg)?;
                (Node::Binary(op, Box::new(l), Box::new(r)), out)
            }
        };
        Ok(Expr { span, node, ty })
    }
    pub fn body(&mut self, stmts: Vec<Stmt>, span: Span) -> Result<Vec<Stmt<Ty>>> {
        let (body, returns) = self.block(stmts)?;
        if !returns && self.output != Ty::Unit {
            return Err(error(
                "E2007",
                "types",
                span,
                "Missing return on some paths",
            ));
        }
        Ok(body)
    }
    fn branch(&mut self, b: Vec<Stmt>) -> Result<(Vec<Stmt<Ty>>, bool)> {
        self.scopes.push(Scope::new());
        let r = self.block(b);
        self.scopes.pop();
        r
    }
    fn block(&mut self, b: Vec<Stmt>) -> Result<(Vec<Stmt<Ty>>, bool)> {
        let mut returns = false;
        let mut out = vec![];
        for s in b {
            out.push(match s {
                Stmt::Let(n, e) => {
                    let e = self.expr(e)?;
                    if self
                        .scopes
                        .last_mut()
                        .is_none_or(|s| s.insert(n.text.clone(), e.ty).is_some())
                    {
                        return Err(error(
                            "E2002",
                            "resolution",
                            n.span,
                            format!("Duplicate binding {}", n.text),
                        ));
                    }
                    Stmt::Let(n, e)
                }
                Stmt::Return(span, e) => {
                    let e = e.map(|x| self.expr(x)).transpose()?;
                    self.types.expect(
                        e.as_ref().map_or(span, |x| x.span),
                        e.as_ref().map_or(Ty::Unit, |x| x.ty),
                        self.output,
                    )?;
                    returns = true;
                    Stmt::Return(span, e)
                }
                Stmt::Eval(e) => Stmt::Eval(self.expr(e)?),
                Stmt::If(c, a, b) => {
                    let c = self.expr(c)?;
                    self.types.expect(c.span, c.ty, Ty::Bool)?;
                    let (a, ra) = self.branch(a)?;
                    let (b, rb) = self.branch(b)?;
                    returns |= ra && rb;
                    Stmt::If(c, a, b)
                }
            })
        }
        Ok((out, returns))
    }
}
#[test]
fn types() {
    fn check(s: &str) -> Result<()> {
        let mut files = crate::Sources::default();
        files.add("x".into(), s.into());
        let id = files.files().next().unwrap().0;
        let d = crate::parser::parse(crate::lexer::lex(id, s)?)?
            .pop()
            .unwrap();
        let types = Types::default();
        let sig = types.signature(&d)?;
        let symbols = Symbols::from([(d.name.text, sig)]);
        let mut checker = Checker::new(&symbols, symbols.values().next().unwrap(), &types);
        checker.body(d.body, d.name.span)?;
        Ok(())
    }
    check("fn f(x:Int)->Int{if x>0 {return x;} else {return -x;}}").unwrap();
    for (body, code) in [
        ("return y;", "E2004"),
        ("return false;", "E2003"),
        ("return f();", "E2006"),
        ("return f(true);", "E2003"),
        ("if true{return 1;}", "E2007"),
        ("let x=2;return x;", "E2002"),
        ("if true{let y=2;}return y;", "E2004"),
        ("return g();", "E2005"),
    ] {
        assert_eq!(
            check(&format!("fn f(x:Int)->Int{{{body}}}"))
                .unwrap_err()
                .code,
            code
        )
    }
}
impl Checker<'_> {
    pub fn predicate(&mut self, post: bool, e: Expr) -> Result<Expr<Ty>> {
        if post {
            self.scopes
                .push(Scope::from([("result".into(), self.output)]))
        }
        let checked = self.expr(e)?;
        if post {
            self.scopes.pop();
        }
        self.types.expect(checked.span, checked.ty, Ty::Bool)?;
        Ok(checked)
    }
}
