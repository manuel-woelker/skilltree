# Skilltree

## What is Skilltree for?

Skilltree aims to make progress through repeated practice visible. You define
the skill tree and its exercises in Markdown.

The Rust service reads the [Drawing tree](skill-trees/drawing/drawing.skill-tree.md)
and serves it to the frontend as JSON. Edit the overview and skill files in
`skill-trees/drawing/`, then reload the app to see the changes.
See the [Markdown format](docs/specs/markdown-skill-tree.md) for the YAML hierarchy.

## How do I record exercise practice?

Select a skill to see exercise instructions. Use **Start exercise**, then
**Complete attempt**, or use **Complete without starting** to record a
standalone completion. The local service appends timestamped events to
`data/universes/main/events.jsonl` by default. See [exercise actions](docs/specs/exercise-actions.md) for
the API and log format.

## How does progression work?

Each completion earns 10 XP for its skill. Skills start at level 1 and gain a
level every 100 XP. The tree shows each skill's level, and the details show its
total XP and how much it needs to reach the next level.

The service builds the SQLite read model at
`data/universes/main/events.jsonl.progress.sqlite3`.
To rebuild it, stop the backend, remove that SQLite file, and restart with the
JSONL log in place. See [exercise progression](docs/specs/exercise-progression.md)
for the rules and API.

## How do I run it?

The starter frontend uses TypeScript, SolidJS, and Vite. It lives in
`ui/`, with its entry point at `ui/src/main.tsx`.

From the repository root on x86-64 Linux with a C compiler and linker installed, run:

```sh
./n dev
```

Open [localhost:5173](http://localhost:5173). Nao starts Vite and the Rust API
together. Vite proxies `/api` to the service on `127.0.0.1:3000`. Run
`./n backend` to start the API alone and request
`GET /api/skill-trees/drawing`. The first run needs network access
and uses Bash, curl, and sha256sum to bootstrap the pinned tool-tool binary.
Tool-tool provisions Rust, Node, pnpm, and Nao using the versions and checksums in
`.tool-tool/`.

Use the **Universe** dropdown to switch between isolated practice histories and
**New universe** to create an empty one. The demo is reseeded at service
startup. The selected universe is part of the page URL. See
[named universes](docs/specs/universes.md) for storage and the test API.

To use a different data root with a standalone backend:

```sh
./t cargo run --locked --manifest-path backend/Cargo.toml -- skill-trees 127.0.0.1:3000 data
```

## How do I check or build a change?

```sh
./n --list
./n check
```

`check` installs frontend dependencies from the lockfile, type-checks and
builds the UI into `ui/dist/`, and runs backend tests. It checks frontend
lint and formatting as well as Rust formatting. GitHub Actions runs the
same task.

Use `./t pnpm --dir ui run format` to apply frontend formatting. With the
backend running, use `./t pnpm --dir ui run preview` to preview a finished build.
When deploying the built frontend, route same-origin `/api/*` requests to the
Rust service.

Use `./t pnpm --dir ui add <package>` to add a dependency and commit the updated lockfile.

## How do I contribute a behavior change?

Follow the [spec-driven development guide](docs/spec-driven-development.md).
Add or update the relevant [Markdown spec](docs/specs/README.md) before
implementing a behavior change, then verify its acceptance scenarios.

## Where is project documentation?

See the [documentation index](docs/README.md) and
[architecture decision records](docs/decisions/README.md).
