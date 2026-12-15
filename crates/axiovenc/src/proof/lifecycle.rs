//! A site must be safe for every source. An edge needs one exact witness.
use super::{Answer, Checked, Encoding, Occurrence, Proofs, Verdict, literal};
use crate::{ir::Ty, tree::Node};
use serde_json::{Value, json};

impl Proofs<'_> {
    pub fn step(&self, site: Occurrence) -> Checked<Verdict> {
        match self.transition(site, None)? {
            Some(w) => Ok(Verdict::Violated(w)),
            None => Ok(Verdict::Proven),
        }
    }

    pub fn edge(&self, ty: Ty, from: &str, to: &str) -> Checked<Value> {
        let sites = self.steps.get(&ty).ok_or("No production transitions")?;
        let mut pending = "No feasible production site uses this edge";
        for &site in sites
            .iter()
            .filter(|s| matches!(&s.e.node, Node::Transition(_, target) if target == to))
        {
            match self.transition(site, Some(from)) {
                Ok(Some(w)) => return Ok(w),
                Ok(None) => (),
                Err(reason) => pending = reason,
            }
        }
        Err(pending)
    }

    // Capture after normal operand evaluation but before applying the edge
    // guard. Otherwise the transition itself would rule out every violation.
    fn transition(&self, site: Occurrence, expected_from: Option<&str>) -> Checked<Option<Value>> {
        let ty = site.e.ty;
        if self.steps.get(&ty).is_some_and(|sites| sites.len() > 256) {
            return Err("Lifecycle site limit");
        }
        let Node::Transition(_, to) = &site.e.node else {
            return Err("Expected transition");
        };
        let mut smt = Encoding::new(self.program);
        let point = smt.site(site.owner, site.e)?;
        let [source] = point.args.as_slice() else {
            return Err("Missing source state");
        };
        let condition = match expected_from {
            Some(from) => format!("(= {source} {})", smt.label(ty, from)?),
            None => format!("(not {})", smt.allowed(ty, source, to)?),
        };
        smt.observe(ty, source)?;
        let query = format!("(and {} {condition})", point.live);
        let model = match self.solver.query(&smt.text, &query, Some(&smt.params))? {
            Answer::Unsat => {
                if expected_from.is_none()
                    && self.solver.query(&smt.text, &point.live, None)? == Answer::Unsat
                {
                    return Err("No feasible input reaches this transition");
                }
                return Ok(None);
            }
            Answer::Sat(model) => model,
        };
        let (state, args) = model.split_last().ok_or("Missing transition model")?;
        let mut w = self
            .program
            .replay_transition(site.e, *state, expected_from, self.sources)
            .ok_or("Projected transition did not reproduce")?;
        w["caller"] = json!(site.name);
        w["callerInputs"] = self
            .program
            .caller_inputs(site.owner, args)
            .ok_or("Invalid caller inputs")?;
        // A legal label in isolation can still be inconsistent with the
        // proposed caller inputs or the selected branch.
        let mut pinned = smt.text;
        for ((param, _), value) in smt.params.iter().zip(&model) {
            pinned.push_str(&format!("(assert (= {param} {}))\n", literal(*value)));
        }
        if self.solver.query(&pinned, &query, None)? == Answer::Unsat {
            return Err("Transition model disagrees with the caller path");
        }
        Ok(Some(w))
    }
}

#[test]
fn transition_models_must_agree_with_the_graph_and_caller() {
    use super::{Scalar, backend::Solver};
    struct InvalidModel(i64);
    impl Solver for InvalidModel {
        fn query(
            &self,
            declarations: &str,
            _: &str,
            params: Option<&[(String, Ty)]>,
        ) -> Checked<Answer> {
            if declarations.is_empty() {
                return Ok(Answer::Sat(vec![]));
            }
            if params.is_none() {
                return Ok(Answer::Unsat);
            }
            Ok(Answer::Sat(vec![Scalar::Int(self.0)]))
        }
    }
    let files = crate::binding::pair(
        "lifecycle Order\n    initial\n        A\n    transitions\n        A -> B\n    terminal\n        B",
        "fn f()->Order{let o=initial(Order);return transition(o,B);}",
    );
    let program = crate::check(&files).unwrap();
    let ty = program.0.domain.names["Order"];
    for (i, reason) in [
        (-1, "Projected transition did not reproduce"),
        (0, "Projected transition did not reproduce"),
        (1, "Transition model disagrees with the caller path"),
        (2, "Projected transition did not reproduce"),
    ] {
        let solver = InvalidModel(i);
        let proofs = Proofs::new(&program, &files, &solver);
        assert_eq!(proofs.step(proofs.steps[&ty][0]), Err(reason));
        assert!(proofs.edge(ty, "A", "B").is_err());
    }
}
