use axioven_app::{Application, Reply};
use axioven_sqlite::{Database, Stored};
use axiovenc::{Data, Operation, Sources, check};
use std::sync::Arc;

pub fn transfer() -> Result<Operation, &'static str> {
    let mut sources = Sources::default();
    for (name, text) in [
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
        sources.add(name.into(), text.into());
    }
    let program = Arc::new(check(&sources).map_err(|_| "Invalid bank project")?);
    program
        .operation("Transfer")
        .map_err(|_| "Invalid contract")
}

pub fn bank(db: Database) -> Result<Application, &'static str> {
    let mut app = Application::default();
    let service = Stored::new(
        transfer()?,
        db,
        &[("sender", "accounts"), ("receiver", "accounts")],
        &[("limit", Data::Text("1000.00".into()))],
    )?;
    app.mount(
        "/transfers",
        service
            .with_replay("ledger-v1", "demo")?
            .publish("bank.transferred", "sender")?,
    )?;
    Ok(app)
}

pub fn seed(db: &Database) -> Reply {
    db.transaction(|records| {
        for (id, balance) in [(1, "100.00"), (2, "10.00")] {
            let account = Data::Record(
                [
                    ("id".into(), Data::Int(id)),
                    ("balance".into(), Data::Text(balance.into())),
                ]
                .into(),
            );
            if let Err(e) = records.insert("accounts", &account) {
                return e;
            }
        }
        Reply::Accepted(Data::Unit)
    })
}
