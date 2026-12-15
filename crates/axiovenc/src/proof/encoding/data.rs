//! Typed inputs are valid by assumption. New values must earn those guarantees.
use super::{Checked, Encoding, Env, Scalar, Ty, literal, range};
use crate::{
    domain::{Bound, Kind},
    ir::Function,
};

impl Encoding<'_> {
    pub(super) fn sort(&mut self, ty: Ty) -> Checked<String> {
        match self.program.0.domain.base(ty) {
            Ty::Bool => Ok("Bool".into()),
            Ty::Int | Ty::Decimal => Ok("Int".into()),
            Ty::Applied(_) => self.list_sort(ty),
            Ty::Named(_) if self.program.0.domain.labels(ty).is_some() => Ok("Int".into()),
            Ty::Named(id) => {
                let Some(Kind::Outcome { value, .. }) = self.program.0.domain.kind(ty) else {
                    return Err("Unsupported symbolic type");
                };
                if self.outcomes.insert(id) {
                    let payload = self.sort(*value)?;
                    self.text.push_str(&format!(
                        "(declare-datatype O{id} ((accepted{id} (payload{id} {payload})) (rejected{id} (reason{id} Int))))\n"
                    ));
                }
                Ok(format!("O{id}"))
            }
            Ty::Entity(id) => {
                if self.records.insert(id) {
                    let (_, f) = self.program.constructor(ty)?;
                    let mut fields = String::new();
                    for (i, (_, t)) in f.sig.params.iter().enumerate() {
                        fields.push_str(&format!(" (field{id}_{i} {})", self.sort(*t)?));
                    }
                    self.text
                        .push_str(&format!("(declare-datatype R{id} ((make{id}{fields})))\n"));
                }
                Ok(format!("R{id}"))
            }
            _ => Err("Unsupported symbolic type"),
        }
    }

    pub(super) fn construct(&mut self, ty: Ty, fields: &Env) -> Checked<String> {
        let Ty::Entity(id) = ty else {
            return Err("Expected entity");
        };
        let (_, f) = self.program.constructor(ty)?;
        let args = f
            .sig
            .params
            .iter()
            .map(|(n, _)| fields[n].as_str())
            .collect::<Vec<_>>();
        let term = if args.is_empty() {
            format!("make{id}")
        } else {
            format!("(make{id} {})", args.join(" "))
        };
        self.bind(ty, term)
    }

    pub(super) fn project(&self, ty: Ty, name: &str, x: &str) -> Checked<String> {
        let Ty::Entity(id) = ty else {
            return Err("Unsupported field access");
        };
        let (_, f) = self.program.constructor(ty)?;
        let i = f
            .sig
            .params
            .iter()
            .position(|(n, _)| n == name)
            .ok_or("Unknown field")?;
        Ok(format!("(field{id}_{i} {x})"))
    }

    pub fn bound(&self, ty: Ty, index: usize, x: &str) -> Checked<String> {
        let Some(Kind::Refined { checks, .. }) = self.program.0.domain.kind(ty) else {
            return Err("Expected refinement");
        };
        Ok(match checks[index].kind {
            Bound::Minimum(n) => format!("(>= {x} {})", literal(Scalar::Int(n))),
            Bound::Maximum(n) => format!("(<= {x} {})", literal(Scalar::Int(n))),
            Bound::Precision(p) => format!("(= (mod {x} {}) 0)", 10i64.pow(6 - p)),
            _ => return Err("Unsupported constraint"),
        })
    }

    pub(super) fn valid(&self, ty: Ty, x: &str) -> Checked<String> {
        let mut valid = range(x);
        if let Some(Kind::Refined { checks, .. }) = self.program.0.domain.kind(ty) {
            for index in 0..checks.len() {
                valid = format!("(and {valid} {})", self.bound(ty, index, x)?)
            }
        }
        Ok(valid)
    }

    // Flatten primitive leaves in declaration order. Model decoding uses the same order.
    pub(super) fn leaf(&mut self, ty: Ty) -> Checked<String> {
        if matches!(self.program.0.domain.kind(ty), Some(Kind::Outcome { .. })) {
            return Err("Unsupported outcome model leaf");
        }
        if self.params.len() >= 256 {
            return Err("Model leaf limit");
        }
        let name = format!("p{}", self.params.len());
        let sort = self.sort(ty)?;
        self.text
            .push_str(&format!("(declare-const {name} {sort})\n"));
        self.params.push((
            name.clone(),
            if ty == Ty::Bool { Ty::Bool } else { Ty::Int },
        ));
        Ok(name)
    }

    pub fn observe(&mut self, ty: Ty, x: &str) -> Checked<()> {
        if matches!(ty, Ty::Applied(_)) {
            return self.observe_list(ty, x);
        }
        if matches!(ty, Ty::Entity(_)) {
            let (_, f) = self.program.constructor(ty)?;
            for (n, t) in &f.sig.params {
                self.observe(*t, &self.project(ty, n, x)?)?
            }
        } else {
            let p = self.leaf(ty)?;
            self.text.push_str(&format!("(assert (= {p} {x}))\n"));
        }
        Ok(())
    }

    fn input(&mut self, ty: Ty) -> Checked<String> {
        if self.program.0.protected.contains(&ty) {
            return Err("Protected values are outside the solver model");
        }
        if matches!(ty, Ty::Applied(_)) {
            return self.list_input(ty);
        }
        if matches!(ty, Ty::Entity(_)) {
            let (_, f) = self.program.constructor(ty)?;
            let fields = self.inputs(f)?;
            for (_, pred) in &f.contracts {
                let ok = self.expr(pred, &fields, "true")?.holds();
                self.text.push_str(&format!("(assert {ok})\n"));
            }
            self.construct(ty, &fields)
        } else {
            let p = self.leaf(ty)?;
            let valid = match self.program.0.domain.labels(ty) {
                Some(members) => {
                    format!("(and (>= {p} 0) (< {p} {}))", members.len())
                }
                _ if ty == Ty::Bool => "true".into(),
                _ => self.valid(ty, &p)?,
            };
            self.text.push_str(&format!("(assert {valid})\n"));
            Ok(p)
        }
    }
    pub fn inputs(&mut self, f: &Function) -> Checked<Env> {
        if !f.sig.generics.is_empty() || f.sig.params.len() > 128 {
            return Err("Generic signature or parameter limit");
        }
        let mut env = Env::new();
        for (name, t) in &f.sig.params {
            env.insert(name.clone(), self.input(*t)?);
        }
        Ok(env)
    }
}

