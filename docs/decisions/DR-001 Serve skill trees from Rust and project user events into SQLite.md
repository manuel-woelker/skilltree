# DR-001 Serve skill trees from Rust and project user events into SQLite

- Status: Proposed
- Date: 2026-12-11

## What is the decision?

Use a Rust HTTP service as the backend for the SolidJS UI. The service reads
skill tree definitions from the filesystem and serves the tree, skills, and
exercises as JSON. It also accepts user actions and serves progress queries as
JSON. Give each store a distinct role.

| Store | Contents and role |
| --- | --- |
| Markdown definitions | The source of truth for tree metadata, skill hierarchy, skill descriptions, and exercises. Keep the existing directory and authoring format. |
| Append-only JSON Lines event files | The source of truth for user activity. Append one JSON object per line for accepted actions such as exercise started and exercise completed. |
| SQLite read model | A rebuildable projection of the event history. Index progress by user, tree, and skill so the UI can query aggregates such as completion count, XP, and level. |

Each event carries a stable event ID, event type and schema version, a
server-assigned UTC timestamp, the user identity, and stable references to the
tree, skill, and exercise. Exercise actions carry an attempt ID so starts and
completions can be associated and separate attempts at the same exercise remain
distinct. Reliable retries of the same action reuse its event ID.

The service validates actions and durably appends accepted events before
acknowledging them. Serialize appends to each log and replay in recorded order.
Timestamps capture when the service accepted an action. The append order
provides a deterministic replay order when timestamps tie.

Apply projection changes and advance the replay position in the same SQLite
transaction. Use event IDs to make replay idempotent. If the service stops after
appending an event but before updating SQLite, resume from the saved position on
startup. A successful write response confirms durable acceptance of the event.
A read may briefly lag while the projection catches up.

## Why was this chosen?

Markdown keeps skill trees editable and reviewable alongside the project.
JSONL retains a timestamped history of repeated practice that can be inspected
and replayed. SQLite gives the UI indexed reads and precomputed aggregates
without scanning the event history for each request. Keeping the projection
rebuildable lets the service recover from SQLite loss and revise how it serves
progress without rewriting the historical event files.

## What is the context?

The SolidJS app currently bundles the Markdown definitions and builds the
tree in the browser. The [Markdown skill tree spec](../specs/markdown-skill-tree.md)
defines the existing authoring format and stable skill IDs. The
[exercise progression spec](../specs/exercise-progression.md) calls for repeated
completions and per-skill progress. Exercise identity across Markdown edits is
still an open question. The backend needs a stable exercise reference before
it can record events against exercises.

## What are the consequences?

- Back up the Markdown definitions and JSONL files. SQLite can be rebuilt from
  retained events and the projection rules. Recovery needs a defined policy for
  detecting and handling an incomplete final JSONL line after an interrupted
  append.
- Preserve identities across content edits. Historical events must remain
  replayable after an exercise is renamed or removed. Progress rules must also
  define how historical XP remains reproducible when award rules change.
- Restrict access to event files and query results because timestamps and
  actions are tied to individual users. The implementation specs need to define
  authentication, authorization, retention, and deletion behavior.
- Before implementation, specify endpoint and event schemas, exercise identity,
  log layout and rotation, and the UI behavior while progress catches up.
  Choose the Rust HTTP framework and SQLite library during implementation design.

## What alternatives were considered?

- **SQLite as the sole store for user activity and progress.** One database would
  simplify transactional writes and queries. The chosen design keeps the event
  history in portable, line-oriented files and allows SQLite to be recreated
  independently.
- **Query JSONL directly.** This avoids a projection and simplifies recovery.
  Aggregating on demand would require reading and processing a growing history
  for UI requests.
- **Import skill definitions into a database as the authoritative copy.** A
  database could support transactional editing from the app. Files preserve
  the established Markdown authoring and review workflow.
