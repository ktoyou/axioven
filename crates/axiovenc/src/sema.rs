use crate::domain::{Domain, Kind};
use crate::{Result, Span, error, ir::*, lexer::Token, tree::*};
use std::collections::{BTreeMap, BTreeSet};
pub type Symbols = BTreeMap<String, Signature>;
type Scope = BTreeMap<String, Ty>;
#[derive(Default)]
pub struct Types {
    pub console_grant: Option<Span>,
    pub domain: Domain,
    pub outcomes: BTreeMap<String, Ty>,
    pub names: BTreeMap<String, usize>,
    pub generic: crate::generics::GenericTypes,
    pub fields: Vec<BTreeMap<String, Ty>>,
}
impl Types {
    pub fn collect(
        decls: &BTreeMap<String, Decl>,
        domain: Domain,
        sums: &[Decl],
        console_grant: Option<Span>,
    ) -> Result<Self> {
        let mut types = Self {
            console_grant,
            domain,
            ..Self::default()
        };
        for d in decls.values() {
            if types.domain.names.contains_key(&d.name.text)
                || sums.iter().any(|sum| sum.name.text == d.name.text)
            {
                return Err(error(
                    "E2002",
                    "types",
                    d.name.span,
                    "Type name already in use",
                ));
            }
        }
        let entities: Vec<_> = decls.values().filter(|d| d.role == Role::Entity).collect();
        for (i, d) in entities.iter().enumerate() {
            if matches!(
                d.name.text.as_str(),
                "Int" | "String" | "Bool" | "Unit" | "Decimal" | "List"
            ) {
                return Err(error(
                    "E2002",
                    "types",
                    d.name.span,
                    "Cannot redefine a built-in type",
                ));
            }
            types.names.insert(d.name.text.clone(), i);
            if !d.params.is_empty() {
                types
                    .generic
                    .arity
                    .insert(d.name.text.clone(), d.params.len());
            }
        }
        types.register_sums(sums)?;
        for d in &entities {
            let fields = types.signature(d)?.params.into_iter().collect();
            types.fields.push(fields);
        }
        let mut dependencies = vec![];
        for fields in &types.fields {
            let mut deps = BTreeSet::new();
            for ty in fields.values() {
                types.layout_dependencies(*ty, &mut deps)
            }
            dependencies.push(deps)
        }
        // A finite immutable value requires a finite layout.
        let mut ready = BTreeSet::new();
        for _ in 0..64 {
            let mut next = ready.clone();
            for (i, deps) in dependencies.iter().enumerate() {
                if deps.is_subset(&ready) {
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
    fn layout_dependencies(&self, ty: Ty, deps: &mut BTreeSet<usize>) {
        if let Ty::Entity(i) = ty {
            deps.insert(i);
        }
        if let Some((name, args)) = self.generic.shape(ty)
            && let Some(i) = self.names.get(&name)
        {
            deps.insert(*i);
            for t in args {
                self.layout_dependencies(t, deps)
            }
        }
    }
    pub fn simple(&self, name: &str, span: Span) -> Result<Ty> {
        match name {
            "Decimal" => Ok(Ty::Decimal),
            "Int" => Ok(Ty::Int),
            "String" => Ok(Ty::String),
            "Bool" => Ok(Ty::Bool),
            "Unit" => Ok(Ty::Unit),
            "ConsoleWriter" if self.console_grant.is_some() => Ok(Ty::ConsoleWriter),
            "ConsoleWriter" => Err(error(
                "E3201",
                "capabilities",
                span,
                "ConsoleWriter requires a Console.Write grant at the composition root",
            )),
            n => self
                .domain
                .names
                .get(n)
                .copied()
                .or_else(|| self.names.get(n).copied().map(Ty::Entity))
                .ok_or_else(|| error("E2001", "types", span, format!("Unknown type {n}"))),
        }
    }
    pub fn signature(&self, d: &Decl) -> Result<Signature> {
        crate::generics::validate_params(d)?;
        let mut seen = BTreeSet::new();
        let mut params = vec![];
        for (n, t) in &d.args {
            if !seen.insert(&n.text) {
                return Err(error("E2002", "resolution", n.span, "Duplicate parameter"));
            }
            params.push((n.text.clone(), self.type_token(t, &d.params)?))
        }
        Ok(Signature {
            params,
            generics: d.params.clone(),
            output: if d.role == Role::Entity && !d.params.is_empty() {
                self.generic.apply(
                    &d.name.text,
                    (0..d.params.len()).map(Ty::Param).collect(),
                    d.name.span,
                )?
            } else {
                self.type_token(&d.output, &d.params)?
            },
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
            Ty::Named(_) => self
                .domain
                .names
                .iter()
                .find(|(_, ty)| **ty == t)
                .map(|(n, _)| n.clone())
                .unwrap_or_default(),
            Ty::Applied(_) => self
                .generic
                .shape(t)
                .map(|(name, args)| {
                    format!(
                        "{}<{}>",
                        name,
                        args.into_iter()
                            .map(|a| self.describe(a))
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                })
                .unwrap_or_default(),
            _ => format!("{t:?}"),
        }
    }
    pub fn expect(&self, span: Span, actual: Ty, want: Ty) -> Result<()> {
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
#[derive(Clone)]
pub struct Checker<'a> {
    pub(super) symbols: &'a Symbols,
    pub(super) parameters: Vec<Token>,
    pub(super) types: &'a Types,
    pub(super) scopes: Vec<Scope>,
    pub implicit_receiver: bool,
    output: Ty,
}
impl<'a> Checker<'a> {
    pub fn new(symbols: &'a Symbols, sig: &Signature, types: &'a Types) -> Self {
        Self {
            symbols,
            parameters: sig.generics.clone(),
            types,
            implicit_receiver: false,
            scopes: vec![sig.params.iter().cloned().collect()],
            output: sig.output,
        }
    }
    pub fn fixture(&self, e: Expr, want: Ty) -> Result<Expr<Ty>> {
        Self {
            symbols: self.symbols,
            parameters: vec![],
            types: self.types,
            implicit_receiver: false,
            scopes: vec![],
            output: Ty::Unit,
        }
        .contextual(e, Some(want))
    }
    pub fn bind_local(&mut self, n: String, t: Ty) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(n, t);
        }
    }
    pub fn expr(&self, e: Expr) -> Result<Expr<Ty>> {
        self.contextual(e, None)
    }
    pub fn contextual(&self, e: Expr, want: Option<Ty>) -> Result<Expr<Ty>> {
        use Op::*;
        let span = e.span;
        let (node, ty) = match e.node {
            Node::Ascribe(t, inner) => {
                let ty = self.types.type_token(&t, &self.parameters)?;
                let checked = self.contextual(*inner, Some(ty))?;
                self.types.expect(span, checked.ty, ty)?;
                return Ok(checked);
            }
            Node::List(items) => return self.collection(items, want, span),
            Node::Match(subject, arms) => return self.match_expr(*subject, arms, want, span),
            Node::PrefixCount(xs, check) => {
                let xs = self.expr(*xs)?;
                let element = self.element(xs.ty, xs.span)?;
                let mut local = self.clone();
                local.scopes.push(Scope::from([("@item".into(), element)]));
                let check = local.predicate(false, *check)?;
                (Node::PrefixCount(Box::new(xs), Box::new(check)), Ty::Int)
            }
            Node::InState(subject, label) => {
                let subject = self.expr(*subject)?;
                let Some(Kind::Lifecycle(graph)) = self.types.domain.kind(subject.ty) else {
                    return Err(crate::lifecycle::invalid(
                        subject.span,
                        "Expected a lifecycle value",
                    ));
                };
                if !graph.states.contains(&label.text) {
                    return Err(crate::lifecycle::invalid(
                        label.span,
                        format!("Unknown state {}", label.text),
                    ));
                }
                (Node::InState(Box::new(subject), label), Ty::Bool)
            }
            Node::Transition(..) | Node::Tag(..) | Node::Variant(_) | Node::Wrap(_) => {
                return Err(error(
                    "E2003",
                    "types",
                    span,
                    "Unexpected lowered expression",
                ));
            }
            Node::Decimal(i) => (Node::Decimal(i), Ty::Decimal),
            Node::Int(i) => (Node::Int(i), Ty::Int),
            Node::Bool(b) => (Node::Bool(b), Ty::Bool),
            Node::Str(s) => (Node::Str(s), Ty::String),
            Node::Name(n) => {
                if n == "None" && !self.scopes.iter().any(|scope| scope.contains_key(&n)) {
                    return self.tag("Option", "None", vec![], want, span);
                }
                if self.implicit_receiver && !self.scopes.iter().any(|scope| scope.contains_key(&n))
                {
                    let base = Expr {
                        node: Node::Name("self".into()),
                        span,
                        ty: (),
                    };
                    return self.expr(Expr {
                        // A possible enum qualifier was resolved before type checking.
                        // Implicit fields belong to the receiver in its original spelling.
                        node: Node::Field(
                            Box::new(base),
                            n.rsplit('.').next().unwrap_or(&n).to_owned(),
                        ),
                        span,
                        ty: (),
                    });
                }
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
                if let Node::Name(n) = &base.node
                    && !self.scopes.iter().any(|scope| scope.contains_key(n))
                    && let Some(&ty) = self.types.domain.names.get(n)
                    && let Some(Kind::Enumeration(members)) = self.types.domain.kind(ty)
                {
                    if !members.contains(&key) {
                        return Err(error(
                            "E2012",
                            "types",
                            span,
                            format!("Unknown variant {n}.{key}"),
                        ));
                    }
                    return Ok(Expr {
                        span,
                        ty,
                        node: Node::Variant(format!("{n}.{key}")),
                    });
                }
                if let Node::Name(n) = &base.node
                    && self.types.generic.variants.contains_key(n)
                    && !self.scopes.iter().any(|scope| scope.contains_key(n))
                {
                    return self.tag(n, &key, vec![], want, span);
                }
                let base = self.expr(*base)?;
                let field = match base.ty {
                    Ty::Applied(_) => {
                        if let Some((n, args)) = self.types.generic.shape(base.ty)
                            && let Some(t) = self
                                .types
                                .names
                                .get(&n)
                                .and_then(|i| self.types.fields.get(*i))
                                .and_then(|fields| fields.get(&key))
                        {
                            Some(self.types.generic.substitute(*t, &args, span)?)
                        } else {
                            None
                        }
                    }
                    Ty::Entity(id) => self
                        .types
                        .fields
                        .get(id)
                        .and_then(|fields| fields.get(&key))
                        .copied(),
                    t => match self.types.domain.kind(t) {
                        Some(Kind::Outcome { value, error }) => match key.as_str() {
                            "accepted" => Some(Ty::Bool),
                            "value" => Some(*value),
                            "error" => Some(*error),
                            _ => None,
                        },
                        _ => None,
                    },
                }
                .ok_or_else(|| {
                    error(
                        "E2008",
                        "types",
                        span,
                        format!("Unknown field {key} on {}", self.types.describe(base.ty)),
                    )
                })?;
                (Node::Field(Box::new(base), key), field)
            }
            Node::Call(n, args) => {
                match n.as_str() {
                    "initial" | "transition" => return self.lifecycle(&n, args, span),
                    "Some" | "None" => return self.tag("Option", &n, args, want, span),
                    "Ok" | "Err" => return self.tag("Result", &n, args, want, span),
                    "len" | "get" => return self.list_call(n, args, span),
                    "protect" => {
                        let [arg]: [Expr; 1] = args.try_into().map_err(|_| {
                            error("E2006", "types", span, "protect expects one value")
                        })?;
                        let expected = want
                            .and_then(|t| self.types.generic.shape(t))
                            .filter(|(name, _)| name == "Secret")
                            .and_then(|(_, args)| args.first().copied());
                        let value = self.contextual(arg, expected)?;
                        let ty = self.types.generic.apply("Secret", vec![value.ty], span)?;
                        return Ok(Expr {
                            span,
                            ty,
                            node: Node::Call(n, vec![value]),
                        });
                    }
                    _ => (),
                }
                if let Some((family, label)) = n.rsplit_once("::")
                    && self.types.generic.variants.contains_key(family)
                {
                    return self.tag(family, label, args, want, span);
                }
                if let Some(&ty) = self.types.domain.names.get(&n)
                    && let Some(Kind::Refined { base, .. }) = self.types.domain.kind(ty)
                {
                    let [arg]: [Expr; 1] = args.try_into().map_err(|_| {
                        error(
                            "E2006",
                            "types",
                            span,
                            "Value constructor expects one argument",
                        )
                    })?;
                    let arg = self.expr(arg)?;
                    self.types.expect(arg.span, arg.ty, *base)?;
                    return Ok(Expr {
                        span,
                        ty,
                        node: Node::Wrap(Box::new(arg)),
                    });
                }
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
                let writer = self.types.console_grant.filter(|_| n == "print");
                let arity = sig.map_or(1 + usize::from(writer.is_some()), |s| s.params.len());
                if arity != args.len() {
                    if let Some(grant) = writer {
                        let mut e = error(
                            "E3201",
                            "capabilities",
                            span,
                            "Expected print(writer, value) in a project with an explicit Console.Write grant",
                        );
                        e.related = Some(grant);
                        return Err(e);
                    }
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
                if let Some(sig) = sig
                    && !sig.generics.is_empty()
                {
                    return self.generic_call(n, sig, args, want, span);
                }
                let args = args
                    .into_iter()
                    .enumerate()
                    .map(|(i, a)| {
                        self.contextual(a, sig.and_then(|sig| sig.params.get(i)).map(|(_, ty)| *ty))
                    })
                    .collect::<Result<Vec<_>>>()?;
                if let Some(s) = sig {
                    for (a, (_, t)) in args.iter().zip(&s.params) {
                        self.types.expect(a.span, a.ty, *t)?
                    }
                }
                if let Some(grant) = writer
                    && args[0].ty != Ty::ConsoleWriter
                {
                    let mut e = error(
                        "E3201",
                        "capabilities",
                        args[0].span,
                        "The first print argument must be a ConsoleWriter",
                    );
                    e.related = Some(grant);
                    return Err(e);
                }
                let output = self
                    .types
                    .outcomes
                    .get(&n)
                    .copied()
                    .unwrap_or_else(|| sig.map_or(Ty::Unit, |s| s.output));
                (Node::Call(n, args), output)
            }
            Node::Unary(op, x) => {
                let x = self.expr(*x)?;
                let t = if op == Not {
                    Ty::Bool
                } else if matches!(self.types.domain.base(x.ty), Ty::Int | Ty::Decimal) {
                    x.ty
                } else {
                    Ty::Int
                };
                self.types.expect(x.span, x.ty, t)?;
                (Node::Unary(op, Box::new(x)), t)
            }
            Node::Binary(op, l, r) => {
                let mut l = self.expr(*l)?;
                let mut r = self.contextual(*r, Some(l.ty))?;
                // A zero literal is a comparison boundary, never a constructed quantity.
                if matches!(op, Eq | Ne | Lt | Le | Gt | Ge) {
                    let (zero, other) = if matches!(l.node, Node::Int(0)) {
                        (&mut l, r.ty)
                    } else {
                        (&mut r, l.ty)
                    };
                    let base = self.types.domain.base(other);
                    if matches!(zero.node, Node::Int(0)) && matches!(base, Ty::Int | Ty::Decimal) {
                        if base == Ty::Decimal {
                            zero.node = Node::Decimal(crate::decimal::Decimal(0))
                        }
                        zero.ty = other;
                    }
                }
                let base = self.types.domain.base(l.ty);
                let numeric = if matches!(base, Ty::Int | Ty::Decimal) {
                    l.ty
                } else {
                    Ty::Int
                };
                if matches!(op, Mul | Div | Rem) && matches!(l.ty, Ty::Named(_)) {
                    return Err(error(
                        "E2003",
                        "types",
                        span,
                        "Refined quantities only support addition and subtraction",
                    ));
                }
                let (arg, out) = match op {
                    Eq | Ne => (l.ty, Ty::Bool),
                    And | Or => (Ty::Bool, Ty::Bool),
                    Lt | Le | Gt | Ge => (numeric, Ty::Bool),
                    _ => (numeric, numeric),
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
                Stmt::For(loop_) => {
                    let Iteration {
                        item,
                        cursor,
                        list,
                        invariants,
                        body,
                        span,
                    } = *loop_;
                    let list = self.expr(list)?;
                    let element = self.element(list.ty, list.span)?;
                    self.scopes.push(Scope::new());
                    if let Some(index) = &cursor {
                        if index.text == item.text {
                            return Err(error(
                                "E2002",
                                "resolution",
                                index.span,
                                "Loop cursor duplicates the item",
                            ));
                        }
                        self.bind_local(index.text.clone(), Ty::Int);
                    }
                    let invariants = invariants
                        .into_iter()
                        .map(|pred| self.predicate(false, pred))
                        .collect::<Result<Vec<_>>>()?;
                    self.bind_local(item.text.clone(), element);
                    let (body, _) = self.block(body)?;
                    self.scopes.pop();
                    Stmt::For(Box::new(Iteration {
                        item,
                        cursor,
                        list,
                        invariants,
                        body,
                        span,
                    }))
                }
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
                    let e = e
                        .map(|x| self.contextual(x, Some(self.output)))
                        .transpose()?;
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