impl Encoding<'_> {
    // The raw array, its padding and the fallback are private implementation
    // details. Equality observes only length and valid positions, including
    // when lists are nested in records or generated outcomes.
    pub(super) fn equality(&mut self, ty: Ty, a: &str, b: &str) -> Checked<String> {
        if self.lists.is_empty() {
            return Ok(format!("(= {a} {b})"));
        }
        if self.program.0.lists.contains_key(&ty) {
            let (id, _) = self.list_type(ty)?;
            return Ok(format!(
                "(and (= (size{id} {a}) (size{id} {b})) (forall ((k Int)) (=> (and (<= 0 k) (< k (size{id} {a}))) (= (read{id} {a} k) (read{id} {b} k)))))"
            ));
        }
        if let Ty::Entity(_) = ty {
            let (_, constructor) = self.program.constructor(ty)?;
            let mut eq = String::from("(and true");
            for (field, field_ty) in &constructor.sig.params {
                let left = self.project(ty, field, a)?;
                let right = self.project(ty, field, b)?;
                let same = self.equality(*field_ty, &left, &right)?;
                eq.push(' ');
                eq.push_str(&self.bind(Ty::Bool, same)?);
            }
            eq.push(')');
            return Ok(eq);
        }
        if let (Ty::Named(id), Some(Kind::Outcome { value, .. })) =
            (ty, self.program.0.domain.kind(ty))
        {
            let payload = self.equality(
                *value,
                &format!("(payload{id} {a})"),
                &format!("(payload{id} {b})"),
            )?;
            return Ok(format!(
                "(and (= ((_ is accepted{id}) {a}) ((_ is accepted{id}) {b})) (ite ((_ is accepted{id}) {a}) {payload} (= (reason{id} {a}) (reason{id} {b}))))"
            ));
        }
        Ok(format!("(= {a} {b})"))
    }
}
