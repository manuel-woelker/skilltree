# Markdown skill tree

**Status** Planned

## Goal

Let authors define a skill tree and its practice exercises in Markdown so
learners can see the skills they can develop and the exercises for each skill.

## Requirements

- A Markdown definition describes the skills and their relationships in the tree.
- The definition can associate exercises with a skill. Each exercise belongs
  to one skill.
- Skilltree displays the defined skill hierarchy and shows each exercise under
  its associated skill.

## Acceptance scenarios

- Given a definition with a parent skill and a child skill, opening the tree
  shows both skills and their parent-child relationship.
- Given a definition with different exercises under two skills, viewing either
  skill shows the exercises associated with that skill.

## Open questions

- What Markdown syntax represents skills, relationships, and exercises?
- How does a user provide or update the Markdown definition?
- How are skills and exercises identified across edits to the definition?
- How should Skilltree report invalid definitions?
