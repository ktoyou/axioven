use crate::{
    Program, Sources, Span,
    domain::Kind,
    ir::{Function, Ty},
    proof::{Branch, Occurrence, Proofs, Verdict},
};
use serde_json::{Value, json};

enum Obligation<'a> {
    Contract(&'a Function, usize),
    Constraint(Ty, usize),
    Branch(&'a Function, Branch),
    Edge(Ty, &'a str, &'a str),
    Step(Occurrence<'a>),
    Loop(&'a Function, &'a crate::tree::Iteration<Ty>, Option<usize>),
    Other(&'a str),
}

#[derive(Default)]
struct Counts {
    missing: usize,
    proven: usize,
    violated: usize,
}
struct Report<'a> {
    sources: &'a Sources,
    requirements: Vec<Value>,
    proofs: Option<Proofs<'a>>,
    counts: Counts,
}
impl Report<'_> {
    fn assumptions(&self, f: &Function, prefix: usize) -> Value {
        let rules = f
            .contracts
            .iter()
            .filter(|(post, _)| !*post)
            .map(|(_, e)| self.sources.snippet(e.span).unwrap_or_default().to_owned());
        let earlier = f.branches.rejects.iter().take(prefix).map(|(_, e)| {
            format!(
                "false guard ({})",
                self.sources.snippet(e.span).unwrap_or_default()
            )
        });
        json!(rules.chain(earlier).collect::<Vec<_>>())
    }

    fn record(
        &mut self,
        name: &str,
        id: &str,
        obligation: Obligation<'_>,
        span: Span,
        implementation: Span,
        mechanism: &str,
    ) {
        let kind = match obligation {
            Obligation::Contract(f, _) if f.constructor => "invariant",
            Obligation::Contract(f, i) if f.contracts[i].0 => "ensures",
            Obligation::Contract(..) => "requires",
            Obligation::Constraint(..) => "constraint",
            Obligation::Branch(_, Branch::Reject(_)) => "reject",
            Obligation::Branch(_, Branch::Failure(_)) => "failure",
            Obligation::Edge(..) => "transition",
            Obligation::Step(_) => "transitionSite",
            Obligation::Loop(_, _, Some(_)) => "loopInvariant",
            Obligation::Loop(_, _, None) => "loopProgress",
            Obligation::Other(kind) => kind,
        };
        let mut row = json!({
            "requirementId":format!("{name}.{id}"),"symbol":name,"kind":kind,
            "condition":self.sources.snippet(span),
            "specification":self.sources.location(span),"implementation":self.sources.location(implementation),
            "assumptions":["Execution uses the checked interpreter"]
        });
        let mut evidence =
            vec![json!({"mechanism":"type and purity checks","result":"StaticChecked"})];
        if kind == "unchanged" {
            evidence.push(json!({"mechanism":mechanism,"result":"StaticChecked"}));
            row["limitations"] = json!(["Immutable arguments only. No external storage guarantee"]);
        } else {
            evidence.push(json!({"mechanism":mechanism,"result":"RuntimeEnforced"}));
            if let Some(proofs) = &self.proofs {
                let outcome = match obligation {
                    Obligation::Loop(f, loop_, clause) => {
                        row["proofScope"] = if clause.is_some() {
                            json!(
                                "Every reached loop head, including empty input and normal exhaustion"
                            )
                        } else {
                            json!(
                                "Remaining length is nonnegative and decreases on every normal advance, assuming individual steps complete"
                            )
                        };
                        row["cursor"] = json!(loop_.cursor.as_ref().map(|n| &n.text));
                        proofs
                            .ready
                            .and_then(|_| proofs.iteration(name, f, loop_, clause))
                    }
                    Obligation::Edge(ty, from, to) => {
                        row["from"] = json!(from);
                        row["to"] = json!(to);
                        row["implementation"] = Value::Null;
                        row["proofScope"] =
                            json!("A feasible production site uses this directed edge");
                        proofs
                            .ready
                            .and_then(|_| proofs.edge(ty, from, to))
                            .map(|w| {
                                row["implementation"] = w["call"].clone();
                                row["transitionWitness"] = w;
                                Verdict::Proven
                            })
                    }
                    Obligation::Step(site) => {
                        row["caller"] = json!(site.name);
                        row["condition"] = json!(self.sources.snippet(site.e.span));
                        row["proofScope"] = json!(
                            "Every normally evaluated source at this reachable site permits the requested transition"
                        );
                        proofs.ready.and_then(|_| proofs.step(site))
                    }
                    Obligation::Branch(f, branch) => {
                        match branch {
                            Branch::Reject(i) => {
                                let reason = &f.branches.rejects[i].0;
                                row["reason"] = json!(reason.text);
                                row["reasonLocation"] = self.sources.location(reason.span);
                                row["implementation"] = self.sources.location(f.sig.span);
                                row["guardIndex"] = json!(i + 1);
                                row["assumptions"] = self.assumptions(f, i);
                                row["proofScope"] = json!(
                                    "Safe whenever reached and selectable as the first matching guard"
                                );
                            }
                            Branch::Failure(_) => {
                                row["assumptions"] = self.assumptions(f, 0);
                                row["proofScope"] = json!(
                                    "Every first-match rejection on the original inputs, independent of other failure clauses"
                                );
                            }
                        }
                        proofs.ready.and_then(|_| proofs.branch(f, branch)).map(
                            |(verdict, witness)| {
                                if let Some(w) = witness {
                                    row["selectionWitness"] = w
                                }
                                verdict
                            },
                        )
                    }
                    Obligation::Constraint(ty, i) => {
                        row["proofScope"] = json!(
                            "All production constructions and refined arithmetic, excluding fixtures"
                        );
                        proofs.ready.and_then(|_| proofs.constraint(ty, i))
                    }
                    Obligation::Contract(f, i) => {
                        if f.constructor {
                            row["proofScope"] =
                                json!("All production constructors, excluding fixtures");
                        } else if f.contracts[i].0 {
                            row["assumptions"] = self.assumptions(f, f.branches.rejects.len());
                            row["proofScope"] = json!(
                                "Valid typed inputs on the success path, checked body and this exit predicate"
                            );
                        } else {
                            row["proofScope"] = json!(
                                "Production calls under caller path conditions, direct scalar literals checked unconditionally"
                            );
                        }
                        proofs.ready.and_then(|_| proofs.check(name, f, i))
                    }
                    _ => Err("Unsupported requirement kind"),
                };
                row["limitations"] =
                    json!(["No external state or caller guarantees beyond the proof scope"]);
                let status = match outcome {
                    Ok(Verdict::Proven) => {
                        self.counts.proven += 1;
                        "Proven"
                    }
                    Ok(Verdict::Violated(witness)) => {
                        self.counts.violated += 1;
                        row["counterexample"] = witness;
                        "Violated"
                    }
                    Err(reason) => {
                        row["limitations"] = json!([reason]);
                        "Unknown"
                    }
                };
                if status != "Proven" {
                    self.counts.missing += 1
                }
                row["formalVerification"] = json!(status);
                evidence.push(json!({"mechanism":"SMT-LIB / Z3","result":status}));
            } else {
                self.counts.missing += 1;
                evidence.push(json!({"mechanism":"formal proof","result":"Unknown"}));
                row["limitations"] =
                    json!(["Only executed paths are guarded", "No solver selected"]);
            }
        }
        row["evidence"] = Value::Array(evidence);
        self.requirements.push(row);
    }
}
impl Program {
    /// Static evidence for the protected-value boundary in this project.
    pub fn protected_values(&self) -> Option<Value> {
        (!self.0.protected.is_empty()).then(|| {
            json!({
                "status": "StaticChecked",
                "observations": ["print", "equality"],
                "scope": "Typed values after protect, including aggregates and generic calls"
            })
        })
    }

    /// Report mechanisms without executing main or examples. Use the original source collection.
    pub fn verification(&self, sources: &Sources) -> Value {
        self.report(sources, None)
    }
    /// Ask a trusted z3 executable on PATH to check the supported obligations.
    pub fn verification_with_z3(&self, sources: &Sources) -> Value {
        self.report(sources, Some(Proofs::z3(self, sources)))
    }
    fn report(&self, sources: &Sources, proofs: Option<Proofs<'_>>) -> Value {
        let mut report = Report {
            sources,
            requirements: vec![],
            proofs,
            counts: Counts::default(),
        };
        for (name, f) in &self.0.functions {
            let mut ordinal = 0;
            crate::effects::loops(&f.body, &mut |loop_| {
                ordinal += 1;
                for (i, pred) in loop_.invariants.iter().enumerate() {
                    report.record(
                        name,
                        &format!("loop.{ordinal}.invariant.{}", i + 1),
                        Obligation::Loop(f, loop_, Some(i)),
                        pred.span,
                        loop_.span,
                        "interpreter loop head check",
                    );
                }
                if report.proofs.is_some() && !loop_.invariants.is_empty() {
                    report.record(
                        name,
                        &format!("loop.{ordinal}.progress"),
                        Obligation::Loop(f, loop_, None),
                        loop_.span,
                        loop_.span,
                        "finite snapshot iteration",
                    );
                }
            });
            for (index, (_, e)) in f.contracts.iter().enumerate() {
                report.record(
                    name,
                    &(index + 1).to_string(),
                    Obligation::Contract(f, index),
                    e.span,
                    f.sig.span,
                    "interpreter guard",
                );
            }
            for (index, (reason, e)) in f.branches.rejects.iter().enumerate() {
                report.record(
                    name,
                    &format!("reject.{}", index + 1),
                    Obligation::Branch(f, Branch::Reject(index)),
                    e.span,
                    reason.span,
                    &format!("ordered rejection as {name}Error.{}", reason.text),
                );
            }
            for (index, e) in f.branches.failure.iter().enumerate() {
                report.record(
                    name,
                    &format!("failure.{}", index + 1),
                    Obligation::Branch(f, Branch::Failure(index)),
                    e.span,
                    f.sig.span,
                    "rejection guard",
                );
            }
            for input in &f.branches.unchanged {
                report.record(
                    name,
                    &format!("unchanged.{}", input.text),
                    Obligation::Other("unchanged"),
                    input.span,
                    f.sig.span,
                    "immutable inputs and skipped implementation",
                );
            }
        }
        for (name, ty) in &self.0.domain.names {
            if let Some(Kind::Lifecycle(g)) = self.0.domain.kind(*ty) {
                for ((from, to), site) in &g.edges {
                    report.record(
                        name,
                        &format!("edge.{from}.{to}"),
                        Obligation::Edge(*ty, from, to),
                        *site,
                        *site,
                        "validated state graph and runtime edge check",
                    )
                }
                // Plain verification preserves the original graph-only report.
                // The solver additionally inventories sites, including targets
                // which have no incoming edge in the specification.
                if let Some(steps) = report
                    .proofs
                    .as_ref()
                    .and_then(|p| p.steps.get(ty))
                    .cloned()
                    && let Ty::Named(id) = *ty
                {
                    for (index, site) in steps.into_iter().enumerate() {
                        report.record(
                            name,
                            &format!("site.{}", index + 1),
                            Obligation::Step(site),
                            self.0.domain.sites[id],
                            site.e.span,
                            "runtime transition check",
                        );
                    }
                }
            }
            if let Some(Kind::Refined { checks, .. }) = self.0.domain.kind(*ty) {
                for (idx, c) in checks.iter().enumerate() {
                    report.record(
                        name,
                        &format!("constraint.{}", idx + 1),
                        Obligation::Constraint(*ty, idx),
                        c.span,
                        c.span,
                        "construction and arithmetic checks",
                    );
                }
            }
        }
        let Counts {
            missing,
            proven,
            violated,
        } = report.counts;
        let mut checks = vec!["binding", "types", "effects"];
        let mut result = json!({
            "schemaVersion": 1,"staticChecks": "StaticChecked",
            "formalVerification": "Unknown","solverAvailable": false,
            "missingProofs":missing,"requirements":report.requirements,
            "examplesDeclared":self.0.cases.len()
        });
        if let Some(policy) = self.architecture(sources) {
            result["architecture"] = policy;
            checks.push("architecture");
        }
        if let Some(evidence) = self.protected_values() {
            result["protectedValues"] = evidence;
            checks.push("protectedValues");
        }
        result["checks"] = json!(checks);
        if let Some(proofs) = report.proofs {
            result["solver"] = json!("z3");
            result["solverAvailable"] = json!(proofs.ready.is_ok());
            if let Err(reason) = proofs.ready {
                result["solverError"] = json!(reason)
            }
            result["proven"] = json!(proven);
            result["violated"] = json!(violated);
            result["formalVerification"] = json!(if violated > 0 {
                "Violated"
            } else if proven > 0 && missing == 0 {
                "Proven"
            } else {
                "Unknown"
            });
        }
        result
    }
}
