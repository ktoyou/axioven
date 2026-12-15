use super::{Action, Block, Executable, Site, scalar::*};
use crate::{Result, Span, error};
use std::io::Write;

struct Frame<'a> {
    values: Vec<i64>,
    function: usize,
    caller: Site,
    level: usize,
    module: &'a Executable,
    out: &'a mut dyn Write,
}

impl Executable {
    /// Execute lowered instructions independently of the typed-tree interpreter.
    pub fn run(&self, out: &mut (impl Write + Send)) -> Result<()> {
        std::thread::scope(|scope| {
            let task = std::thread::Builder::new()
                .stack_size(16 * 1024 * 1024)
                .spawn_scoped(scope, move || {
                    let args: &[i64] = if self.writer { &[1] } else { &[] };
                    self.invoke(0, self.functions[0].site, 0, args, out)
                        .map(|_| ())
                })
                .map_err(|e| error("R4004", "runtime", Span::NONE, e.to_string()))?;
            task.join()
                .map_err(|_| error("R4099", "runtime", Span::NONE, "Executable worker failed"))?
                .map_err(|fault| {
                    let mut e = error(fault.code, "runtime", self.sites[fault.site], fault.message);
                    e.symbol = fault.owner.map(|i| self.functions[i].name.clone());
                    e.related = fault.related.map(|i| self.sites[i]);
                    if fault.related.is_some() {
                        e.details = serde_json::json!({"evidence":"Violated"});
                    }
                    e
                })
        })
    }

    fn invoke(
        &self,
        function: usize,
        caller: Site,
        level: usize,
        args: &[i64],
        out: &mut dyn Write,
    ) -> Outcome<i64> {
        let f = &self.functions[function];
        let mut values = frame(f.slots.len(), caller)?;
        values[..args.len()].copy_from_slice(args);
        let mut state = Frame {
            values,
            function,
            caller,
            level,
            module: self,
            out,
        };
        state.block(&f.body)?;
        state.block(&f.exit)?;
        Ok(state.values[f.result])
    }
}
impl Frame<'_> {
    fn block(&mut self, block: &Block) -> Outcome<bool> {
        let f = &self.module.functions[self.function];
        for step in block {
            let at = step.site;
            let values = &mut self.values;
            match &step.action {
                Action::Depth(delta) => depth(self.level + delta, at)?,
                Action::Set(dst, n) => values[*dst] = *n,
                Action::Copy(dst, x) => values[*dst] = values[*x],
                Action::Unary(dst, op, x) => {
                    values[*dst] = unary(*op, values[*x], f.slots[*x], at)?
                }
                Action::Binary(dst, op, a, b) => {
                    values[*dst] = binary(*op, values[*a], values[*b], f.slots[*a], at)?
                }
                Action::Call {
                    dst,
                    target,
                    args,
                    depth: delta,
                } => {
                    let args = args.iter().map(|arg| values[*arg]).collect::<Vec<_>>();
                    values[*dst] =
                        self.module
                            .invoke(*target, at, self.level + delta, &args, self.out)?;
                }
                Action::Print { dst, value, writer } => {
                    print(
                        self.out,
                        writer.map(|s| values[s]),
                        f.slots[*value],
                        values[*value],
                        &self.module.strings,
                        at,
                    )?;
                    values[*dst] = 0;
                }
                Action::Branch(c, yes, no) => {
                    let branch = if values[*c] == 1 { yes } else { no };
                    if self.block(branch)? {
                        return Ok(true);
                    }
                }
                Action::Leave(x) => {
                    values[f.result] = values[*x];
                    return Ok(true);
                }
                Action::Contract { condition, post } => contract(
                    values[*condition],
                    *post,
                    at,
                    if *post { f.site } else { self.caller },
                    self.function,
                )?,
                Action::Validate { value, bound, rule } => {
                    validate(values[*value], *bound, *rule, at, &self.module.strings)?
                }
            }
        }
        Ok(false)
    }
}
