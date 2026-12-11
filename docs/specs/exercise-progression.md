# Exercise completion and skill progression

**Status** Planned

## Goal

Make progress from repeated practice visible as experience points (XP) and
skill levels.

The [exercise actions spec](exercise-actions.md) defines how the service records
starts and completions. This spec covers XP and levels derived from those events.

## Requirements

- A learner can record completion of any exercise defined in the
  [Markdown skill tree](markdown-skill-tree.md).
- Completing an exercise leaves it available for future completions.
- Each recorded completion awards XP to the exercise's associated skill.
- A skill starts at level 1.
- A skill's level increases when its accumulated XP reaches the next level
  threshold.
- The learner can see each skill's accumulated XP and current level.

## Acceptance scenarios

- Given an exercise associated with one of two skills, recording a completion
  increases the associated skill's XP. The other skill's XP and level stay
  the same.
- Given an exercise that has already been completed, recording a second
  completion awards XP again.
- Given a skill close to its next level threshold, a completion that brings
  its XP to or above that threshold increases the level shown to the learner.

## Open questions

- How much XP does a completion award, and where is that amount defined?
- How are XP thresholds calculated?
- How should the UI handle progress reads while the SQLite read model catches
  up with recorded events? See the proposed [backend architecture decision](<../decisions/DR-001 Serve skill trees from Rust and project user events into SQLite.md>).
