import assert from "node:assert/strict";
import { test } from "node:test";
import { parseSkillTree } from "../src/skill-tree.ts";

const overview = { path: "drawing.skill-tree.md", markdown: "# Drawing\n\nPractice drawing." };

test("links skills by ID regardless of filename order and keeps their exercises separate", () => {
  const tree = parseSkillTree(overview, [
    {
      path: "a-perspective.skill.md",
      markdown:
        "---\r\nid: perspective\r\nparent: fundamentals\r\n---\r\n# Perspective\r\n\r\nPractice depth.\r\n\r\n- Sketch a room",
    },
    { path: "observation.skill.md", markdown: "---\nid: observation\n---\n# Observation\n- Draw a mug" },
    { path: "basics.skill.md", markdown: "---\nid: fundamentals\n---\n# Renamed fundamentals\n- Draw a line" },
  ]);

  assert.deepEqual(tree, {
    title: "Drawing",
    description: "Practice drawing.",
    skills: [
      {
        id: "fundamentals",
        name: "Renamed fundamentals",
        description: "",
        exercises: ["Draw a line"],
        children: [
          {
            id: "perspective",
            name: "Perspective",
            description: "Practice depth.",
            exercises: ["Sketch a room"],
            children: [],
          },
        ],
      },
      { id: "observation", name: "Observation", description: "", exercises: ["Draw a mug"], children: [] },
    ],
  });
});

test("reports the file and line for an unknown parent", () => {
  assert.throws(
    () =>
      parseSkillTree(overview, [{ path: "child.skill.md", markdown: "---\nid: child\nparent: missing\n---\n# Child" }]),
    /child\.skill\.md:3: Unknown parent skill "missing"/,
  );
});

test("reports duplicate IDs", () => {
  assert.throws(
    () =>
      parseSkillTree(overview, [
        { path: "a.skill.md", markdown: "---\nid: basics\n---\n# Basics" },
        { path: "b.skill.md", markdown: "---\nid: basics\n---\n# More basics" },
      ]),
    /b\.skill\.md:2: Duplicate skill ID "basics"/,
  );
});

test("rejects a parent cycle even when the tree has an unrelated root", () => {
  assert.throws(
    () =>
      parseSkillTree(overview, [
        { path: "a.skill.md", markdown: "---\nid: a\nparent: b\n---\n# A" },
        { path: "b.skill.md", markdown: "---\nid: b\nparent: a\n---\n# B" },
        { path: "root.skill.md", markdown: "---\nid: root\n---\n# Root" },
      ]),
    /a\.skill\.md:3: Parent chain for "a" leads to a cycle/,
  );
});
