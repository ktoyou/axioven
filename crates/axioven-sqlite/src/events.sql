CREATE TABLE IF NOT EXISTS axioven_outbox (
    seq INTEGER PRIMARY KEY,
    event_id TEXT NOT NULL UNIQUE,
    topic TEXT NOT NULL,
    partition_key TEXT NOT NULL,
    envelope TEXT NOT NULL,
    state TEXT NOT NULL DEFAULT 'pending' CHECK (state IN ('pending','leased','sent','parked')),
    attempt INTEGER NOT NULL DEFAULT 0,
    due INTEGER NOT NULL DEFAULT 0,
    lease TEXT
) STRICT;
CREATE INDEX IF NOT EXISTS axioven_pending ON axioven_outbox(topic, partition_key, seq) WHERE state <> 'sent';
CREATE TABLE IF NOT EXISTS axioven_inbox (
    consumer TEXT NOT NULL, event_id TEXT NOT NULL, envelope TEXT NOT NULL,
    PRIMARY KEY (consumer,event_id)
) STRICT;
CREATE TABLE IF NOT EXISTS axioven_spans (
    trace_id TEXT NOT NULL, span_id TEXT NOT NULL, parent_id TEXT,
    name TEXT NOT NULL, outcome TEXT NOT NULL, start_us INTEGER NOT NULL, elapsed_us INTEGER NOT NULL,
    PRIMARY KEY (trace_id,span_id)
) STRICT;

CREATE TABLE IF NOT EXISTS axioven_sagas (
    workflow TEXT NOT NULL, instance TEXT NOT NULL, plan TEXT NOT NULL, input TEXT NOT NULL,
    mode TEXT NOT NULL CHECK (mode IN ('run','undo','completed','compensated','blocked')),
    step INTEGER NOT NULL, pending TEXT, traceparent TEXT NOT NULL,
    PRIMARY KEY (workflow,instance)
) STRICT;
