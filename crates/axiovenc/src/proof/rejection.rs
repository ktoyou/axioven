//! COMP-VERIFY-003. Guard reachability is separate from universal safety.
use super::{Checked, Proofs, Verdict, backend::Answer, encoding::Encoding};
use crate::ir::Function;

#[derive(Clone, Copy)]
pub(crate) enum Branch {
    Reject(usize),
    Failure(usize),
}

impl Proofs<'_> {
    pub fn branch(
        &self,
        f: &Function,
        branch: Branch,
    ) -> Checked<(Verdict, Option<serde_json::Value>)> {
        let mut smt = Encoding::new(self.program);
        let env = smt.inputs(f)?;
        let count = match branch {
            Branch::Reject(i) => i + 1,
            Branch::Failure(_) => f.branches.rejects.len(),
        };
        let paths = smt.decision(f, &env, "true", count)?;
        let (invalid, domain) = match branch {
            Branch::Reject(i) => {
                let guard = &paths.guards[i];
                (guard.trap.clone(), guard.selected.clone())
            }
            Branch::Failure(i) => {
                let rejected = paths.rejected();
                let pred = smt.expr(&f.branches.failure[i], &env, &rejected)?;
                (format!("(and {rejected} (not {}))", pred.holds()), rejected)
            }
        };
        if let Answer::Sat(model) = self.solver.query(&smt.text, &invalid, Some(&smt.params))? {
            let witness = self
                .program
                .replay_branch(f, branch, &model, self.sources, true)
                .ok_or("Rejection counterexample did not reproduce")?;
            return Ok((Verdict::Violated(witness), None));
        }
        // A safe but unreachable reason has no evidence that it can win.
        let need_model = matches!(branch, Branch::Reject(_)).then_some(smt.params.as_slice());
        match (branch, self.solver.query(&smt.text, &domain, need_model)?) {
            (Branch::Reject(_), Answer::Unsat) => {
                Err("Guard cannot be the first match under the entry rules and earlier guards")
            }
            (Branch::Failure(_), Answer::Unsat) => Err("No admitted input selects a rejection"),
            (Branch::Failure(_), Answer::Sat(_)) => Ok((Verdict::Proven, None)),
            (Branch::Reject(_), Answer::Sat(model)) => self
                .program
                .replay_branch(f, branch, &model, self.sources, false)
                .map(|w| (Verdict::Proven, Some(w)))
                .ok_or("First-match witness did not reproduce"),
        }
    }
}

#[test]
fn branch_models_must_replay_at_the_requested_ordinal() {
    use super::{Scalar, backend::Solver};
    use crate::ir::Ty;
    use std::cell::Cell;
    struct WrongMatch(Cell<usize>);
    impl Solver for WrongMatch {
        fn query(&self, _: &str, _: &str, _: Option<&[(String, Ty)]>) -> Checked<Answer> {
            let step = self.0.get();
            self.0.set(step + 1);
            match step {
                0 => Ok(Answer::Sat(vec![])),               // Backend ready.
                1 => Ok(Answer::Unsat),                     // Guard evaluation is safe.
                2 => Ok(Answer::Sat(vec![Scalar::Int(0)])), // Actually selects guard 1.
                _ => Err("Unexpected query"),
            }
        }
    }
    let sources = crate::binding::pair(
        "spec Check\n    input\n        n: Int\n    output\n        y: Int\n    reject\n        when n is zero\n            Invalid\n        when n < 2\n            Invalid",
        "implement Check(n:Int)->Int{return n;}",
    );
    let p = crate::check(&sources).unwrap();
    let backend = WrongMatch(Cell::new(0));
    let proofs = Proofs::new(&p, &sources, &backend);
    let f = &p.0.functions["Check"];
    assert_eq!(
        proofs.branch(f, Branch::Reject(1)),
        Err("First-match witness did not reproduce")
    );
}
