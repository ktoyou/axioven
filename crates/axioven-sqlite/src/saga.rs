//! Sequential durable workflows built on the public transaction and event protocol.
use crate::{Database, Event, Records, Storage, events::valid_topic};
use axioven_app::{Reply, decode, encode, trace::Trace};
use axiovenc::Data;
use rusqlite::{OptionalExtension, params};

/// The zero-based step currently awaiting a response, or a terminal outcome.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Running(usize),
    Compensating(usize),
    Blocked(usize),
    Completed,
    Compensated,
}

/// A refusal rolls back this action and sends a negative result. Return Err for a transient failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Succeeded,
    Refused,
}

/// Validated command supplied to a local participant.
pub struct Action<'a> {
    pub instance: &'a str,
    pub step: usize,
    pub compensating: bool,
    pub input: &'a Data,
}

/// An ordered plan shared by the coordinator and its workers.
pub struct Workflow {
    name: String,
    steps: Vec<(String, String)>,
    plan: String,
    results: String,
}
struct Instance {
    input: Data,
    state: State,
    pending: Option<String>,
    parent: String,
}

impl Workflow {
    /// Each pair identifies the forward and compensating topics of one step.
    pub fn new(name: &str, steps: &[(&str, &str)]) -> Storage<Self> {
        let results = format!("{name}.results");
        if !valid_topic(name)
            || !valid_topic(&results)
            || steps.is_empty()
            || steps.len() > 64
            || steps.iter().any(|(a, b)| {
                !valid_topic(a) || !valid_topic(b) || a == &results || b == &results || a == b
            })
        {
            return Err(Reply::InvalidInput);
        }
        let plan = serde_json::to_string(steps).map_err(|_| Reply::InvalidInput)?;
        Ok(Self {
            name: name.into(),
            steps: steps
                .iter()
                .map(|(a, b)| (a.to_string(), b.to_string()))
                .collect(),
            plan,
            results,
        })
    }
    /// The coordinator consumes this topic with a stable group name.
    pub fn results(&self) -> &str {
        &self.results
    }

