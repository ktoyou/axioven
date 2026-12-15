use crate::{
    Result, error,
    lexer::{Token, TokenKind as K},
    tree::*,
};
use std::collections::VecDeque;
struct Parser {
    tokens: VecDeque<Token>,
    eof: Token,
    budget: usize,
    last_end: usize,
}
pub fn parse(mut tokens: Vec<Token>) -> Result<Vec<Decl>> {
    let Some(eof) = tokens.pop() else {
        return Ok(vec![]);
    };
    let mut p = Parser {
        tokens: tokens.into(),
        eof,
        budget: 0,
        last_end: 0,
    };
    let mut out = vec![];
    while !p.tokens.is_empty() {
        out.push(p.decl()?)
    }
    Ok(out)
}
impl Parser {
    fn peek(&self) -> &Token {
        self.tokens.front().unwrap_or(&self.eof)
    }
    fn pop(&mut self) -> Token {
        let t = self.tokens.pop_front().unwrap_or_else(|| self.eof.clone());
        self.last_end = t.span.end;
        t
    }
    fn word(&self) -> &str {
        match self.peek().kind {
            K::Keyword | K::Symbol => &self.peek().text,
            _ => "",
        }
    }
    fn eat(&mut self, w: &str) -> bool {
        // In a type annotation the final angle bracket can touch the assignment.
        if w == ">"
            && self.word() == ">="
            && let Some(t) = self.tokens.front_mut()
        {
            t.text = "=".into();
            t.span.start += 1;
            self.last_end = t.span.start;
            return true;
        }
        if self.word() == w {
            self.pop();
            true
        } else {
            false
        }
    }
    fn expected<T>(&self, w: &str) -> Result<T> {
        let mut e = error(
            "E1101",
            "parser",
            self.peek().span,
            format!("Expected {w}, found {:?}", self.peek().text),
        );
        if w == ";" {
            e.help = Some("Terminate the preceding statement with ';'".into())
        }
        Err(e)
    }
    fn need(&mut self, w: &str) -> Result<()> {
        if self.eat(w) {
            Ok(())
        } else {
            self.expected(w)
        }
    }
    fn id(&mut self) -> Result<Token> {
        if self.peek().kind == K::Id {
            Ok(self.pop())
        } else {
            self.expected("identifier")
        }
    }
    fn list<T>(
        &mut self,
        end: &str,
        mut item: impl FnMut(&mut Self) -> Result<T>,
    ) -> Result<Vec<T>> {
        let mut v = vec![];
        if !self.eat(end) {
            loop {
                v.push(item(self)?);
                if self.eat(end) {
                    break;
                }
                self.need(",")?
            }
        }
        Ok(v)
    }
    fn type_name(&mut self, depth: usize) -> Result<Token> {
        if depth >= 24 {
            return self.expected("a type nested less than 24 levels");
        }
        let mut name = self.id()?;
        if self.eat("<") {
            let args = self.list(">", |p| p.type_name(depth + 1))?;
            if args.is_empty() {
                return self.expected("type arguments");
            }
            name.text = format!(
                "{}<{}>",
                name.text,
                args.into_iter()
                    .map(|t| t.text)
                    .collect::<Vec<_>>()
                    .join(",")
            );
            name.span.end = self.last_end;
        }
        Ok(name)
    }
    fn type_params(&mut self) -> Result<Vec<Token>> {
        if !self.eat("<") {
            return Ok(vec![]);
        }
        let params = self.list(">", Self::id)?;
        if params.is_empty() {
            return self.expected("type parameters");
        }
        Ok(params)
    }
    fn data(&mut self, role: Role) -> Result<Decl> {
        let name = self.id()?;
        let params = self.type_params()?;
        self.need("{")?;
        let args = self.list("}", |p| {
            let field = p.id()?;
            let ty = if role == Role::Struct {
                p.need(":")?;
                p.type_name(0)?
            } else if p.eat("(") {
                let t = p.type_name(0)?;
                p.need(")")?;
                t
            } else {
                Token {
                    kind: K::Id,
                    text: String::new(),
                    span: field.span,
                }
            };
            Ok((field, ty))
        })?;
        if args.is_empty() {
            return self.expected("at least one field or variant");
        }
        Ok(Decl {
            role,
            output: name.clone(),
            name,
            params,
            args,
            body: vec![],
            contracts: vec![],
            effects: vec![],
        })
    }
    fn decl(&mut self) -> Result<Decl> {
        if self.eat("struct") {
            return self.data(Role::Struct);
        }
        if self.peek().kind == K::Id && self.peek().text == "enum" {
            self.pop();
            return self.data(Role::Sum);
        }
        let role = if self.eat("spec") {
            self.need("fn")?;
            Role::Spec
        } else if self.eat("implement") {
            Role::Impl
        } else {
            self.need("fn")?;
            Role::Function
        };
        let name = self.id()?;
        let params = self.type_params()?;
        self.need("(")?;
        let args = self.list(")", |p| {
            let n = p.id()?;
            p.need(":")?;
            Ok((n, p.type_name(0)?))
        })?;
        self.need("->")?;
        let output = self.type_name(0)?;
        let mut contracts = vec![];
        if role == Role::Spec {
            self.need("{")?;
            while matches!(self.word(), "requires" | "ensures") {
                let post = self.pop().text == "ensures";
                contracts.push((post, self.expr()?));
                self.need(";")?
            }
        }
        let mut effects = vec![];
        if role != Role::Impl && self.eat("effects") {
            self.need("[")?;
            effects = self.list("]", |p| {
                let mut n = p.id()?;
                p.need(".")?;
                let b = p.id()?;
                n.text.push('.');
                n.text.push_str(&b.text);
                n.span.end = b.span.end;
                Ok(n)
            })?;
            if role == Role::Spec {
                self.need(";")?
            }
        }
        let body = if role == Role::Spec {
            self.need("}")?;
            vec![]
        } else {
            self.block(0)?
        };
        Ok(Decl {
            role,
            params,
            name,
            args,
            output,
            effects,
            contracts,
            body,
        })
    }
    fn block(&mut self, depth: usize) -> Result<Vec<Stmt>> {
        if depth >= 32 {
            return self.expected("block nesting below 32");
        }
        self.need("{")?;
        let mut out = vec![];
        while !self.eat("}") {
            let span = self.peek().span;
            if self.eat("for") {
                let item = self.id()?;
                let cursor = if self.peek().kind == K::Id && self.peek().text == "at" {
                    self.pop();
                    Some(self.id()?)
                } else {
                    None
                };
                self.need("in")?;
                let list = self.expr()?;
                let span = crate::Span {
                    end: list.span.end,
                    ..span
                };
                let mut invariants = vec![];
                while self.peek().kind == K::Id && self.peek().text == "invariant" {
                    self.pop();
                    invariants.push(self.expr()?);
                }
                let body = self.block(depth + 1)?;
                out.push(Stmt::For(Box::new(Iteration {
                    item,
                    cursor,
                    list,
                    invariants,
                    body,
                    span,
                })));
                continue;
            }
            if self.eat("if") {
                let c = self.expr()?;
                let a = self.block(depth + 1)?;
                let b = if self.eat("else") {
                    self.block(depth + 1)?
                } else {
                    vec![]
                };
                out.push(Stmt::If(c, a, b));
                continue;
            }
            out.push(if self.eat("let") {
                let id = self.id()?;
                let ty = if self.eat(":") {
                    Some(self.type_name(0)?)
                } else {
                    None
                };
                self.need("=")?;
                let mut value = self.expr()?;
                if let Some(t) = ty {
                    value = Expr {
                        span: value.span,
                        ty: (),
                        node: Node::Ascribe(t, Box::new(value)),
                    }
                }
                Stmt::Let(id, value)
            } else if self.eat("return") {
                Stmt::Return(
                    span,
                    if self.word() == ";" {
                        None
                    } else {
                        Some(self.expr()?)
                    },
                )
            } else {
                Stmt::Eval(self.expr()?)
            });
            self.need(";")?
        }
        Ok(out)
    }
    fn expr(&mut self) -> Result<Expr> {
        self.budget = 96;
        self.binary(1)
    }
    fn binary(&mut self, min: u8) -> Result<Expr> {
        if self.budget == 0 {
            return self.expected("shorter expression");
        }
        self.budget -= 1;
        let mut left = self.primary()?;
        while self.eat(".") {
            if self.budget == 0 {
                return self.expected("shorter field path");
            }
            self.budget -= 1;
            let field = self.id()?;
            let mut span = left.span;
            span.end = field.span.end;
            let node = if self.eat("(") {
                let Node::Name(base) = left.node else {
                    return self.expected("a variant constructor");
                };
                let args = self.list(")", |p| p.binary(1))?;
                span.end = self.last_end;
                Node::Call(format!("{base}::{}", field.text), args)
            } else {
                Node::Field(Box::new(left), field.text)
            };
            left = Expr { span, ty: (), node };
        }
        while let Some((prec, op)) = operator(self.word()) {
            if prec < min {
                break;
            }
            self.pop();
            let right = self.binary(prec + 1)?;
            let mut span = left.span;
            span.end = right.span.end;
            left = Expr {
                span,
                ty: (),
                node: Node::Binary(op, Box::new(left), Box::new(right)),
            }
        }
        Ok(left)
    }
    fn primary(&mut self) -> Result<Expr> {
        let mut span = self.peek().span;
        let node =
            match self.word() {
                "(" => {
                    self.pop();
                    let mut e = self.binary(1)?;
                    span.end = self.peek().span.end;
                    self.need(")")?;
                    e.span = span;
                    return Ok(e);
                }
                "-" | "!" => {
                    let op = if self.pop().text == "-" {
                        Op::Sub
                    } else {
                        Op::Not
                    };
                    if op == Op::Sub && self.peek().kind == K::Decimal {
                        let literal = self.pop();
                        span.end = literal.span.end;
                        Node::Decimal(crate::decimal::Decimal::parse(
                            &format!("-{}", literal.text),
                            span,
                        )?)
                    } else if op == Op::Sub
                        && self.peek().kind == K::Int
                        && self.peek().text.trim_start_matches('0') == "9223372036854775808"
                    {
                        span.end = self.pop().span.end;
                        Node::Int(i64::MIN)
                    } else {
                        let e = self.binary(7)?;
                        span.end = e.span.end;
                        Node::Unary(op, Box::new(e))
                    }
                }
                "[" => {
                    self.pop();
                    let items = self.list("]", |p| p.binary(1))?;
                    span.end = self.last_end;
                    Node::List(items)
                }
                "match" => {
                    self.pop();
                    let subject = self.binary(1)?;
                    self.need("{")?;
                    let arms = self.list("}", |p| {
                        let label = if p.peek().kind == K::Bool {
                            p.pop()
                        } else {
                            p.id()?
                        };
                        let binding = if p.eat("(") {
                            let n = p.id()?;
                            p.need(")")?;
                            Some(n)
                        } else {
                            None
                        };
                        p.need("=>")?;
                        let value = p.binary(1)?;
                        Ok(Arm {
                            label,
                            binding,
                            value,
                        })
                    })?;
                    span.end = self.last_end;
                    Node::Match(Box::new(subject), arms)
                }
                "result" => Node::Name(self.pop().text),
                _ => match self.peek().kind {
                    K::Decimal => {
                        Node::Decimal(crate::decimal::Decimal::parse(&self.pop().text, span)?)
                    }
                    K::Int => Node::Int(self.pop().text.parse().map_err(|_| {
                        error("E1102", "parser", span, "Integer outside Int range")
                    })?),
                    K::Bool => Node::Bool(self.pop().text == "true"),
                    K::Str => Node::Str(self.pop().text),
                    K::Id => {
                        let name = self.pop().text;
                        if self.eat("(") {
                            let args = self.list(")", |p| p.binary(1))?;
                            span.end = self.last_end;
                            Node::Call(name, args)
                        } else {
                            Node::Name(name)
                        }
                    }
                    _ => return self.expected("expression"),
                },
            };
        Ok(Expr { span, node, ty: () })
    }
}
fn operator(s: &str) -> Option<(u8, Op)> {
    use Op::*;
    Some(match s {
        "||" => (1, Or),
        "&&" => (2, And),
        "==" => (3, Eq),
        "!=" => (3, Ne),
        "<" => (4, Lt),
        "<=" => (4, Le),
        ">" => (4, Gt),
        ">=" => (4, Ge),
        "+" => (5, Add),
        "-" => (5, Sub),
        "*" => (6, Mul),
        "/" => (6, Div),
        "%" => (6, Rem),
        _ => return None,
    })
}
#[test]
fn parser() {
    let read = |s: &str| {
        let mut files = crate::Sources::default();
        files.add("x".into(), s.into());
        let id = files.files().next().unwrap().0;
        parse(crate::lexer::lex(id, s).unwrap())
    };
    let d = read("fn f()->Int{return 1+2*3;}").unwrap().pop().unwrap();
    assert!(
        matches!(d.body.first(),Some(Stmt::Return(_,Some(Expr{node:Node::Binary(Op::Add,_,r),..}))) if matches!(r.node,Node::Binary(Op::Mul,_,_)))
    );
    assert!(read("fn f()->Int{return 1 }").is_err());
    assert!(read(&format!("fn f()->Int{{return {}1;}}", "(".repeat(5000))).is_err());
}

/// Parse a single located clause operand. Never accept a trailing fragment.
pub(super) fn operand(tokens: &[Token], span: crate::Span) -> Result<Expr> {
    let mut p = Parser {
        tokens: tokens.to_vec().into(),
        eof: Token {
            kind: K::Eof,
            text: String::new(),
            span,
        },
        budget: 0,
        last_end: 0,
    };
    let expr = p.expr()?;
    if !p.tokens.is_empty() {
        return p.expected("end of expression");
    }
    Ok(expr)
}

pub(super) fn type_operand(tokens: &[Token], span: crate::Span) -> Result<Token> {
    let mut p = Parser {
        tokens: tokens.to_vec().into(),
        eof: Token {
            kind: K::Eof,
            text: String::new(),
            span,
        },
        budget: 0,
        last_end: 0,
    };
    let t = p.type_name(0)?;
    if !p.tokens.is_empty() {
        return p.expected("end of type");
    }
    Ok(t)
}
