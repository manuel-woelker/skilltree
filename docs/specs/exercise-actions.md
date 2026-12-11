# Exercise actions

**Status** Implemented

## What can learners do?

- Each exercise shows a short Markdown-authored instruction and may include a
  reference link or image. Exercises without instructions can still be displayed.
- **Start exercise** records a start and opens an attempt.
- **Complete attempt** records completion of the open attempt.
- **Complete without starting** records a new, standalone completion. It is
  available even when a different attempt is open.
- Learners can repeat an exercise. The UI confirms persisted actions and
  displays a friendly message when an action fails. The page remembers open
  attempts while switching skills.

## How are actions recorded?

The local service records actions for one local user. Append versioned JSONL
events with a server-generated UTC timestamp, the event ID, action type, user
ID, and the tree, skill, exercise, and attempt IDs. Use one event file per [universe](universes.md),
`data/universes/main/events.jsonl` by default. Write one JSON object per line and sync
the appended record before reporting success. The service holds an exclusive
file lock and serializes writes. It rebuilds its retry and attempt indexes
from the log on startup.

Use POST with JSON at these paths:

- `/api/skill-trees/{tree}/skills/{skill}/exercises/{exercise}/start`
- `/api/skill-trees/{tree}/skills/{skill}/exercises/{exercise}/complete`

Both bodies carry a client-generated UUID `eventId`. A start uses its event ID
as the attempt ID. A completion may include that start's `attemptId`. A
completion without an attempt ID uses its own event ID as the attempt ID.
The response contains the persisted event. The first accepted request returns
HTTP 201. Retrying the same event ID with the same action and exercise returns
the original event with HTTP 200. Conflicting reuse of an event ID, an unknown
or mismatched started attempt, and a second completion of the same attempt
return HTTP 409. Unknown definitions return HTTP 404. Errors use the
[error reporting contract](<../decisions/DR-002 Separate friendly Rust errors from diagnostic reports.md>).

If an append or sync fails, the service stops accepting writes until it
reopens the log. It refuses to open malformed or incomplete JSONL so an operator
can inspect a copy and recover the last intact event without silently losing
history.

## What should acceptance checks cover?

- A started exercise and its completion produce two ordered timestamped lines
  with the same attempt ID.
- Completing without starting produces a single completion line.
- Retrying the same action does not append another line, including after
  restarting the service.
- A new standalone completion of the same exercise produces a new event.
- An invalid request does not append an event.
- Instructions, optional media, and action feedback appear in the exercise
  panel.

XP, levels, identity management, and the SQLite projection are covered by
[exercise progression](exercise-progression.md) and the
[backend architecture decision](<../decisions/DR-001 Serve skill trees from Rust and project user events into SQLite.md>).