    fn load(&self, tx: &Records<'_>, id: &str) -> Storage<Option<Instance>> {
        let row =
            tx.0.query_row(
                "SELECT plan,input,mode,step,pending,traceparent FROM axioven_sagas
            WHERE workflow=?1 AND instance=?2",
                params![self.name, id],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        usize::from(r.get::<_, u8>(3)?),
                        r.get::<_, Option<String>>(4)?,
                        r.get::<_, String>(5)?,
                    ))
                },
            )
            .optional()
            .map_err(|_| Reply::Unavailable)?;
        let Some((plan, input, mode, step, pending, parent)) = row else {
            return Ok(None);
        };
        if plan != self.plan {
            return Err(Reply::KeyConflict);
        }
        if step >= self.steps.len() {
            return Err(Reply::Unavailable);
        }
        let state = match mode.as_str() {
            "run" => State::Running(step),
            "undo" => State::Compensating(step),
            "blocked" => State::Blocked(step),
            "completed" => State::Completed,
            "compensated" => State::Compensated,
            _ => return Err(Reply::Unavailable),
        };
        Ok(Some(Instance {
            input: decode(input.as_bytes()).map_err(|_| Reply::Unavailable)?,
            state,
            pending,
            parent,
        }))
    }

    fn save(
        &self,
        tx: &Records<'_>,
        id: &str,
        input: &Data,
        state: State,
        trace: &Trace,
    ) -> Storage<()> {
        let (mode, step) = match state {
            State::Running(n) => ("run", n),
            State::Compensating(n) => ("undo", n),
            State::Blocked(n) => ("blocked", n),
            State::Completed => ("completed", 0),
            State::Compensated => ("compensated", 0),
        };
        let mut pending = None;
        if matches!(state, State::Running(_) | State::Compensating(_)) {
            let undo = mode == "undo";
            let (forward, reverse) = &self.steps[step];
            let topic = if undo { reverse } else { forward };
            let command = Data::Record(
                [
                    ("workflow".into(), Data::Text(self.name.clone())),
                    ("plan".into(), Data::Text(self.plan.clone())),
                    ("step".into(), Data::Int(step as i64)),
                    ("compensating".into(), Data::Bool(undo)),
                    ("input".into(), input.clone()),
                ]
                .into(),
            );
            pending = Some(tx.enqueue(topic, id, &command, trace)?);
        }
        tx.0.execute("INSERT INTO axioven_sagas(workflow,instance,plan,input,mode,step,pending,traceparent)
            VALUES (?1,?2,?3,?4,?5,?6,?7,?8) ON CONFLICT(workflow,instance) DO UPDATE SET
            mode=excluded.mode,step=excluded.step,pending=excluded.pending,traceparent=excluded.traceparent",
            params![self.name,id,self.plan,encode(input).to_string(),mode,step as i64,pending,trace.header()]
        ).map_err(|_|Reply::Unavailable)?;
        Ok(())
    }

    /// Create an instance and its first command atomically, or resume an identical run.
    pub fn start(&self, db: &Database, id: &str, input: &Data) -> Storage<State> {
        if !valid_topic(id) || !matches!(input, Data::Record(_)) {
            return Err(Reply::InvalidInput);
        }
        db.immediate(|tx| {
            if let Some(row) = self.load(tx, id)? {
                return if row.input == *input {
                    Ok(row.state)
                } else {
                    Err(Reply::KeyConflict)
                };
            }
            let trace = Trace::start(None)?;
            self.save(tx, id, input, State::Running(0), &trace)?;
            tx.span(&trace, "workflow.start", "running")?;
            Ok(State::Running(0))
        })
    }

    /// Read the durable state using the same workflow definition.
    pub fn status(&self, db: &Database, id: &str) -> Storage<State> {
        let db = db.0.lock().map_err(|_| Reply::Unavailable)?;
        self.load(&Records(&db), id)?
            .map(|s| s.state)
            .ok_or(Reply::NotFound)
    }

    /// Use inside Database::consume or Broker::receive. Propagate every error.
    pub fn work(
        &self,
        tx: &Records<'_>,
        trace: &Trace,
        event: &Event,
        perform: impl FnOnce(&Records<'_>, Action<'_>) -> Storage<Decision>,
    ) -> Storage<()> {
        let Data::Record(fields) = event.payload() else {
            return Err(Reply::Malformed);
        };
        let (
            Some(Data::Text(name)),
            Some(Data::Text(plan)),
            Some(Data::Int(n)),
            Some(Data::Bool(undo)),
            Some(input @ Data::Record(_)),
        ) = (
            fields.get("workflow"),
            fields.get("plan"),
            fields.get("step"),
            fields.get("compensating"),
            fields.get("input"),
        )
        else {
            return Err(Reply::Malformed);
        };
        let step = usize::try_from(*n).map_err(|_| Reply::Malformed)?;
        let (a, b) = self.steps.get(step).ok_or(Reply::Malformed)?;
        if name != &self.name
            || plan != &self.plan
            || event.topic() != if *undo { b } else { a }
            || !valid_topic(event.partition())
        {
            return Err(Reply::KeyConflict);
        }
        let action = Action {
            instance: event.partition(),
            step,
            compensating: *undo,
            input,
        };
        tx.0.execute_batch("SAVEPOINT participant")
            .map_err(|_| Reply::Unavailable)?;
        let outcome = perform(tx, action)?;
        if outcome == Decision::Refused {
            tx.0.execute_batch("ROLLBACK TO participant")
                .map_err(|_| Reply::Unavailable)?;
        }
        tx.0.execute_batch("RELEASE participant")
            .map_err(|_| Reply::Unavailable)?;
        let result = Data::Record(
            [
                ("commandId".into(), Data::Text(event.id().into())),
                (
                    "succeeded".into(),
                    Data::Bool(outcome == Decision::Succeeded),
                ),
            ]
            .into(),
        );
        tx.enqueue(&self.results, event.partition(), &result, trace)?;
        Ok(())
    }

    /// Persist the next command in the same commit as the result inbox marker.
    pub fn advance(&self, tx: &Records<'_>, trace: &Trace, event: &Event) -> Storage<()> {
        if event.topic() != self.results {
            return Err(Reply::Malformed);
        }
        let Data::Record(fields) = event.payload() else {
            return Err(Reply::Malformed);
        };
        let (Some(Data::Text(command)), Some(Data::Bool(ok))) =
            (fields.get("commandId"), fields.get("succeeded"))
        else {
            return Err(Reply::Malformed);
        };
        let id = event.partition();
        let row = self.load(tx, id)?.ok_or(Reply::NotFound)?;
        if row.pending.as_ref() != Some(command) {
            return Err(Reply::KeyConflict);
        }
        let next = match (row.state, *ok) {
            (State::Running(n), true) if n + 1 == self.steps.len() => State::Completed,
            (State::Running(n), true) => State::Running(n + 1),
            (State::Running(0), false) | (State::Compensating(0), true) => State::Compensated,
            (State::Running(n), false) | (State::Compensating(n), true) => {
                State::Compensating(n - 1)
            }
            (State::Compensating(n), false) => State::Blocked(n),
            _ => return Err(Reply::KeyConflict),
        };
        self.save(tx, id, &row.input, next, trace)
    }

    /// Issue a new command for the blocked step after an operator repairs the cause.
    pub fn retry_compensation(&self, db: &Database, id: &str) -> Storage<()> {
        db.immediate(|tx| {
            let row = self.load(tx, id)?.ok_or(Reply::NotFound)?;
            let State::Blocked(n) = row.state else {
                return Err(Reply::KeyConflict);
            };
            let trace = Trace::start(Some(&row.parent))?;
            self.save(tx, id, &row.input, State::Compensating(n), &trace)?;
            tx.span(&trace, "workflow.retry", "compensating")
        })
    }
}
