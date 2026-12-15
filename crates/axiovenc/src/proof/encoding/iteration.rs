//! Immutable loop bodies cannot update the environment carried to the next
//! iteration. A quantified prefix can therefore describe all prior steps.
use super::{Checked, Encoding, Env, Expr, Site, Term, Ty, range};
use crate::{ir::Function, proof::REPLAY_ITEMS, tree::Iteration};

struct Position {
    start: String,
    index: String,
    len: String,
    item: String,
}

impl<'a> Encoding<'a> {
    pub(super) fn list_type(&self, ty: Ty) -> Checked<(usize, Ty)> {
        let Ty::Applied(id) = ty else {
            return Err("Expected list type");
        };
        let item = *self
            .program
            .0
            .lists
            .get(&ty)
            .ok_or("Unsupported generic type")?;
        let domain = &self.program.0.domain;
        if !matches!(domain.base(item), Ty::Int | Ty::Decimal | Ty::Bool)
            && domain.labels(item).is_none()
        {
            return Err("Unsupported symbolic list element");
        }
        Ok((id, item))
    }

    fn valid_cell(&self, item: Ty, v: &str) -> Checked<String> {
        match self.program.0.domain.labels(item) {
            Some(members) => Ok(format!("(and (>= {v} 0) (< {v} {}))", members.len())),
            None if item == Ty::Bool => Ok("true".into()),
            None => self.valid(item, v),
        }
    }

    pub(super) fn list_sort(&mut self, ty: Ty) -> Checked<String> {
        let (id, item) = self.list_type(ty)?;
        if self.lists.insert(id) {
            let sort = self.sort(item)?;
            let valid = self.valid_cell(item, "cell")?;
            self.text.push_str(&format!(
                "(declare-datatype L{id} ((list{id} (size{id} Int) (data{id} (Array Int {sort})) (fallback{id} {sort}))))\n(define-fun read{id} ((xs L{id}) (i Int)) {sort} (let ((cell (select (data{id} xs) i))) (ite {valid} cell (fallback{id} xs))))\n"
            ));
        }
        Ok(format!("L{id}"))
    }

    // Only the projection for interpreter replay is finite. No upper bound
    // other than signed length is imposed on the SMT input.
    pub(super) fn observe_list(&mut self, ty: Ty, x: &str) -> Checked<()> {
        let (id, item) = self.list_type(ty)?;
        self.observe(Ty::Int, &format!("(size{id} {x})"))?;
        let pad = if item == Ty::Bool { "false" } else { "0" };
        for i in 0..REPLAY_ITEMS {
            self.observe(
                item,
                &format!("(ite (< {i} (size{id} {x})) (read{id} {x} {i}) {pad})"),
            )?;
        }
        Ok(())
    }

    pub(super) fn list_input(&mut self, ty: Ty) -> Checked<String> {
        let (id, item) = self.list_type(ty)?;
        let sort = self.list_sort(ty)?;
        let x = format!("xs{}", self.params.len());
        let len = format!("n{x}");
        let cell_sort = self.sort(item)?;
        // Map arbitrary raw arrays onto exactly the well-typed snapshots.
        // Every valid input is its own preimage. Empty element types may
        // still have an empty list. Read only cells within the given length.
        let fallback = format!("default{x}");
        let valid_default = self.valid_cell(item, &fallback)?;
        self.text.push_str(&format!(
            "(declare-const {len} Int)\n(assert (and (>= {len} 0) {}))\n(declare-const cells{x} (Array Int {cell_sort}))\n(declare-const {fallback} {cell_sort})\n(assert (=> (> {len} 0) {valid_default}))\n(define-fun {x} () {sort} (list{id} {len} cells{x} {fallback}))\n", range(&len)
        ));
        self.observe_list(ty, &x)?;
        Ok(x)
    }

    pub(super) fn list_literal(
        &mut self,
        ty: Ty,
        items: &[Expr<Ty>],
        env: &Env,
        live: &str,
    ) -> Checked<Term> {
        let (id, item) = self.list_type(ty)?;
        let sort = self.sort(item)?;
        let pad = if item == Ty::Bool { "false" } else { "0" };
        let mut data = format!("((as const (Array Int {sort})) {pad})");
        let mut safe = live.to_owned();
        for (i, e) in items.iter().enumerate() {
            let t = self.expr(e, env, &safe)?;
            safe = self.bind(Ty::Bool, format!("(and {safe} {})", t.safe))?;
            data = format!("(store {data} {i} {})", t.value);
        }
        Ok(Term {
            value: self.bind(ty, format!("(list{id} {} {data} {pad})", items.len()))?,
            safe,
        })
    }

    pub fn loop_site(
        &mut self,
        owner: &Function,
        loop_: &'a Iteration<Ty>,
        clause: Option<usize>,
    ) -> Checked<Site> {
        self.probe = Some((loop_.span, clause));
        let result = self.site(owner, &loop_.list);
        self.probe = None;
        result
    }

