use axiovenc::{Operation, Program, Sources, check};
use std::sync::Arc;

pub fn program(spec: &str, body: &str) -> Arc<Program> {
    let mut sources = Sources::default();
    sources.add("service.spec.axv".into(), spec.into());
    sources.add("service.axv".into(), body.into());
    Arc::new(check(&sources).unwrap())
}

pub fn transfer() -> Operation {
    let mut sources = Sources::default();
    for (name, src) in [
        (
            "accounts.spec.axv",
            include_str!("../../../../examples/rejections/specs/accounts.spec.axv"),
        ),
        (
            "transfer.spec.axv",
            include_str!("../../../../examples/rejections/specs/transfer.spec.axv"),
        ),
        (
            "transfer.axv",
            include_str!("../../../../examples/rejections/src/transfer.axv"),
        ),
    ] {
        sources.add(name.into(), src.into());
    }
    Arc::new(check(&sources).unwrap())
        .operation("Transfer")
        .unwrap()
}
