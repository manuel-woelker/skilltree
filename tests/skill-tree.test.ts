import assert from "node:assert/strict";
import { test } from "node:test";
import { parseSkillTree } from "../src/skill-tree.ts";

test("keeps exercises with their skills when returning from a nested branch", () => {
  const tree = parseSkillTree(
    "# Drawing\r\n\r\n## Fundamentals\r\n- Draw a line\r\n### Perspective\r\n- Sketch a room\r\n## Observation\r\n- Draw a mug\r\n",
  );

  assert.deepEqual(tree, {
    title: "Drawing",
    skills: [
      {
        name: "Fundamentals",
        exercises: ["Draw a line"],
        children: [{ name: "Perspective", exercises: ["Sketch a room"], children: [] }],
      },
      { name: "Observation", exercises: ["Draw a mug"], children: [] },
    ],
  });
});

test("reports the source line for a skipped skill level", () => {
  assert.throws(() => parseSkillTree("# Drawing\n## Fundamentals\n#### Perspective"), /Line 3:.*skipping levels/);
});

test("reports an exercise before the first skill", () => {
  assert.throws(() => parseSkillTree("# Drawing\n- Draw a line"), /Line 2:.*before its exercises/);
});
