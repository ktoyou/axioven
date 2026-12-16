//! Resolve file-scoped imports and qualify the untyped trees before signature binding.
pub(crate) mod architecture;
use crate::{
    Result, Sources, Span,
    domain::Extras,
    error,
    lexer::{Token, TokenKind as K},
    tree::*,
};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
struct Header {
    module: String,
    parameters: Vec<Token>,
    imports: BTreeMap<String, Token>,
    public: BTreeMap<String, Span>,
}
struct File {
    origin: Span,
    header: Header,
    decls: Vec<Decl>,
    extra: Extras,
}
fn issue(span: Span, msg: impl Into<String>) -> Box<crate::Diagnostic> {
    error("E2301", "modules", span, msg)
}
pub(crate) fn path(tokens: &[Token], site: Span) -> Result<String> {
    if tokens.len() % 2 != 1
        || !tokens.iter().enumerate().all(|(i, t)| {
            if i % 2 == 0 {
                t.kind == K::Id
            } else {
                t.kind == K::Symbol && t.text == "."
            }
        })
    {
        return Err(issue(site, "Expected a dotted identifier path"));
    }
    Ok(tokens.iter().map(|t| t.text.as_str()).collect())
}
fn header(text: &str, tokens: Vec<Token>) -> Result<(Header, Vec<Token>)> {
    let mut h = Header::default();
    let mut body = vec![];
    let mut offset = 0;
    let mut input = tokens.into_iter().peekable();
    for raw in text.split_inclusive('\n') {
        let start = offset;
        offset += raw.len();
        let mut line = vec![];
        while let Some(t) = input.next_if(|t| t.span.start < offset) {
            line.push(t)
        }
        let Some((first, rest)) = line.split_first() else {
            continue;
        };
        if first.span.start == start && first.kind == K::Id {
            match first.text.as_str() {
                "module" if body.is_empty() && h.module.is_empty() && h.imports.is_empty() => {
                    h.module = path(rest, first.span)?;
                    continue;
                }
                "import" if body.is_empty() => {
                    let name = path(rest, first.span)?;
                    let Some((_, short)) = name.rsplit_once('.') else {
                        return Err(issue(first.span, "An import must name a module and symbol"));
                    };
                    let token = Token {
                        kind: K::Id,
                        text: name.clone(),
                        span: first.span,
                    };
                    if h.imports.insert(short.into(), token).is_some() {
                        return Err(issue(first.span, format!("Ambiguous import {short}")));
                    }
                    continue;
                }
                "pub" => {
                    let mut rest = rest.to_vec();
                    let Some(keyword) = rest.first_mut() else {
                        return Err(issue(first.span, "Missing public declaration"));
                    };
                    if !matches!(
                        keyword.text.as_str(),
                        "fn" | "struct"
                            | "spec"
                            | "concept"
                            | "entity"
                            | "value"
                            | "enum"
                            | "lifecycle"
                    ) {
                        return Err(issue(
                            first.span,
                            "Only declarations may be exported. A spec owns implementation visibility",
                        ));
                    }
                    keyword.span.start = first.span.start;
                    let index =
                        if keyword.text == "spec" && rest.get(1).is_some_and(|t| t.text == "fn") {
                            2
                        } else {
                            1
                        };
                    let name = rest
                        .get(index)
                        .ok_or_else(|| issue(first.span, "Missing public name"))?;
                    h.public.insert(name.text.clone(), name.span);
                    body.extend(rest);
                    continue;
                }
                _ => (),
            }
        }
        body.extend(line);
    }
    body.extend(input);
    Ok((h, body))
}
fn full(module: &str, name: &str) -> String {
    if module.is_empty() {
        name.into()
    } else {
        format!("{module}.{name}")
    }
}
impl Header {
    fn resolve(&self, name: &str) -> String {
        if let Some(short) = name.strip_prefix('@') {
            return format!("@{}", self.resolve(short));
        }
        if let Some(t) = self.imports.get(name) {
            return t.text.clone();
        }
        if intrinsic(name) {
            return name.into();
        }
        full(&self.module, name)
    }
    fn ty(&self, t: &mut Token, params: &[Token]) {
        let mut output = String::new();
        for part in t.text.split_inclusive(['<', ',', '>']) {
            let name = part.trim_end_matches(['<', ',', '>']);
            if name.is_empty()
                || matches!(
                    name,
                    "Int"
                        | "String"
                        | "Decimal"
                        | "Bool"
                        | "Unit"
                        | "Option"
                        | "Result"
                        | "List"
                        | "Secret"
                        | "ConsoleWriter"
                )
                || params.iter().any(|p| p.text == name)
            {
                output.push_str(name)
            } else {
                output.push_str(&self.resolve(name))
            }
            if let Some(suffix) = part.strip_prefix(name) {
                output.push_str(suffix)
            }
        }
        t.text = output;
    }
    fn expr(&self, e: &mut Expr, scope: &BTreeSet<String>) {
        match &mut e.node {
            Node::Ascribe(t, e) => {
                self.ty(t, &self.parameters);
                self.expr(e, scope)
            }
            Node::List(items) => {
                for item in items {
                    self.expr(item, scope)
                }
            }
            Node::Match(subject, arms) => {
                self.expr(subject, scope);
                for arm in arms {
                    let mut nested = scope.clone();
                    if let Some(b) = &arm.binding {
                        nested.insert(b.text.clone());
                    }
                    self.expr(&mut arm.value, &nested)
                }
            }
            Node::Call(n, args) => {
                *n = if let Some((base, label)) = n.split_once("::") {
                    format!("{}::{label}", self.resolve(base))
                } else {
                    self.resolve(n)
                };
                if n == "initial"
                    && let [
                        Expr {
                            node: Node::Name(name),
                            ..
                        },
                    ] = args.as_mut_slice()
                {
                    *name = self.resolve(name)
                }
                for a in args {
                    self.expr(a, scope)
                }
            }
            Node::Field(a, _) => {
                if let Node::Name(n) = &mut a.node
                    && !scope.contains(n)
                    && n != "result"
                    && n != "self"
                {
                    *n = self.resolve(n)
                } else {
                    self.expr(a, scope)
                }
            }
            Node::InState(a, _) | Node::Unary(_, a) | Node::Wrap(a) => self.expr(a, scope),
            Node::Binary(_, a, b) | Node::PrefixCount(a, b) => {
                self.expr(a, scope);
                self.expr(b, scope)
            }
            _ => (),
        }
    }
    fn block(&self, stmts: &mut [Stmt], mut scope: BTreeSet<String>) {
        for stmt in stmts {
            match stmt {
                Stmt::For(loop_) => {
                    self.expr(&mut loop_.list, &scope);
                    let mut inner = scope.clone();
                    if let Some(cursor) = &loop_.cursor {
                        inner.insert(cursor.text.clone());
                    }
                    for pred in &mut loop_.invariants {
                        self.expr(pred, &inner);
                    }
                    inner.insert(loop_.item.text.clone());
                    self.block(&mut loop_.body, inner)
                }
                Stmt::Let(n, e) => {
                    self.expr(e, &scope);
                    scope.insert(n.text.clone());
                }
                Stmt::Eval(e) | Stmt::Return(_, Some(e)) => self.expr(e, &scope),
                Stmt::Return(_, None) => (),
                Stmt::If(c, a, b) => {
                    self.expr(c, &scope);
                    self.block(a, scope.clone());
                    self.block(b, scope.clone())
                }
            }
        }
    }
}
fn intrinsic(n: &str) -> bool {
    matches!(
        n,
        "print"
            | "protect"
            | "Secret"
            | "ConsoleWriter"
            | "len"
            | "get"
            | "Some"
            | "None"
            | "Ok"
            | "Err"
            | "initial"
            | "transition"
            | "List"
            | "Option"
            | "Result"
    )
}
fn package_error(span: Span, message: impl Into<String>) -> Box<crate::Diagnostic> {
    error("E6202", "packages", span, message)
}

