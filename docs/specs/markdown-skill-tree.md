# Markdown skill tree

**Status** Implemented

## Goal

Let authors define a skill tree and its practice exercises in Markdown so
learners can see the skills they can develop and the exercises for each skill.

## What is the file layout?

Each tree has a folder under `skill-trees/`. The folder holds one
`<tree-name>.skill-tree.md` overview and one `*.skill.md` file per skill.
The app bundles the [Drawing tree](../../skill-trees/drawing/drawing.skill-tree.md).
Edit its files to change the tree shown by the app.

## How do I write the overview?

Start with a single `#` title followed by a plain-text description. The app
uses the title in the top header and the description in the initial details pane.

```markdown
# Drawing

Build drawing skills through short, repeatable exercises.
```

## How do I write a skill?

Start with YAML front matter between `---` lines. Use a unique `id` and an
optional `parent` containing another skill's ID in the same folder. Omitting
`parent` makes the skill top-level.

```markdown
---
id: perspective
parent: fundamentals
---

# Perspective

Learn to show depth using a horizon line and a vanishing point.

- Sketch a room in one-point perspective
```

- Front matter supports `id` and `parent` as unquoted lowercase slugs, such as
  `one-point-perspective`. Use lowercase letters, digits, and single hyphens
  between segments. Each key appears at most once.
- Keep an ID stable when renaming a skill file or changing its title.
- After the front matter, add a single `#` skill title, a plain-text
  description, and zero or more single-line `- ` exercise bullets.
  Existing skills without a description can still be displayed.
- The tree must contain at least one skill. Siblings display in filename order,
  and exercises display in the order written in their skill file.

## Acceptance scenarios

- The tree is in the left pane and skill details are in the right pane. On
  narrow screens, the panes stack with the tree first.
- The full-width header shows the tree title before and after skill selection.
  The details pane shows the tree description before selection.
- The skill name appears above a circle containing its level. Skills start at
  level 1. Visible branches connect each parent skill to its children.
  File ordering does not affect parent links.
- Clicking a skill or activating it with the keyboard shows its name,
  description, and exercises in the details pane, replacing its prior content.
- Selecting a skill with no exercises shows an empty state in the panel.
- Unknown parent IDs, duplicate skill IDs, and parent cycles produce a
  diagnostic in place of the tree. Errors tied to a source line include the
  filename and line number.

## Open questions

- How are exercises identified across edits to their skill file?
- Will users be able to load definitions from within the app?
