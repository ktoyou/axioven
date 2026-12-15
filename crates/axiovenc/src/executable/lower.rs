use super::{Action, Block, Bound, Executable, Kind, Routine, Site, Slot, Step};
use crate::{
    Program, Result, Span,
    domain::{Bound as SourceBound, Kind as DomainKind},
    error,
    ir::{Function, Ty},
    tree::{Expr, Node, Op, Stmt},
};
use std::collections::BTreeMap;

type Names = BTreeMap<String, Slot>;

fn unsupported(span: Span, why: &str) -> Box<crate::Diagnostic> {
    error("E6001", "lowering", span, why)
}

struct Lower<'a> {
    program: &'a Program,
    module: Executable,
    // Allocate IDs as references are discovered. A recursive edge reuses its ID.
    ids: BTreeMap<String, usize>,
    queue: Vec<String>,
    literals: BTreeMap<String, i64>,
    slots: Vec<Kind>,
}

impl Program {
    /// Lower the checked application entry and every statically referenced body.
    pub fn executable(&self) -> Result<Executable> {
        let (entry, f) = self
            .0
            .functions
            .iter()
            .find(|(n, _)| !n.starts_with('@') && n.rsplit('.').next() == Some("main"))
            .ok_or_else(|| unsupported(Span::NONE, "An executable requires main"))?;
        if f.sig.params.len() != usize::from(self.explicit_console())
            || f.sig.output != Ty::Unit
            || !f.branches.rejects.is_empty()
        {
            return Err(unsupported(
                f.sig.span,
                "Expected a non-rejecting Unit main with only the granted parameters",
            ));
        }
        self.lower_entry(entry, self.explicit_console())
    }

    pub(super) fn lower_entry(&self, entry: &str, writer: bool) -> Result<Executable> {
        let mut lower = Lower {
            program: self,
            module: Executable {
                functions: vec![],
                strings: vec![],
                sites: vec![],
                writer,
            },
            ids: BTreeMap::new(),
            queue: vec![],
            literals: BTreeMap::new(),
            slots: vec![],
        };
        lower.reference(entry);
        while let Some(name) = lower.queue.get(lower.module.functions.len()).cloned() {
            let f = self
                .0
                .functions
                .get(&name)
                .ok_or_else(|| unsupported(Span::NONE, "Missing checked callee"))?;
            let routine = lower.function(name, f)?;
            lower.module.functions.push(routine);
        }
        Ok(lower.module)
    }
}

