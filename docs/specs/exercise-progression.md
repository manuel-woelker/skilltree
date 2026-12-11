# Exercise completion and skill progression

**Status** Implemented

## What earns XP?

A recorded exercise completion awards 10 XP to its skill, including a
standalone completion. Starting an exercise awards no XP. A repeat completion
earns another 10 XP when it has a new event ID. Retrying an existing event
keeps the original award.

Skills start at level 1 with 0 XP. Every 100 total XP adds one level. For
example, 90 XP is level 1, 100 XP is level 2, and 110 XP is 90 XP away from
level 3. Parent, child, and sibling skills progress independently.

## How is progress read?

The Rust service projects recorded JSONL events into a rebuildable SQLite
database beside the log, named `<event-log>.progress.sqlite3`. It aggregates
completion counts by user, tree, skill, and exercise. It also keeps the
timestamp of the last recorded completion for each exercise.
The checkpoint and aggregates
advance in the same SQLite transaction. Startup and progress reads apply any
unprojected events in append order. The SQLite database can be deleted while
the server is stopped and will be rebuilt on startup from the JSONL log.

`GET /api/skill-trees/{id}/progress` returns the local user's progress as
`{ xpPerLevel, skills, exercises }`. Each skill in the tree has an entry with
`skillId`, `xp`, `level`, `completions`, and `xpToNextLevel`. Each exercise
has an entry with `skillId`, `exerciseId`, `completions`, and
`lastCompletedAt`. An exercise without completions has a zero count and a
null timestamp. An unknown tree
returns HTTP 404. If projection fails, the endpoint returns the regular JSON
error and request ID so the UI can report the failure and allow a retry.
Exercise action responses confirm persistence in JSONL independently of
whether the read model has caught up.

## What does the UI show?

- The circle on each skill node shows its current level.
- The selected skill's details show its level, total XP, and XP remaining until
  the next level. Exercise controls and instructions remain available.
- Each exercise shows its total completions and its last completion as a
  relative date. Hovering over the relative date shows the exact local date
  and time. Exercises without history show zero completions and “Never completed.”
- After either kind of completion, the UI refreshes progress without clearing
  the current skill selection. If refreshing fails, it reports the error and
  offers a retry without resubmitting the exercise action.

## Acceptance scenarios

- Starting an exercise leaves XP and completions unchanged. Completing it
  increases only that skill's XP. Completing without starting has the same
  effect.
- Repeating a completion with a different event ID earns XP again. Retrying the
  same event ID leaves XP and completions unchanged.
- Completing one exercise updates its count and last completion date. A start
  or retry leaves those values unchanged, and other exercise cards keep their
  own values.
- The tenth completion takes a skill from level 1 at 90 XP to level 2 at
  100 XP, and the details show 100 XP remaining until level 3.
- Events recorded while the read model is behind are applied after restart or
  on the next progress read. Reopening or rebuilding the database gives the
  same totals for the same JSONL history.

The [exercise actions spec](exercise-actions.md) defines event recording.
The [backend architecture decision](<../decisions/DR-001 Serve skill trees from Rust and project user events into SQLite.md>)
defines the role of the log and read model.
