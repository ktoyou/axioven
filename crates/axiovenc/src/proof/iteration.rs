use super::{Answer, Checked, Encoding, Proofs, Verdict};
use crate::{
    ir::{Function, Ty},
    tree::Iteration,
};

impl Proofs<'_> {
    pub fn iteration(
        &self,
        name: &str,
        f: &Function,
        loop_: &Iteration<Ty>,
        clause: Option<usize>,
    ) -> Checked<Verdict> {
        let mut smt = Encoding::new(self.program);
        let site = smt.loop_site(f, loop_, clause)?;
        let [holds] = site.args.as_slice() else {
            return Err("Missing loop condition");
        };
        let invalid = format!("(and {} (not {holds}))", site.live);
        if let Answer::Sat(model) = self.solver.query(&smt.text, &invalid, Some(&smt.params))? {
            let i = clause.ok_or("Cannot establish a decreasing loop rank")?;
            if f.sig.console || name.rsplit('.').next() == Some("main") {
                return Err("Cannot replay the caller body in isolation");
            }
            return self
                .program
                .replay_iteration(f, loop_.invariants[i].span, &model, self.sources)
                .map(Verdict::Violated)
                .ok_or("Loop witness exceeds replay limits or did not reproduce");
        }
        if self.solver.query(&smt.text, &site.live, None)? == Answer::Unsat {
            return Err("No feasible input reaches this loop check");
        }
        Ok(Verdict::Proven)
    }
}
