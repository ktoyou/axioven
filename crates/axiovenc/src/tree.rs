use crate::{Span, lexer::Token};
#[derive(Debug, PartialEq, Eq)]
pub enum Role {
    Spec,
    Entity,
    Concept,
    Impl,
    Function,
}
#[derive(Debug)]
pub struct Decl {
    pub role: Role,
    pub name: Token,
    pub args: Vec<(Token, Token)>,
    pub output: Token,
    pub effects: Vec<Token>,
    pub contracts: Vec<(bool, Expr)>,
    pub body: Vec<Stmt>,
}
#[derive(Debug)]
pub enum Stmt<T = ()> {
    Let(Token, Expr<T>),
    Return(Span, Option<Expr<T>>),
    Eval(Expr<T>),
    If(Expr<T>, Vec<Stmt<T>>, Vec<Stmt<T>>),
}
#[derive(Debug, Clone)]
pub struct Expr<T = ()> {
    pub span: Span,
    pub ty: T,
    pub node: Node<T>,
}
#[derive(Debug, Clone)]
pub enum Node<T> {
    Int(i64),
    Decimal(crate::decimal::Decimal),
    Variant(String),
    Wrap(Box<Expr<T>>),
    Bool(bool),
    Str(String),
    Name(String),
    Field(Box<Expr<T>>, String),
    Call(String, Vec<Expr<T>>),
    Unary(Op, Box<Expr<T>>),
    Binary(Op, Box<Expr<T>>, Box<Expr<T>>),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
    Not,
}
