//! Host calls enter through the same constructors and contract machinery as source calls.
use super::{Decimal, Machine, Program, Span, Ty, Value};
use crate::{Result, error};
use std::{collections::BTreeMap, sync::Arc, thread};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Shape {
    Int,
    Decimal,
    Bool,
    String,
    Unit,
    Record(BTreeMap<String, Shape>),
}

/// Decimal values cross the host boundary as exact text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Data {
    Int(i64),
    Bool(bool),
    Text(String),
    Unit,
    Record(BTreeMap<String, Data>),
}

#[derive(Debug, PartialEq, Eq)]
pub enum InvocationError {
    InvalidInput,
    Rejected(String),
    Fault(&'static str),
}

#[derive(Clone)]
pub struct Operation {
    program: Arc<Program>,
    name: String,
    input: Shape,
    output: Shape,
    reasons: Vec<String>,
}

impl std::fmt::Debug for Operation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Operation")
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

impl Program {
    fn shape(&self, ty: Ty, depth: usize, left: &mut usize) -> Option<Shape> {
        *left = left.checked_sub(1)?;
        if self.0.protected.contains(&ty) {
            return None;
        }
        Some(match self.0.domain.base(ty) {
            Ty::Bool => Shape::Bool,
            Ty::Int => Shape::Int,
            Ty::Decimal => Shape::Decimal,
            Ty::String => Shape::String,
            Ty::Entity(_) if depth < 32 => {
                let (_, f) = self.constructor(ty).ok()?;
                Shape::Record(
                    f.sig
                        .params
                        .iter()
                        .map(|(key, t)| Some((key.clone(), self.shape(*t, depth + 1, left)?)))
                        .collect::<Option<_>>()?,
                )
            }
            _ => return None,
        })
    }

    /// Resolve once, without executing any user code.
    pub fn operation(self: &Arc<Self>, name: &str) -> Result<Operation> {
        let fail = |span| {
            error(
                "E6301",
                "application",
                span,
                "Expected a public pure specification with supported public data",
            )
        };
        let f = self.0.functions.get(name).ok_or_else(|| fail(Span::NONE))?;
        let site = f.spec.unwrap_or(f.sig.span);
        if !self.0.public_specs.contains(name)
            || f.spec.is_none()
            || f.constructor
            || f.sig.console
            || !f.sig.generics.is_empty()
            || name.starts_with('@')
        {
            return Err(fail(site));
        }
        let mut left = 1024;
        let input = Shape::Record(
            f.sig
                .params
                .iter()
                .map(|(key, ty)| Some((key.clone(), self.shape(*ty, 0, &mut left)?)))
                .collect::<Option<_>>()
                .ok_or_else(|| fail(site))?,
        );
        let output = if f.sig.output == Ty::Unit {
            Shape::Unit
        } else {
            self.shape(f.sig.output, 0, &mut left)
                .ok_or_else(|| fail(site))?
        };
        let reasons = f
            .branches
            .rejects
            .iter()
            .map(|(t, _)| format!("{name}Error.{}", t.text))
            .collect();
        Ok(Operation {
            program: self.clone(),
            name: name.into(),
            input,
            output,
            reasons,
        })
    }
}

type Call<T> = std::result::Result<T, InvocationError>;
use InvocationError::{Fault, InvalidInput, Rejected};

fn decimal(text: &str, site: Span) -> Call<Decimal> {
    let n = text.strip_prefix('-').unwrap_or(text);
    let (whole, frac) = n.split_once('.').map_or((n, None), |(a, b)| (a, Some(b)));
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if !digits(whole)
        || (whole.len() > 1 && whole.starts_with('0'))
        || frac.is_some_and(|s| !digits(s) || s.len() > 6)
    {
        return Err(InvalidInput);
    }
    Decimal::parse(text, site).map_err(|_| InvalidInput)
}

impl Machine<'_> {
    fn arguments(&mut self, params: &[(String, Ty)], data: Data, site: Span) -> Call<Vec<Value>> {
        let Data::Record(mut fields) = data else {
            return Err(InvalidInput);
        };
        if fields.len() != params.len() {
            return Err(InvalidInput);
        }
        params
            .iter()
            .map(|(k, ty)| {
                let item = fields.remove(k).ok_or(InvalidInput)?;
                let v = match (self.program.0.domain.base(*ty), item) {
                    (Ty::Int, Data::Int(n)) => Value::Int(n),
                    (Ty::Bool, Data::Bool(b)) => Value::Bool(b),
                    (Ty::String, Data::Text(s)) => Value::Str(s),
                    (Ty::Decimal, Data::Text(s)) => Value::Decimal(decimal(&s, site)?),
                    (Ty::Entity(_), d) => {
                        let (name, f) =
                            self.program.constructor(*ty).map_err(|_| Fault("R4099"))?;
                        let args = self.arguments(&f.sig.params, d, site)?;
                        self.call(name, args, site, 0).map_err(|e| {
                            if e.code == "R4103" && e.related == Some(site) {
                                InvalidInput
                            } else {
                                Fault(e.code)
                            }
                        })?
                    }
                    _ => return Err(InvalidInput),
                };
                self.validate(*ty, v, site).map_err(|e| {
                    if e.code == "R4105" {
                        InvalidInput
                    } else {
                        Fault(e.code)
                    }
                })
            })
            .collect()
    }
}

