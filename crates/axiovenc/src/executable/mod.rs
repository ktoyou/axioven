//! Executable IR v1. Only a checked Program can produce these instructions.
mod emit;
mod foreign;
pub use foreign::CExport;
mod lower;
mod run;
mod scalar;

use crate::{Span, tree::Op};
use scalar::{Bound, Kind};

type Slot = usize;
type Site = usize;
type Block = Vec<Step>;

/// A closed, checked call graph. Function zero is the selected entry point.
#[derive(Debug)]
pub struct Executable {
    functions: Vec<Routine>,
    strings: Vec<String>,
    sites: Vec<Span>,
    writer: bool,
}

#[derive(Debug)]
struct Routine {
    name: String,
    site: Site,
    slots: Vec<Kind>,
    // Parameters start at zero. The result occupies the next slot.
    result: Slot,
    body: Block,
    exit: Block,
}

#[derive(Debug)]
struct Step {
    site: Site,
    action: Action,
}

#[derive(Debug)]
enum Action {
    Depth(usize),
    Set(Slot, i64),
    Copy(Slot, Slot),
    Unary(Slot, Op, Slot),
    Binary(Slot, Op, Slot, Slot),
    Call {
        dst: Slot,
        target: usize,
        args: Vec<Slot>,
        depth: usize,
    },
    Print {
        dst: Slot,
        value: Slot,
        writer: Option<Slot>,
    },
    Branch(Slot, Block, Block),
    Leave(Slot),
    Contract {
        condition: Slot,
        post: bool,
    },
    Validate {
        value: Slot,
        bound: Bound,
        rule: Site,
    },
}
