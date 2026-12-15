use crate::{
    Result, Span,
    domain::Kind,
    error,
    generics::bad,
    ir::{Signature, Ty},
    sema::Checker,
    tree::*,
};
use std::collections::{BTreeMap, BTreeSet};

fn concrete(slots: Vec<Option<Ty>>, s: Span) -> Result<Vec<Ty>> {
    slots.into_iter().collect::<Option<_>>().ok_or_else(|| {
        bad(
            s,
            "Cannot infer all type arguments. Add a type to the let binding",
        )
    })
}
impl Checker<'_> {
    pub fn generic_call(
        &self,
        name: String,
        sig: &Signature,
        args: Vec<Expr>,
        want: Option<Ty>,
        s: Span,
    ) -> Result<Expr<Ty>> {
        let pool = &self.types.generic;
        let mut slots = vec![None; sig.generics.len()];
        if let Some(t) = want {
            pool.unify(sig.output, t, &mut slots, s)?
        }
        let mut values = vec![];
        for (arg, (_, template)) in args.into_iter().zip(&sig.params) {
            let expected = pool.partial(*template, &slots, s)?;
            let value = self.contextual(arg, expected)?;
            pool.unify(*template, value.ty, &mut slots, value.span)?;
            values.push(value);
        }
        let ty = pool.substitute(sig.output, &concrete(slots, s)?, s)?;
        Ok(Expr {
            span: s,
            ty,
            node: Node::Call(name, values),
        })
    }
    pub fn tag(
        &self,
        family: &str,
        label: &str,
        args: Vec<Expr>,
        want: Option<Ty>,
        s: Span,
    ) -> Result<Expr<Ty>> {
        let pool = &self.types.generic;
        let template = pool
            .variants
            .get(family)
            .and_then(|v| v.get(label))
            .ok_or_else(|| bad(s, format!("Unknown variant {family}.{label}")))?;
        if args.len() != usize::from(template.is_some()) {
            return Err(bad(s, format!("Wrong payload for {label}")));
        }
        let mut slots = vec![None; pool.arity.get(family).copied().unwrap_or_default()];
        if let Some((n, params)) = want.and_then(|t| pool.shape(t))
            && n == family
        {
            slots = params.into_iter().map(Some).collect()
        }
        let mut payload = None;
        if let (Some(t), Some(e)) = (template, args.into_iter().next()) {
            let v = self.contextual(e, pool.partial(*t, &slots, s)?)?;
            pool.unify(*t, v.ty, &mut slots, v.span)?;
            payload = Some(Box::new(v));
        }
        let ty = pool.apply(family, concrete(slots, s)?, s)?;
        Ok(Expr {
            span: s,
            ty,
            node: Node::Tag(label.to_owned(), payload),
        })
    }
    pub fn element(&self, t: Ty, s: Span) -> Result<Ty> {
        self.types
            .generic
            .shape(t)
            .filter(|(n, _)| n == "List")
            .and_then(|(_, args)| args.first().copied())
            .ok_or_else(|| bad(s, "Expected List<T>"))
    }
    pub fn collection(&self, items: Vec<Expr>, want: Option<Ty>, s: Span) -> Result<Expr<Ty>> {
        let mut element = want.and_then(|t| self.element(t, s).ok());
        let mut values = vec![];
        for item in items {
            let v = self.contextual(item, element)?;
            self.types
                .expect(v.span, v.ty, *element.get_or_insert(v.ty))?;
            values.push(v)
        }
        let t = element.ok_or_else(|| bad(s, "Empty list needs a List<T> annotation"))?;
        let ty = self.types.generic.apply("List", vec![t], s)?;
        Ok(Expr {
            span: s,
            ty,
            node: Node::List(values),
        })
    }
    pub fn list_call(&self, n: String, args: Vec<Expr>, s: Span) -> Result<Expr<Ty>> {
        if args.len() != if n == "len" { 1 } else { 2 } {
            return Err(bad(s, format!("Wrong argument count for {n}")));
        }
        let typed = args
            .into_iter()
            .map(|e| self.expr(e))
            .collect::<Result<Vec<_>>>()?;
        let list = typed.first().ok_or_else(|| bad(s, "Expected list"))?;
        let t = self.element(list.ty, list.span)?;
        let ty = if let Some(index) = typed.get(1) {
            self.types.expect(index.span, index.ty, Ty::Int)?;
            self.types.generic.apply("Option", vec![t], s)?
        } else {
            Ty::Int
        };
        Ok(Expr {
            span: s,
            ty,
            node: Node::Call(n, typed),
        })
    }
    fn variants(&self, t: Ty, s: Span) -> Result<BTreeMap<String, Option<Ty>>> {
        if t == Ty::Bool {
            return Ok(BTreeMap::from([
                ("true".into(), None),
                ("false".into(), None),
            ]));
        }
        match self.types.domain.kind(t) {
            Some(Kind::Lifecycle(g)) => {
                return Ok(g.states.iter().map(|n| (n.clone(), None)).collect());
            }
            Some(Kind::Enumeration(names)) => {
                return Ok(names.iter().map(|n| (n.clone(), None)).collect());
            }
            Some(Kind::Outcome { value, error }) => {
                return Ok(BTreeMap::from([
                    ("Ok".into(), Some(*value)),
                    ("Err".into(), Some(*error)),
                ]));
            }
            _ => (),
        }
        let pool = &self.types.generic;
        if let Some((name, args)) = pool.shape(t)
            && let Some(members) = pool.variants.get(&name)
        {
            return members
                .iter()
                .map(|(n, v)| {
                    Ok((
                        n.clone(),
                        v.map(|ty| pool.substitute(ty, &args, s)).transpose()?,
                    ))
                })
                .collect();
        }
        Err(bad(s, "Expected a finite sum, enum or Bool"))
    }
    pub fn match_expr(
        &self,
        subject: Expr,
        arms: Vec<Arm>,
        mut want: Option<Ty>,
        s: Span,
    ) -> Result<Expr<Ty>> {
        let subject = self.expr(subject)?;
        let variants = self.variants(subject.ty, subject.span)?;
        let mut seen = BTreeSet::new();
        let mut checked = vec![];
        for arm in arms {
            let name = &arm.label.text;
            let at = arm.label.span;
            let Some(payload) = variants.get(name) else {
                return Err(error("E2402", "match", at, format!("Unknown arm {name}")));
            };
            if !seen.insert(name.clone()) {
                return Err(error("E2402", "match", at, format!("Duplicate arm {name}")));
            }
            let mut local = self.clone();
            local.scopes.push(BTreeMap::new());
            match (&arm.binding, payload) {
                (Some(n), Some(t)) => local.bind_local(n.text.clone(), *t),
                (None, None) => (),
                _ => {
                    return Err(error(
                        "E2402",
                        "match",
                        at,
                        format!("Invalid payload binding for {name}"),
                    ));
                }
            }
            let value = local.contextual(arm.value, want)?;
            self.types
                .expect(value.span, value.ty, *want.get_or_insert(value.ty))?;
            checked.push(Arm {
                label: arm.label,
                binding: arm.binding,
                value,
            });
        }
        let missing = variants
            .keys()
            .filter(|n| !seen.contains(*n))
            .cloned()
            .collect::<Vec<_>>();
        if !missing.is_empty() {
            return Err(error(
                "E2403",
                "match",
                s,
                format!("Missing arms: {}", missing.join(", ")),
            ));
        }
        Ok(Expr {
            span: s,
            ty: want.ok_or_else(|| bad(s, "Empty match"))?,
            node: Node::Match(Box::new(subject), checked),
        })
    }
}
