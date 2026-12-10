# Markdown skill tree

**Status** Implemented

## Goal

Let authors define a skill tree and its practice exercises in Markdown so
learners can see the skills they can develop and the exercises for each skill.

## Requirements

- A Markdown definition describes the skills and their relationships in the tree.
- The definition can associate exercises with a skill. Each exercise belongs
  to one skill.
- Skilltree displays the defined skill hierarchy and shows each exercise under
  its associated skill.
- For an invalid definition, Skilltree displays a diagnostic in place of the
  tree. Errors tied to a source line include its line number.

## What is the Markdown format?

```markdown
# Drawing

## Fundamentals
- Draw ten straight lines

### Perspective
- Sketch a room in one-point perspective

## Observation
- Draw an object from life
```

- Start with one `#` heading for the tree title. Each `##` heading starts a
  top-level skill. Use `###` through `######` for nested skills. A heading one
  level deeper opens a child, and a heading at the same or a shallower level
  opens a sibling at that level. Heading levels cannot be skipped.
- Use one `- ` bullet per exercise under its skill heading. An exercise belongs
  to the most recent skill heading. A skill can have exercises, child skills,
  both, or neither.
- Start headings and bullets at the beginning of their line. Use single-line,
  nonempty labels. Labels display as plain text. Blank lines are optional.
- Include at least one skill. The format supports headings and exercise bullets.
  Other nonblank lines produce a diagnostic.

The app loads one bundled [example definition](../../src/example-skill-tree.md).
Edit that file and rebuild to change the bundled tree. The app preserves skill
and exercise order from the file.

## Acceptance scenarios

- Given a definition with a parent skill and a child skill, opening the tree
  shows both skills and their parent-child relationship.
- Given a definition with different exercises under two skills, viewing either
  skill shows the exercises associated with that skill.
- Given a heading that skips a level, opening the tree shows a diagnostic with
  the offending line number.

## Open questions

- How are skills and exercises identified across edits to the definition?
- Will users be able to load definitions from within the app?
