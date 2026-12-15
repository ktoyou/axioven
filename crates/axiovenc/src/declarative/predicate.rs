use super::{Expr, K, Line, Node, Op, Result, Span, Token, invalid, word};

pub(super) enum Context<'a> {
    Operation {
        output: Option<&'a str>,
        inputs: &'a [(Token, Token)],
    },
    Concept,
    Invariant,
    Example,
}
fn expr(span: Span, node: Node<()>) -> Expr {
    Expr { span, ty: (), node }
}
fn binary(span: Span, op: Op, a: Expr, b: Expr) -> Expr {
    expr(span, Node::Binary(op, Box::new(a), Box::new(b)))
}
fn field(span: Span, base: &str, key: String) -> Node<()> {
    Node::Field(Box::new(expr(span, Node::Name(base.into()))), key)
}
impl Context<'_> {
    fn operand(&self, items: &[Token], span: Span) -> Result<Expr> {
        let mut tokens = items.to_vec();
        for t in &mut tokens {
            if word(t) == "=" {
                t.text = "==".into()
            } else if word(t) == "result" {
                return Err(invalid(
                    t.span,
                    "Refer to the named output in exit conditions",
                ));
            }
        }
        let mut e = crate::parser::operand(&tokens, span)?;
        self.resolve(&mut e)?;
        Ok(e)
    }
    fn resolve(&self, e: &mut Expr) -> Result<()> {
        match &mut e.node {
            Node::Name(n) => match self {
                Self::Operation {
                    output: Some(alias),
                    ..
                } if n == alias => *n = "result".into(),
                _ => (),
            },
            Node::Match(..) => return Err(invalid(e.span, "Match belongs in the implementation")),
            Node::List(args) => {
                for a in args {
                    self.resolve(a)?
                }
            }
            Node::Call(name, args)
                if matches!(self, Self::Example)
                    || matches!(name.as_str(), "get" | "len" | "Some" | "Ok" | "Err") =>
            {
                for arg in args {
                    self.resolve(arg)?
                }
            }
            Node::Call(..) => {
                return Err(invalid(
                    e.span,
                    "Use a declared concept instead of a function call",
                ));
            }
            Node::Field(a, _) | Node::Unary(_, a) => self.resolve(a)?,
            Node::Binary(_, a, b) => {
                self.resolve(a)?;
                self.resolve(b)?
            }
            _ => (),
        }
        Ok(())
    }
    // Project the same input paths into the explicitly returned state.
    fn project(&self, e: &mut Expr) -> Result<()> {
        let Self::Operation {
            output: Some(_),
            inputs,
        } = self
        else {
            return Err(invalid(e.span, "State changes require an exit condition"));
        };
        match &mut e.node {
            Node::Name(n) if inputs.iter().any(|(id, _)| id.text == *n) => {
                e.node = field(e.span, "result", n.clone())
            }
            Node::Field(base, _) => self.project(base)?,
            Node::Binary(Op::Add | Op::Sub, l, r) => {
                self.project(l)?;
                self.project(r)?
            }
            _ => return Err(invalid(e.span, "Expected input paths for a state change")),
        }
        Ok(())
    }
    fn concept(&self, subject: Expr, name: &Token, args: &[Token], span: Span) -> Result<Expr> {
        if name.kind != K::Id {
            return Err(invalid(name.span, "Expected concept name"));
        }
        let mut params = vec![subject];
        if !args.is_empty() {
            for arg in args.split(|t| word(t) == ",") {
                params.push(self.operand(arg, span)?)
            }
        }
        Ok(expr(span, Node::Call(format!("@{}", name.text), params)))
    }
    fn property(&self, left: Expr, tail: &[Token], span: Span) -> Result<Expr> {
        let (neg, property) = match tail {
            [t, rest @ ..] if word(t) == "not" => (true, rest),
            _ => (false, tail),
        };
        let op = match property {
            [a] if word(a) == "positive" => Some(Op::Gt),
            [a] if word(a) == "negative" => Some(Op::Lt),
            [a] if word(a) == "zero" => Some(Op::Eq),
            [a, b, c] if word(a) == "non" && word(b) == "-" && word(c) == "negative" => {
                Some(Op::Ge)
            }
            _ => None,
        };
        let value = if let Some(op) = op {
            binary(span, op, left, expr(span, Node::Int(0)))
        } else if let [a, b, c, d, rest @ ..] = property
            && [word(a), word(b), word(c), word(d)] == ["the", "number", "of", "leading"]
        {
            let split = rest
                .iter()
                .position(|t| word(t) == "satisfying")
                .ok_or_else(|| invalid(span, "Expected satisfying Concept(arguments)"))?;
            let [name, open, args @ .., close] = &rest[split + 1..] else {
                return Err(invalid(span, "Expected a concept with parentheses"));
            };
            if split == 0 || word(open) != "(" || word(close) != ")" {
                return Err(invalid(
                    span,
                    "Expected a list and a concept with parentheses",
                ));
            }
            let list = self.operand(&rest[..split], span)?;
            // The lexer excludes @ from source identifiers.
            let item = expr(span, Node::Name("@item".into()));
            let check = self.concept(item, name, args, span)?;
            let count = expr(span, Node::PrefixCount(Box::new(list), Box::new(check)));
            binary(span, Op::Eq, left, count)
        } else if let [a, b, label] = property
            && word(a) == "in"
            && word(b) == "state"
            && label.kind == K::Id
        {
            expr(span, Node::InState(Box::new(left), label.clone()))
        } else if let [name] = property {
            self.concept(left, name, &[], span)?
        } else {
            return Err(invalid(span, "Expected a property or concept after is"));
        };
        Ok(if neg {
            expr(span, Node::Unary(Op::Not, Box::new(value)))
        } else {
            value
        })
    }
    pub(super) fn predicate(&self, line: &Line) -> Result<Expr> {
        let span = line.span;
        for (i, t) in line.items.iter().enumerate() {
            if i == 0
                || !matches!(
                    word(t),
                    "is" | "must" | "satisfies" | "increases" | "decreases" | "remains"
                )
            {
                continue;
            }
            let (before, after) = line.items.split_at(i);
            if before.last().is_some_and(|p| word(p) == ".") {
                continue;
            }
            let Some((_, tail)) = after.split_first() else {
                break;
            };
            let left = self.operand(before, span)?;
            return match (word(t), tail) {
                ("is", _) => self.property(left, tail, span),
                ("satisfies", [name, open, args @ .., close])
                    if word(open) == "(" && word(close) == ")" =>
                {
                    self.concept(left, name, args, span)
                }
                ("must", [a, b, rhs @ ..]) if word(a) == "not" && word(b) == "exceed" => {
                    Ok(binary(span, Op::Le, left, self.operand(rhs, span)?))
                }
                ("remains", [a, b, c])
                    if word(a) == "non" && word(b) == "-" && word(c) == "negative" =>
                {
                    let mut new = left.clone();
                    self.project(&mut new)?;
                    let zero = expr(span, Node::Int(0));
                    Ok(binary(
                        span,
                        Op::And,
                        binary(span, Op::Ge, left, zero.clone()),
                        binary(span, Op::Ge, new, zero),
                    ))
                }
                ("remains", [u]) if word(u) == "unchanged" => {
                    let mut new = left.clone();
                    self.project(&mut new)?;
                    Ok(binary(span, Op::Eq, new, left))
                }
                (change @ ("increases" | "decreases"), [by, rhs @ ..]) if word(by) == "by" => {
                    if !matches!(left.node, Node::Name(_) | Node::Field(..)) {
                        return Err(invalid(span, "Expected a single path before a change"));
                    }
                    let mut new = left.clone();
                    self.project(&mut new)?;
                    let op = if change == "increases" {
                        Op::Add
                    } else {
                        Op::Sub
                    };
                    Ok(binary(
                        span,
                        Op::Eq,
                        new,
                        binary(span, op, left, self.operand(rhs, span)?),
                    ))
                }
                _ => Err(invalid(span, format!("Invalid {} clause", t.text))),
            };
        }
        self.operand(line.items, span)
    }
}
