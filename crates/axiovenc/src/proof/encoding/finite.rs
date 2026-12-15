//! Finite values use stable indices within a checked nominal type.
use super::{Checked, Decision, Encoding, Env, Kind, Term, Ty};
use crate::{
    ir::Function,
    tree::{Arm, Expr},
};

impl Encoding<'_> {
    pub fn label(&self, ty: Ty, name: &str) -> Checked<usize> {
        self.program
            .0
            .domain
            .labels(ty)
            .and_then(|labels| labels.iter().position(|label| label == name))
            .ok_or("Unknown finite variant")
    }

    pub fn allowed(&self, ty: Ty, source: &str, target: &str) -> Checked<String> {
        let Some(Kind::Lifecycle(graph)) = self.program.0.domain.kind(ty) else {
            return Err("Expected lifecycle");
        };
        let mut allowed = String::from("(or false");
        for (index, state) in graph.states.iter().enumerate() {
            if graph.allows(state, target) {
                allowed.push_str(&format!(" (= {source} {index})"));
            }
        }
        allowed.push(')');
        Ok(allowed)
    }

    // A caller can match only normal outcomes. A trap in a rejection guard,
    // an exit predicate or a failure guarantee cannot select either arm.
    pub(super) fn outcome(
        &mut self,
        ty: Ty,
        f: &Function,
        env: &Env,
        paths: Decision,
        success: Term,
    ) -> Checked<Term> {
        let (Ty::Named(id), Some(Kind::Outcome { error, .. })) =
            (ty, self.program.0.domain.kind(ty))
        else {
            return Err("Expected operation outcome");
        };
        let rejected = self.checked_rejection(f, env, &paths)?;
        let mut value = self.bind(ty, format!("(accepted{id} {})", success.value))?;
        for ((reason, _), guard) in f.branches.rejects.iter().zip(paths.guards) {
            let index = self.label(*error, &reason.text)?;
            value = self.bind(
                ty,
                format!("(ite {} (rejected{id} {index}) {value})", guard.selected),
            )?;
        }
        Ok(Term {
            value,
            safe: self.bind(Ty::Bool, format!("(or {} {rejected})", success.safe))?,
        })
    }

    pub(super) fn selection(
        &mut self,
        subject: &Expr<Ty>,
        arms: &[Arm<Ty>],
        env: &Env,
        live: &str,
    ) -> Checked<Term> {
        let term = self.expr(subject, env, live)?;
        let path = self.bind(Ty::Bool, format!("(and {live} {})", term.safe))?;
        let x = term.value;
        // An expression site inside an arm depends only on that arm's prefix.
        let selected = self
            .target
            .filter(|_| self.depth == 0 && self.iteration_terms.is_none())
            .and_then(|target| {
                arms.iter()
                    .position(|arm| crate::effects::contains(&arm.value, target))
            });
        let mut result: Option<Term> = None;
        for (i, arm) in arms.iter().enumerate() {
            if selected.is_some_and(|index| i != index) {
                continue;
            }
            let mut local = env.clone();
            let label = &arm.label.text;
            let test = match (subject.ty, &arm.binding) {
                (Ty::Bool, None) => format!("(= {x} {label})"),
                (Ty::Named(id), Some(name))
                    if matches!(
                        self.program.0.domain.kind(subject.ty),
                        Some(Kind::Outcome { .. })
                    ) =>
                {
                    let (tag, field) = match label.as_str() {
                        "Ok" => ("accepted", "payload"),
                        "Err" => ("rejected", "reason"),
                        _ => return Err("Unknown outcome arm"),
                    };
                    local.insert(name.text.clone(), format!("({field}{id} {x})"));
                    format!("((_ is {tag}{id}) {x})")
                }
                (ty, None) => format!("(= {x} {})", self.label(ty, label)?),
                _ => return Err("Unsupported match subject"),
            };
            let taken = self.bind(Ty::Bool, format!("(and {path} {test})"))?;
            let arm_term = self.expr(&arm.value, &local, &taken)?;
            let safe = self.bind(Ty::Bool, format!("(and {taken} {})", arm_term.safe))?;
            result = Some(match result {
                None => Term {
                    value: arm_term.value,
                    safe,
                },
                Some(prev) => Term {
                    value: self.bind(
                        arm.value.ty,
                        format!("(ite {taken} {} {})", arm_term.value, prev.value),
                    )?,
                    safe: self.bind(Ty::Bool, format!("(or {safe} {})", prev.safe))?,
                },
            });
        }
        result.ok_or("Missing match arm")
    }
}
