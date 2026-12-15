//! Per-compilation type interning and first-order substitution for parametric signatures.
use crate::{Result, Span, error, ir::Ty, lexer::Token, sema::Types, tree::Decl};
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
};

#[derive(Default)]
pub struct Pool {
    entries: Vec<(String, Vec<Ty>, usize)>,
    ids: BTreeMap<(String, Vec<Ty>), usize>,
}
#[derive(Default)]
pub struct GenericTypes {
    pool: RefCell<Pool>,
    pub arity: BTreeMap<String, usize>,
    pub variants: BTreeMap<String, BTreeMap<String, Option<Ty>>>,
}
pub fn bad(s: Span, msg: impl Into<String>) -> Box<crate::Diagnostic> {
    error("E2401", "types", s, msg)
}
impl GenericTypes {
    pub fn applications(&self, mut visit: impl FnMut(Ty, &str, &[Ty])) {
        for (id, (name, args, _)) in self.pool.borrow().entries.iter().enumerate() {
            visit(Ty::Applied(id), name, args);
        }
    }

    pub fn list_elements(&self) -> BTreeMap<Ty, Ty> {
        self.pool
            .borrow()
            .entries
            .iter()
            .enumerate()
            .filter_map(|(id, (name, args, _))| {
                if name == "List" {
                    Some((Ty::Applied(id), *args.first()?))
                } else {
                    None
                }
            })
            .collect()
    }
    pub fn shape(&self, ty: Ty) -> Option<(String, Vec<Ty>)> {
        let Ty::Applied(i) = ty else { return None };
        self.pool
            .borrow()
            .entries
            .get(i)
            .map(|(n, args, _)| (n.clone(), args.clone()))
    }
    pub fn apply(&self, name: &str, args: Vec<Ty>, s: Span) -> Result<Ty> {
        if self.arity.get(name) != Some(&args.len()) {
            return Err(bad(s, format!("Invalid type argument count for {name}")));
        }
        let mut pool = self.pool.borrow_mut();
        let key = (name.to_owned(), args);
        if let Some(i) = pool.ids.get(&key) {
            return Ok(Ty::Applied(*i));
        }
        let mut size = 1;
        for arg in &key.1 {
            size += match arg {
                Ty::Applied(i) => pool.entries.get(*i).map_or(1, |e| e.2),
                _ => 1,
            };
            if size > 128 {
                return Err(bad(s, "Compound type exceeds 128 nodes"));
            }
        }
        let id = pool.entries.len();
        pool.entries.push((key.0.clone(), key.1.clone(), size));
        pool.ids.insert(key, id);
        Ok(Ty::Applied(id))
    }
    pub fn substitute(&self, t: Ty, args: &[Ty], s: Span) -> Result<Ty> {
        if let Ty::Param(i) = t {
            return args
                .get(i)
                .copied()
                .ok_or_else(|| bad(s, "Unbound type parameter"));
        }
        if let Some((name, inner)) = self.shape(t) {
            let children = inner
                .into_iter()
                .map(|a| self.substitute(a, args, s))
                .collect::<Result<_>>()?;
            return self.apply(&name, children, s);
        }
        Ok(t)
    }
    pub fn unify(&self, template: Ty, actual: Ty, args: &mut [Option<Ty>], s: Span) -> Result<()> {
        if let Ty::Param(i) = template {
            let slot = args
                .get_mut(i)
                .ok_or_else(|| bad(s, "Invalid type parameter"))?;
            if slot.is_some_and(|t| t != actual) {
                return Err(bad(s, "Conflicting type arguments"));
            }
            *slot = Some(actual);
            return Ok(());
        }
        if let Some((family, inner)) = self.shape(template) {
            let Some((name, values)) = self.shape(actual) else {
                return Err(bad(s, format!("Expected {family}")));
            };
            if name != family {
                return Err(bad(s, format!("Expected {family}, found {name}")));
            }
            for (p, a) in inner.into_iter().zip(values) {
                self.unify(p, a, args, s)?
            }
        } else if template != actual {
            return Err(bad(s, "Incompatible generic argument"));
        }
        Ok(())
    }
    pub fn partial(&self, template: Ty, args: &[Option<Ty>], s: Span) -> Result<Option<Ty>> {
        if let Ty::Param(i) = template {
            return Ok(args.get(i).copied().flatten());
        }
        if let Some((name, children)) = self.shape(template) {
            let mut types = vec![];
            for child in children {
                let Some(t) = self.partial(child, args, s)? else {
                    return Ok(None);
                };
                types.push(t);
            }
            return self.apply(&name, types, s).map(Some);
        }
        Ok(Some(template))
    }
}

pub fn validate_params(d: &Decl) -> Result<()> {
    let mut names = BTreeSet::new();
    for p in &d.params {
        if !names.insert(&p.text)
            || matches!(
                p.text.as_str(),
                "Int"
                    | "String"
                    | "Decimal"
                    | "Bool"
                    | "Unit"
                    | "List"
                    | "Option"
                    | "Result"
                    | "Secret"
                    | "ConsoleWriter"
            )
        {
            return Err(bad(p.span, "Duplicate or reserved type parameter"));
        }
    }
    Ok(())
}
impl Types {
    pub fn type_token(&self, t: &Token, params: &[Token]) -> Result<Ty> {
        self.type_path(&t.text, t.span, params)
    }
    fn type_path(&self, text: &str, span: Span, params: &[Token]) -> Result<Ty> {
        if let Some(i) = params.iter().position(|p| p.text == text) {
            return Ok(Ty::Param(i));
        }
        if let Some((base, rest)) = text.split_once('<') {
            let inner = rest
                .strip_suffix('>')
                .ok_or_else(|| bad(span, "Missing closing angle bracket"))?;
            let mut depth = 0usize;
            let mut args = vec![];
            for arg in inner.split(|ch| match ch {
                '<' => {
                    depth += 1;
                    false
                }
                '>' => {
                    depth = depth.saturating_sub(1);
                    false
                }
                ',' => depth == 0,
                _ => false,
            }) {
                args.push(self.type_path(arg, span, params)?)
            }
            return self.generic.apply(base, args, span);
        }
        if let Some(count) = self.generic.arity.get(text) {
            if *count != 0 {
                return Err(bad(span, format!("{text} expects {count} type arguments")));
            }
            return self.generic.apply(text, vec![], span);
        }
        self.simple(text, span)
    }
    pub fn register_sums(&mut self, sums: &[Decl]) -> Result<()> {
        self.generic.arity.insert("List".into(), 1);
        self.generic.arity.insert("Secret".into(), 1);
        for d in sums {
            validate_params(d)?;
            let n = &d.name.text;
            if self.names.contains_key(n)
                || self.domain.names.contains_key(n)
                || self
                    .generic
                    .arity
                    .insert(n.clone(), d.params.len())
                    .is_some()
                || matches!(n.as_str(), "Int" | "Bool" | "String" | "Decimal" | "Unit")
            {
                return Err(bad(d.name.span, format!("Duplicate type {n}")));
            }
        }
        for d in sums {
            let mut members = BTreeMap::new();
            for (label, t) in &d.args {
                let payload = if t.text.is_empty() {
                    None
                } else {
                    Some(self.type_token(t, &d.params)?)
                };
                if members.insert(label.text.clone(), payload).is_some() {
                    return Err(bad(label.span, "Duplicate variant"));
                }
            }
            self.generic.variants.insert(d.name.text.clone(), members);
        }
        Ok(())
    }
}