fn export(v: &Value) -> Call<Data> {
    Ok(match v {
        Value::Unit => Data::Unit,
        Value::Bool(b) => Data::Bool(*b),
        Value::Int(n) => Data::Int(*n),
        Value::Str(s) => Data::Text(s.clone()),
        Value::Decimal(d) => Data::Text(d.to_string()),
        Value::Entity(_, fields) => Data::Record(
            fields
                .iter()
                .map(|(k, v)| Ok((k.clone(), export(v)?)))
                .collect::<Call<_>>()?,
        ),
        Value::Outcome(Ok(v)) => export(v)?,
        Value::Outcome(Err(reason)) => return Err(Rejected(reason.clone())),
        _ => return Err(Fault("R4099")),
    })
}

impl Operation {
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn input(&self) -> &Shape {
        &self.input
    }
    pub fn output(&self) -> &Shape {
        &self.output
    }
    pub fn rejections(&self) -> &[String] {
        &self.reasons
    }

    /// Validate a subset supplied by a trusted adapter without entering the operation.
    pub fn validate_fields(&self, fields: &BTreeMap<String, Data>) -> Call<()> {
        self.with_machine(|vm, sig| {
            let params: Vec<_> = sig
                .params
                .iter()
                .filter(|(k, _)| fields.contains_key(k))
                .cloned()
                .collect();
            vm.arguments(&params, Data::Record(fields.clone()), sig.span)
                .map(|_| ())
        })
    }

    pub fn call(&self, request: Data) -> Call<Data> {
        self.with_machine(move |vm, sig| {
            let site = sig.span;
            let args = vm.arguments(&sig.params, request, site)?;
            let result = vm.call(&self.name, args, site, 0).map_err(|e| {
                if e.code == "R4101" && e.related == Some(site) {
                    InvalidInput
                } else {
                    Fault(e.code)
                }
            })?;
            export(&result)
        })
    }

    fn with_machine<T: Send>(
        &self,
        work: impl FnOnce(&mut Machine<'_>, &crate::ir::Signature) -> Call<T> + Send,
    ) -> Call<T> {
        thread::scope(|scope| {
            let worker = thread::Builder::new()
                .stack_size(16 * 1024 * 1024)
                .spawn_scoped(scope, move || {
                    let mut sink = std::io::sink();
                    let mut vm = Machine {
                        observed: None,
                        program: &self.program,
                        out: &mut sink,
                        debug: None,
                    };
                    work(&mut vm, &self.program.0.functions[&self.name].sig)
                })
                .map_err(|_| Fault("R4004"))?;
            worker.join().map_err(|_| Fault("R4099"))?
        })
    }
}