impl Lower<'_> {
    fn reference(&mut self, name: &str) -> usize {
        if let Some(id) = self.ids.get(name) {
            return *id;
        }
        let id = self.queue.len();
        self.ids.insert(name.into(), id);
        self.queue.push(name.into());
        id
    }
    fn site(&mut self, span: Span) -> Site {
        let i = self.module.sites.len();
        self.module.sites.push(span);
        i
    }
    fn slot(&mut self, ty: Ty, span: Span) -> Result<Slot> {
        let kind = match self.program.0.domain.base(ty) {
            Ty::Int => Kind::Int,
            Ty::Decimal => Kind::Decimal,
            Ty::String => Kind::Text,
            Ty::Bool => Kind::Bool,
            Ty::Unit => Kind::Unit,
            Ty::ConsoleWriter => Kind::Writer,
            _ => return Err(unsupported(span, "Executable IR v1 requires scalar data")),
        };
        let i = self.slots.len();
        if i >= 4096 {
            return Err(unsupported(span, "Executable frame exceeds 4096 slots"));
        }
        self.slots.push(kind);
        Ok(i)
    }
    fn function(&mut self, name: String, f: &Function) -> Result<Routine> {
        let span = f.sig.span;
        if f.constructor || !f.sig.generics.is_empty() || !f.branches.rejects.is_empty() {
            return Err(unsupported(
                span,
                "Executable IR v1 requires a monomorphic function without rejection outcomes",
            ));
        }
        if f.sig.params.len() > 64 {
            return Err(unsupported(
                span,
                "Executable calls support at most 64 parameters",
            ));
        }
        let site = self.site(span);
        let mut params = Names::new();
        for (n, ty) in &f.sig.params {
            params.insert(n.clone(), self.slot(*ty, span)?);
        }
        let result = self.slot(f.sig.output, span)?;
        let mut body = vec![];
        let mut exit = vec![];
        for (post, e) in &f.contracts {
            let mut env = params.clone();
            let block = if *post {
                env.insert("result".into(), result);
                &mut exit
            } else {
                &mut body
            };
            let condition = self.expr(e, &env, block, 1)?;
            block.push(Step {
                site: self.site(e.span),
                action: Action::Contract {
                    condition,
                    post: *post,
                },
            });
        }
        self.statements(&f.body, params, &mut body, 1)?;
        Ok(Routine {
            name,
            site,
            result,
            slots: std::mem::take(&mut self.slots),
            body,
            exit,
        })
    }
    fn statements(
        &mut self,
        stmts: &[Stmt<Ty>],
        mut env: Names,
        out: &mut Block,
        d: usize,
    ) -> Result<()> {
        for s in stmts {
            match s {
                Stmt::For(loop_) => {
                    return Err(unsupported(
                        loop_.span,
                        "Collection iteration requires the tree interpreter",
                    ));
                }
                Stmt::Let(n, e) => {
                    let v = self.expr(e, &env, out, d + 1)?;
                    env.insert(n.text.clone(), v);
                }
                Stmt::Eval(e) => {
                    self.expr(e, &env, out, d + 1)?;
                }
                Stmt::Return(span, e) => {
                    let site = self.site(*span);
                    let value = if let Some(e) = e {
                        self.expr(e, &env, out, d + 1)?
                    } else {
                        let dst = self.slot(Ty::Unit, *span)?;
                        out.push(Step {
                            site,
                            action: Action::Set(dst, 0),
                        });
                        dst
                    };
                    out.push(Step {
                        site,
                        action: Action::Leave(value),
                    });
                }
                Stmt::If(c, yes, no) => {
                    let site = self.site(c.span);
                    out.push(Step {
                        site,
                        action: Action::Depth(d),
                    });
                    let cond = self.expr(c, &env, out, d + 1)?;
                    let (mut a, mut b) = (vec![], vec![]);
                    self.statements(yes, env.clone(), &mut a, d + 1)?;
                    self.statements(no, env.clone(), &mut b, d + 1)?;
                    out.push(Step {
                        site,
                        action: Action::Branch(cond, a, b),
                    });
                }
            }
        }
        Ok(())
    }

    fn expr(&mut self, e: &Expr<Ty>, env: &Names, out: &mut Block, d: usize) -> Result<Slot> {
        let span = e.span;
        let site = self.site(span);
        out.push(Step {
            site,
            action: Action::Depth(d),
        });
        if let Node::Name(n) = &e.node {
            return env
                .get(n)
                .copied()
                .ok_or_else(|| unsupported(span, "Missing lowered binding"));
        }
        let dst = self.slot(e.ty, span)?;
        let action = match &e.node {
            Node::Int(n) => Action::Set(dst, *n),
            Node::Decimal(n) => Action::Set(dst, n.0),
            Node::Bool(b) => Action::Set(dst, i64::from(*b)),
            Node::Str(s) => {
                let id = *self.literals.entry(s.clone()).or_insert_with(|| {
                    let id = self.module.strings.len() as i64;
                    self.module.strings.push(s.clone());
                    id
                });
                Action::Set(dst, id)
            }
            Node::Wrap(arg) => Action::Copy(dst, self.expr(arg, env, out, d + 1)?),
            Node::Unary(op, arg) => Action::Unary(dst, *op, self.expr(arg, env, out, d + 1)?),
            Node::Binary(op, a, b) => {
                let left = self.expr(a, env, out, d + 1)?;
                if matches!(op, Op::And | Op::Or) {
                    let mut taken = vec![];
                    let right = self.expr(b, env, &mut taken, d + 1)?;
                    taken.push(Step {
                        site,
                        action: Action::Copy(dst, right),
                    });
                    let skip = vec![Step {
                        site,
                        action: Action::Copy(dst, left),
                    }];
                    if *op == Op::And {
                        Action::Branch(left, taken, skip)
                    } else {
                        Action::Branch(left, skip, taken)
                    }
                } else {
                    let right = self.expr(b, env, out, d + 1)?;
                    Action::Binary(dst, *op, left, right)
                }
            }
            Node::Call(n, args) => {
                if n != "print" && !self.program.0.functions.contains_key(n) {
                    return Err(unsupported(
                        span,
                        "Unsupported built-in in executable IR v1",
                    ));
                }
                let args = args
                    .iter()
                    .map(|arg| self.expr(arg, env, out, d + 1))
                    .collect::<Result<Vec<_>>>()?;
                // Guard the call itself only after all arguments have completed.
                out.push(Step {
                    site,
                    action: Action::Depth(d + 1),
                });
                if n == "print" {
                    let (writer, value) = match args.as_slice() {
                        [v] if !self.module.writer => (None, *v),
                        [w, v] if self.module.writer => (Some(*w), *v),
                        _ => return Err(unsupported(span, "Invalid checked console call")),
                    };
                    Action::Print { dst, value, writer }
                } else {
                    Action::Call {
                        dst,
                        target: self.reference(n),
                        args,
                        depth: d + 1,
                    }
                }
            }
            Node::Match(subject, arms) if subject.ty == Ty::Bool => {
                let test = self.expr(subject, env, out, d + 1)?;
                let (mut yes, mut no) = (vec![], vec![]);
                for arm in arms {
                    let branch = if arm.label.text == "true" {
                        &mut yes
                    } else {
                        &mut no
                    };
                    let value = self.expr(&arm.value, env, branch, d + 1)?;
                    branch.push(Step {
                        site,
                        action: Action::Copy(dst, value),
                    });
                }
                Action::Branch(test, yes, no)
            }
            _ => {
                return Err(unsupported(
                    span,
                    "Unsupported expression in executable IR v1",
                ));
            }
        };
        out.push(Step { site, action });
        if matches!(e.node, Node::Wrap(_) | Node::Unary(..) | Node::Binary(..))
            && let Some(DomainKind::Refined { checks, .. }) = self.program.0.domain.kind(e.ty)
        {
            for c in checks {
                let bound = match c.kind {
                    SourceBound::Minimum(n) => Bound::Minimum(n),
                    SourceBound::Maximum(n) => Bound::Maximum(n),
                    SourceBound::Precision(p) => Bound::Precision(p),
                    SourceBound::Nonempty => Bound::Nonempty,
                    SourceBound::Length(n) => Bound::Length(n),
                };
                let rule = self.site(c.span);
                out.push(Step {
                    site,
                    action: Action::Validate {
                        value: dst,
                        bound,
                        rule,
                    },
                });
            }
        }
        Ok(dst)
    }
}
