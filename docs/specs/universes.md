# Named universes

**Status** Implemented

- With no selector, the UI and API use `main`. The dropdown switches between
  visible universes and creates empty ad hoc universes. Selection appears as
  `?universe=<id>` on the page and applies independently in each tab.
- Names are trimmed and normalized to lowercase ASCII letters and digits, with
  runs of separators replaced by a single hyphen. A leading underscore is
  retained for automatic tests. Empty IDs and IDs longer than 64 characters
  are rejected. The normalized ID is displayed and used as a path component.
  A collision returns HTTP 409.
- `GET /api/universes` lists visible IDs. `POST /api/universes` takes
  `{"name":"Sketch practice"}` and returns `{"id":"sketch-practice"}`. Direct
  API clients can create and select underscore-prefixed IDs. The UI creation
  form reserves those names and the listing excludes them.
- Tree, progress, and action requests accept `?universe=<id>`. Invalid IDs
  return HTTP 400 and unknown IDs return HTTP 404. The service never falls back
  to another universe for an explicit selector.
- Durable files are under `data/universes/<id>/`. Existing
  `data/events.jsonl` is copied into `main` once if the destination log is
  missing. Its SQLite projection is rebuilt. The old file remains as a backup.
  When the backend receives a legacy event-file argument, it imports from
  that file and uses a sibling data root with `.data` appended to its name.
  Demo uses a new private session folder under `data/universes/demo/` at each
  startup and seeds sample activity when Drawing definitions are available.
  Earlier demo session folders are ignored.

## What should acceptance checks cover?

- A completion in one universe appears there and leaves all others unchanged.
- Ad hoc progress survives restart, while demo changes disappear on restart.
- Hidden test universes can be provisioned and queried by ID and are absent
  from the dropdown list.
- Invalid paths and colliding normalized names cannot create a second universe.
