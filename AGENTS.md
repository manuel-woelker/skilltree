# Repository guidance

The SolidJS frontend lives in `ui/`, the Rust service in `backend/`, and
Markdown definitions in `skill-trees/`. Keep repository
documentation in English and prefer clear module boundaries as the app grows.

Run repository tasks from the root with `./n` and use `./t pnpm` or `./t cargo` for direct
package commands so changes use the pinned toolchain. Run `./n check` before
handing off a change.

Follow the [spec-driven development workflow](docs/spec-driven-development.md)
for product behavior changes. Read the relevant Markdown spec in
[`docs/specs/`](docs/specs/README.md), update or add it before implementation
when behavior changes, and verify its acceptance scenarios before handoff.

Commit each coherent, verified unit of work using
[Conventional Commits](docs/spec-driven-development.md#how-do-i-commit-a-change).
Include the relevant spec, implementation, and verification changes together
when they form one unit. Keep unrelated changes in separate commits.

Consult [decision records](docs/decisions/README.md) before changing
architecture or repository conventions. Record significant choices alongside
their implementation.