    pub(super) fn iterate(
        &mut self,
        loop_: &Iteration<Ty>,
        env: &Env,
        live: &str,
        returns: &mut Vec<(String, String)>,
    ) -> Checked<String> {
        if loop_.invariants.is_empty() {
            return Err("Loop has no invariant");
        }
        self.walk(&loop_.list, env, live, |this, head| {
            let Position {
                start,
                index,
                len,
                item,
            } = head;
            let mut inner = env.clone();
            let probe = this
                .probe
                .filter(|(span, _)| *span == loop_.span && this.depth == 0);
            if let Some(cursor) = &loop_.cursor {
                inner.insert(cursor.text.clone(), index.clone());
            }
            let mut active = start.clone();
            for (i, pred) in loop_.invariants.iter().enumerate() {
                let holds = this.expr(pred, &inner, &active)?.holds();
                if matches!(probe,Some((_,Some(n))) if n==i) {
                    this.captured = Some(Site {
                        live: active.clone(),
                        undefined: None,
                        args: vec![holds.clone()],
                    });
                }
                active = this.bind(Ty::Bool, format!("(and {active} {holds})"))?;
            }
            let exit = this.bind(Ty::Bool, format!("(and {active} (= {index} {len}))"))?;
            let in_body = this.bind(Ty::Bool, format!("(and {active} (< {index} {len}))"))?;
            inner.insert(loop_.item.text.clone(), item.clone());
            let next = this.block(&loop_.body, inner, in_body, returns)?;
            if let Some((_, None)) = probe {
                let inc = format!("(+ {index} 1)");
                let rank = format!("(- {len} {index})");
                let after = format!("(- {len} {inc})");
                let good = format!(
                    "(and (>= {rank} 0) (=> {next} (and {} (>= {after} 0) (< {after} {rank}))))",
                    range(&inc)
                );
                this.captured = Some(Site {
                    live: start.clone(),
                    undefined: None,
                    args: vec![good],
                });
            }
            Ok((exit, next))
        })
    }

    pub(super) fn prefix_count(
        &mut self,
        list: &Expr<Ty>,
        check: &Expr<Ty>,
        env: &Env,
        live: &str,
    ) -> Checked<Term> {
        self.walk(list, env, live, |this, head| {
            let Position {
                start,
                index,
                len,
                item,
            } = head;
            let mut inner = env.clone();
            inner.insert("@item".into(), item.clone());
            let active = this.bind(Ty::Bool, format!("(and {start} (< {index} {len}))"))?;
            let test = this.expr(check, &inner, &active)?;
            let next = this.bind(Ty::Bool, format!("(and {active} {})", test.holds()))?;
            let safe = this.bind(
                Ty::Bool,
                format!("(and {start} (or (= {index} {len}) {}))", test.safe),
            )?;
            Ok((
                Term {
                    value: index.clone(),
                    safe,
                },
                next,
            ))
        })
    }

    // Every walk gets a fresh stopping position, including successive walks
    // of the same list in the implementation and its contract.
    fn walk<R>(
        &mut self,
        list: &Expr<Ty>,
        env: &Env,
        live: &str,
        step: impl FnOnce(&mut Self, &Position) -> Checked<(R, String)>,
    ) -> Checked<R> {
        if self.iteration_terms.is_some() {
            return Err("Nested symbolic iteration is unsupported");
        }
        let xs = self.expr(list, env, live)?;
        let (id, _) = self.list_type(list.ty)?;
        let len = self.bind(Ty::Int, format!("(size{id} {})", xs.value))?;
        let start = self.bind(Ty::Bool, format!("(and {live} {})", xs.safe))?;
        let index = format!("i{}", self.next);
        self.next += 1;
        self.text
            .push_str(&format!("(declare-const {index} Int)\n"));
        let previous = self.captured.take();
        self.iteration_terms = Some(vec![]);
        let item = format!("(read{id} {} {index})", xs.value);
        let head = Position {
            start,
            index,
            len,
            item,
        };
        let step = step(self, &head);
        let Position {
            start, index, len, ..
        } = head;
        let terms = self
            .iteration_terms
            .take()
            .ok_or("Missing iteration scope")?;
        let (output, next) = match step {
            Ok(step) => step,
            Err(reason) => {
                // A captured site is unsound until the full prefix is known.
                self.captured = previous;
                return Err(reason);
            }
        };
        let inside = self.captured.is_some();
        if previous.is_some() {
            self.captured = previous;
        }

        // Rebind the index and each generated intermediate at earlier heads.
        // Never quantify over a single precomputed value from the selected head.
        let mut prefix = format!(
            "(forall ((prior Int)) (=> (and (<= 0 prior) (< prior {index})) (let (({index} prior)) "
        );
        for (name, expr) in &terms {
            prefix.push_str(&format!("(let (({name} {expr})) "));
        }
        prefix.push_str(&next);
        prefix.push_str(&")".repeat(terms.len() + 3));
        // A site may be visited in any iteration. A normal continuation or
        // return must instead be computed at the unique first stopping index.
        let stop = if inside {
            "true".into()
        } else {
            format!("(not {next})")
        };
        self.text.push_str(&format!(
            "(assert (=> {start} (and (<= 0 {index}) (<= {index} {len}) {prefix} {stop})))\n"
        ));
        Ok(output)
    }
}
