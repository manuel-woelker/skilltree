# Markdown skill tree

**Status** Implemented

## Goal

Let authors define a skill tree and its practice exercises in Markdown so
learners can see the skills they can develop and the exercises for each skill.

## What is the file layout?

Each tree has a folder under `skill-trees/`. The folder holds one
`<tree-name>.skill-tree.md` overview and one `*.skill.md` file per skill.
The backend reads the [Drawing tree](../../skill-trees/drawing/drawing.skill-tree.md)
from the filesystem. Edit its files and reload the app to see changes.

## How do I write the overview?

Use optional YAML front matter to define the hierarchy. Follow it with a
single `#` title and a plain-text description. The app uses the title in the
top header and the description in the initial details pane.

```markdown
---
skills:
  fundamentals:
    perspective:
    shading:
---

# Drawing

Build drawing skills through short, repeatable exercises.
```

Under `skills:`, write each skill ID as a mapping key followed by a colon.
Indent two spaces per level. Children are nested under their parent's ID.
Each ID can appear once and must match a skill file in the same folder.
Explicit entries display in their written order. Skills omitted from the
hierarchy appear after the explicit roots in filename order. With no front
matter, every skill is a top-level skill.

## How do I write a skill?

Start with YAML front matter between `---` lines and give the skill a unique
`id`. Set its position in the overview file.

```markdown
---
id: perspective
---

# Perspective

Learn to show depth using a horizon line and a vanishing point.

## Sketch a room in one-point perspective {#sketch-room}

Place a vanishing point on the horizon, then draw the room edges toward it.

[Reference](https://example.com/perspective)
```

- Skill front matter supports an `id` as an unquoted lowercase slug, such as
  `one-point-perspective`. Use lowercase letters, digits, and single hyphens
  between segments.
- Keep an ID stable when renaming a skill file or changing its title.
- After the front matter, add a single `#` skill title, a plain-text
  description, and zero or more exercise headings in the form
  `## Exercise title {#stable-id}`. Keep exercise IDs unique within a skill
  and retain them when changing titles. Add plain-text instructions beneath
  the heading. An optional standalone Markdown link or image with an HTTPS
  URL can follow the instructions. Use at most one of each.
- Existing single-line `- ` exercise bullets still load with no instructions.
  Their IDs derive from the label. For stable identity across renames, convert
  them to headings and copy their existing IDs before changing the titles.
  Use either exercise headings or bullets within a skill.
- The tree must contain at least one skill. Exercises display in the order
  written in their skill file.

## Acceptance scenarios

- The tree is in the left pane and skill details are in the right pane. On
  narrow screens, the panes stack with the tree first. Both panes scroll
  independently beneath the shared header.
- The full-width header shows the tree title before and after skill selection.
  The details pane shows the tree description before selection.
- Each skill appears as a directory-style row with its name and a circular
  level indicator. Child rows are indented. All branches start expanded.
  Expand all and Collapse all stay at the top of the tree pane while it
  scrolls. They apply to every branch and preserve the selected skill.
  The disclosure button expands or collapses children independently of
  selecting the skill. Nesting in the overview
  determines parent links. Omitted skills appear at the top level.
- Clicking a skill or activating it with the keyboard shows its name,
  description, and exercises at the top of the details pane. Selecting another
  skill preserves the tree's scroll position.
- Selecting a skill with no exercises shows an empty state in the panel.
- The tree toolbar can pick a random exercise from the entire tree. The
  details pane can pick from the selected skill alone or include all its
  descendants. A pick selects the owning skill, opens its ancestor branches,
  and highlights and reveals the exercise card in the details pane. A scope
  with no exercises disables its control.
- Unknown or repeated hierarchy entries, duplicate skill IDs, and malformed
  indentation produce a diagnostic in place of the tree. Errors tied to a
  source line include the filename and line number.

## How is the tree served?

The Rust service handles `GET /api/skill-trees/{id}`, using the tree folder
slug as the ID. It serves a JSON object with `title`, `description`, and
`skills`. Each skill has `id`, `name`, `description`, `exercises` as an array
of objects with `id`, `name`, `description`, and optional `link` and `image`
objects (`label` and `url`), and `children` as an array of skills. The service reads and
validates the files per request.

An unknown tree returns HTTP 404. A malformed definition returns HTTP 500
with a readable JSON `error` message and a safe filename and line number
where available. Unexpected failures return a generic message, and each
error response includes a `requestId` for matching server diagnostics.
The UI requests
`/api/skill-trees/drawing`, shows a loading state while the request runs, and
displays a diagnostic if it fails.

See the [backend architecture decision](<../decisions/DR-001 Serve skill trees from Rust and project user events into SQLite.md>).
See the [error-reporting decision](<../decisions/DR-002 Separate friendly Rust errors from diagnostic reports.md>).

## Open questions

- How are exercises identified across edits to their skill file?
- Will users be able to load definitions from within the app?