fn boundaries(sources: &Sources, files: &[File]) -> Result<()> {
    let mut owners = BTreeMap::new();
    for file in files {
        let Some(package) = sources.owner(file.origin.file) else {
            continue;
        };
        let module = &file.header.module;
        if !package.root && (module.is_empty() || file.decls.iter().any(|d| d.name.text == "main"))
        {
            return Err(package_error(
                file.origin,
                "A dependency requires a named module without main",
            ));
        }
        if let Some(previous) = owners.insert(module.as_str(), &package.name)
            && previous != &package.name
        {
            return Err(package_error(
                file.origin,
                format!(
                    "Module {module} belongs to both {previous} and {}",
                    package.name
                ),
            ));
        }
    }
    for file in files {
        let Some(package) = sources.owner(file.origin.file) else {
            continue;
        };
        for token in file.header.imports.values() {
            if let Some((module, _)) = token.text.rsplit_once('.')
                && let Some(&target) = owners.get(module)
                && target != &package.name
                && !package.direct.contains(target)
            {
                return Err(package_error(
                    token.span,
                    format!(
                        "Package {} requires a direct dependency on {target}",
                        package.name
                    ),
                ));
            }
        }
    }
    Ok(())
}
fn validate(files: &[File]) -> Result<()> {
    let mut names = BTreeSet::new();
    let mut exports = BTreeSet::new();
    let mut graph: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for file in files {
        let h = &file.header;
        let mut local = BTreeSet::new();
        for d in &file.decls {
            if d.role != Role::Impl {
                local.insert(d.name.text.trim_start_matches('@'));
            }
        }
        local.extend(file.extra.domain.names.keys().map(String::as_str));
        for (n, span) in &h.public {
            if !local.contains(n.as_str()) {
                return Err(issue(*span, "Export does not name a declaration"));
            }
            exports.insert(full(&h.module, n));
            if file.extra.branches.contains_key(n) {
                exports.insert(full(&h.module, &format!("{n}Error")));
            }
        }
        for n in local {
            names.insert(full(&h.module, n));
        }
    }
    for file in files {
        let h = &file.header;
        for d in &file.decls {
            if intrinsic(&d.name.text) {
                return Err(issue(d.name.span, "Reserved prelude name"));
            }
            if h.public.contains_key(d.name.text.trim_start_matches('@')) {
                for ty in d
                    .args
                    .iter()
                    .map(|(_, ty)| ty)
                    .chain(std::iter::once(&d.output))
                {
                    for part in ty.text.split(['<', '>', ',']) {
                        if d.params.iter().any(|p| p.text == part) {
                            continue;
                        }
                        let qualified = full(&h.module, part);
                        if names.contains(&qualified) && !exports.contains(&qualified) {
                            return Err(error(
                                "E2302",
                                "modules",
                                ty.span,
                                format!("Public signature exposes private type {qualified}"),
                            ));
                        }
                    }
                }
            }
        }
        let edges = graph.entry(&h.module).or_default();
        for (short, t) in &h.imports {
            if names.contains(&full(&h.module, short)) {
                return Err(issue(
                    t.span,
                    format!("Import {short} conflicts with a local declaration"),
                ));
            }
            if !names.contains(&t.text) {
                return Err(issue(t.span, format!("Unknown import {}", t.text)));
            }
            if !exports.contains(&t.text) {
                return Err(error(
                    "E2302",
                    "modules",
                    t.span,
                    format!("Private symbol {}", t.text),
                ));
            }
            if let Some((target, _)) = t.text.rsplit_once('.') {
                edges.insert(target);
            }
        }
    }
    let mut ready: Vec<_> = graph
        .iter()
        .filter(|(_, deps)| deps.is_empty())
        .map(|(n, _)| *n)
        .collect();
    let mut reverse: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (name, deps) in &graph {
        for dep in deps {
            reverse.entry(dep).or_default().push(name)
        }
    }
    while let Some(name) = ready.pop() {
        graph.remove(name);
        for parent in reverse.remove(name).unwrap_or_default() {
            if let Some(deps) = graph.get_mut(parent) {
                deps.remove(name);
                if deps.is_empty() {
                    ready.push(parent)
                }
            }
        }
    }
    for f in files {
        if graph.contains_key(f.header.module.as_str())
            && let Some(t) = f.header.imports.values().next()
        {
            return Err(error(
                "E2303",
                "modules",
                t.span,
                format!("Import cycle involving {}", f.header.module),
            ));
        }
    }
    Ok(())
}
pub fn collect(
    files: &Sources,
    all: &mut Extras,
) -> Result<(Vec<Decl>, Option<architecture::Evidence>)> {
    let mut units = vec![];
    let mut policy = None;
    for (id, path, text) in files.files() {
        let tokens = crate::lexer::lex(id, text)?;
        let Some(first) = tokens.first().filter(|t| t.kind != K::Eof) else {
            continue;
        };
        let origin = first.span;
        if first.kind == K::Id && first.text == "architecture" {
            if files.owner(id).is_some_and(|p| !p.root) {
                return Err(package_error(
                    origin,
                    "Only the root package may supply an architecture policy",
                ));
            }
            if !path.ends_with(".spec.axv") || policy.is_some() {
                return Err(crate::declarative::architecture::invalid(
                    origin,
                    "Use one standalone architecture declaration in a .spec.axv file",
                ));
            }
            policy = Some(crate::declarative::architecture::parse(text, &tokens)?);
            continue;
        }
        let (header, tokens) = header(text, tokens)?;
        let mut extra = Extras::default();
        let is_spec = path.ends_with(".spec.axv");
        let decls = if is_spec && crate::declarative::recognizes(&tokens) {
            crate::declarative::parse(text, tokens, &mut extra)?
        } else {
            crate::parser::parse(tokens)?
        };
        for d in &decls {
            if is_spec != matches!(d.role, Role::Spec | Role::Concept | Role::Entity) {
                return Err(error(
                    "E2101",
                    "binding",
                    d.name.span,
                    "Only spec declarations belong in .spec.axv files",
                ));
            }
        }
        units.push(File {
            origin,
            header,
            decls,
            extra,
        });
    }
    // Import generated errors only for actual rejecting operations, never by suffix alone.
    let rejecting: BTreeSet<_> = units
        .iter()
        .flat_map(|f| f.extra.branches.keys().map(|n| full(&f.header.module, n)))
        .collect();
    for file in &mut units {
        let aliases: Vec<_> = file
            .header
            .imports
            .iter()
            .filter(|(_, token)| rejecting.contains(&token.text))
            .map(|(n, token)| {
                let mut t = token.clone();
                t.text.push_str("Error");
                (format!("{n}Error"), t)
            })
            .collect();
        for (alias, token) in aliases {
            if let Some(prev) = file.header.imports.insert(alias, token) {
                return Err(issue(prev.span, "Ambiguous generated error import"));
            }
        }
    }
    boundaries(files, &units)?;
    validate(&units)?;
    let architecture = policy.map(|p| architecture::check(p, &units)).transpose()?;
    all.units = units
        .iter()
        .map(|f| crate::agent::Unit {
            origin: f.origin,
            module: f.header.module.clone(),
            imports: f.header.imports.values().cloned().collect(),
        })
        .collect();
    let mut out = vec![];
    let mut main = None;
    // Cases may precede their operation, so collect expression-local names first.
    let mut scopes = BTreeMap::new();
    for f in &units {
        for d in &f.decls {
            if d.role == Role::Spec {
                if f.header.module.is_empty() || f.header.public.contains_key(&d.name.text) {
                    all.public_specs.insert(f.header.resolve(&d.name.text));
                }
                let mut scope: BTreeSet<_> = d.args.iter().map(|(n, _)| n.text.clone()).collect();
                if let Some(n) = f.extra.aliases.get(&d.name.text) {
                    scope.insert(n.clone());
                }
                scopes.insert(f.header.resolve(&d.name.text), scope);
            }
        }
    }
    for File {
        header: mut h,
        decls,
        extra,
        ..
    } in units
    {
        let mut kinds: Vec<_> = extra.domain.kinds.into_iter().map(Some).collect();
        for (name, ty) in extra.domain.names {
            if let crate::ir::Ty::Named(i) = ty
                && let Some(kind) = kinds.get_mut(i).and_then(Option::take)
            {
                let t = Token {
                    kind: K::Id,
                    text: h.resolve(&name),
                    span: extra.domain.sites.get(i).copied().unwrap_or(Span::NONE),
                };
                let public = h.module.is_empty()
                    || h.public.contains_key(&name)
                    || name.strip_suffix("Error").is_some_and(|op| {
                        h.public.contains_key(op) && extra.branches.contains_key(op)
                    });
                all.reference
                    .push(crate::documentation::Entry::domain(&t, &kind, public));
                all.domain.register(&t, kind)?;
            }
        }
        for (n, alias) in extra.aliases {
            all.aliases.insert(h.resolve(&n), alias);
        }
        for (n, mut b) in extra.branches {
            let name = h.resolve(&n);
            let scope = scopes.get(&name).cloned().unwrap_or_default();
            for (_, e) in &mut b.rejects {
                h.expr(e, &scope)
            }
            for e in &mut b.failure {
                h.expr(e, &scope)
            }
            all.branches.insert(name, b);
        }
        for mut case in extra.cases {
            case.operation.text = h.resolve(&case.operation.text);
            let scope = scopes
                .get(&case.operation.text)
                .cloned()
                .unwrap_or_default();
            for (_, e) in &mut case.given {
                h.expr(e, &BTreeSet::new())
            }
            for e in &mut case.expected {
                h.expr(e, &scope)
            }
            all.cases.push(case)
        }
        for mut d in decls {
            let public = h.public.contains_key(d.name.text.trim_start_matches('@'))
                || (h.module.is_empty() && d.role != Role::Function);
            if d.name.text == "main"
                && matches!(d.role, Role::Function | Role::Impl)
                && main.replace(d.name.span).is_some()
            {
                return Err(issue(d.name.span, "Multiple main functions"));
            }
            if d.name.text == "main"
                && (!d.params.is_empty()
                    || matches!(d.role, Role::Entity | Role::Struct | Role::Sum))
            {
                return Err(issue(d.name.span, "main must be a non-generic operation"));
            }
            if d.role == Role::Struct {
                d.role = Role::Entity
            }
            h.parameters = d.params.clone();
            d.name.text = h.resolve(&d.name.text);
            let scope = d.args.iter().map(|(n, _)| n.text.clone()).collect();
            for (_, t) in &mut d.args {
                h.ty(t, &d.params)
            }
            h.ty(&mut d.output, &d.params);
            if d.role != Role::Impl {
                all.reference.push(crate::documentation::Entry::declaration(
                    &d,
                    all.aliases.get(&d.name.text),
                    public,
                ));
            }
            for (_, e) in &mut d.contracts {
                h.expr(e, &scope)
            }
            h.block(&mut d.body, scope);
            out.push(d)
        }
    }
    Ok((out, architecture))
}
