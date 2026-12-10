# Spec-driven development

## How do I work on a change?

1. Find the relevant Markdown spec in [`docs/specs/`](specs/README.md) before
   changing product behavior. For new behavior, add a spec and link it from
   the index.
2. Update the spec first when the intended behavior changes or when an existing
   requirement is missing. Describe what a user can observe and write
   acceptance scenarios that can be checked. Record unresolved product
   questions explicitly and resolve the ones that affect the work before
   implementing them.
3. Implement the behavior described in the spec. For a bug that violates an
   existing spec, use that requirement to guide the fix and regression check.
   Routine refactoring or tooling changes can use the existing specs as
   regression references.
4. Verify the affected acceptance scenarios, preferably with automated tests
   for repeatable behavior, and run `./n check`. Review the spec, code, and
   verification together. Keep the spec up to date if the agreed behavior
   changes during implementation.

## What goes in a spec?

Use one Markdown file per feature with a descriptive filename. Include the
goal, observable requirements, acceptance scenarios, and any open questions.
Link related specs when behavior spans features. Record architectural decisions
and their rationale in [decision records](decisions/README.md).

Use **Planned** for intended behavior awaiting implementation and
**Implemented** when its acceptance scenarios have been verified.

## How do I commit a change?

Commit each coherent, verified unit of work with its related spec,
implementation, and tests when applicable. Split unrelated changes into
separate commits so each can be reviewed and reverted independently.

Use the Conventional Commits format `type(scope): description`. The scope is
optional. Write a short summary in the imperative mood. Examples include
`feat(progression): award XP on exercise completion`,
`fix(progression): count repeated exercise completions`, and
`docs: document the spec workflow`.
