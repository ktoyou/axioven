use crate::{Span, lexer::Token};
#[derive(Debug, PartialEq, Eq)]
pub enum Role {
    Spec,
    Struct,
    Sum,
    Entity,
    Concept,
    Impl,
    Function,
}
#[derive(Debug)]
pub struct Decl {
    pub role: Role,
    pub params: Vec<Token>,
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
    For(Box<Iteration<T>>),
    If(Expr<T>, Vec<Stmt<T>>, Vec<Stmt<T>>),
}
#[derive(Debug)]
pub struct Iteration<T> {
    pub item: Token,
    pub cursor: Option<Token>,
    pub list: Expr<T>,
    pub invariants: Vec<Expr<T>>,
    pub body: Vec<Stmt<T>>,
    pub span: Span,
}
#[derive(Debug, Clone)]
pub struct Expr<T = ()> {
    pub span: Span,
    pub ty: T,
    pub node: Node<T>,
}
#[derive(Debug, Clone)]
pub struct Arm<T = ()> {
    pub label: Token,
    pub binding: Option<Token>,
    pub value: Expr<T>,
}
#[derive(Debug, Clone)]
pub enum Node<T> {
    PrefixCount(Box<Expr<T>>, Box<Expr<T>>),
    InState(Box<Expr<T>>, Token),
    Transition(Box<Expr<T>>, String),
    Ascribe(Token, Box<Expr<T>>),
    List(Vec<Expr<T>>),
    Tag(String, Option<Box<Expr<T>>>),
    Match(Box<Expr<T>>, Vec<Arm<T>>),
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
