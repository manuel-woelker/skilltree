# DR-003 Isolate activity in named universes

- Status: Accepted
- Date: 2026-12-11

## What is the decision?

Run multiple named universes in one Skilltree process. Markdown definitions are
shared. Each universe owns its own JSONL event log and SQLite projection in a
directory under the configured data root. A missing selector uses durable
`main`. Durable ad hoc universes start empty. Built-in `demo` starts with
sample Drawing activity in a fresh session directory on every service start.

Keep selection in the page URL and send it with every universe-scoped request.
Resolve and validate the universe before reading progress or recording an
action. IDs beginning with `_` are reserved for test provisioning and are
omitted from the public dropdown. This convention is for discoverability.
Isolation here applies to data, and access control remains a separate concern.

## Why was this chosen?

Separate files let tests and demonstrations use the same definitions as normal
practice while keeping completion history, event IDs, and progress independent.
URL selection makes the active universe explicit and keeps tabs independent.

## What is the context?

This adapts Joi's DR-003 to Skilltree's
[JSONL and SQLite architecture](<DR-001 Serve skill trees from Rust and project user events into SQLite.md>).
The first startup imports an existing legacy JSONL log into `main` when needed.
The service rebuilds SQLite from that history.

## What are the consequences?

Each durable universe needs its own backup and storage. Switching pages
discards view-local attempt controls and never rewrites another universe's
events. Demo sessions are disposable. See the [universe spec](../specs/universes.md)
for naming, routing, and storage.

## What alternatives were considered?

- Separate processes would isolate execution too, with extra routing and
  lifecycle management for each test.
- A shared log with a universe field would require every read, replay, and write
  to enforce filtering.
- Browser-wide selection would couple tabs and make demo links depend on local state.
