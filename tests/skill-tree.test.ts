import assert from "node:assert/strict";
import { test } from "node:test";
import { parseSkillTree } from "../src/skill-tree.ts";

const overview = { path: "drawing.skill-tree.md", markdown: "# Drawing\n\nPractice drawing." };
const files = [
  {
    path: "a-perspective.skill.md",
    markdown: "---\r\nid: perspective\r\n---\r\n# Perspective\r\n\r\nPractice depth.\r\n\r\n- Sketch a room",
  },
  { path: "observation.skill.md", markdown: "---\nid: observation\n---\n# Observation\n- Draw a mug" },
  { path: "basics.skill.md", markdown: "---\nid: fundamentals\n---\n# Renamed fundamentals\n- Draw a line" },
  { path: "shading.skill.md", markdown: "---\nid: shading\n---\n# Shading" },
];

function withHierarchy(hierarchy: string) {
  return { ...overview, markdown: `---\nskills:\n${hierarchy}\n---\n\n${overview.markdown}` };
}

test("builds the authored hierarchy and appends omitted skills at the top level", () => {
  const tree = parseSkillTree(withHierarchy("  fundamentals:\n    shading:\n    perspective:"), files);

  assert.equal(tree.title, "Drawing");
  assert.equal(tree.description, "Practice drawing.");
  assert.deepEqual(
    tree.skills.map((skill) => skill.id),
    ["fundamentals", "observation"],
  );
  assert.deepEqual(
    tree.skills[0].children.map((skill) => skill.id),
    ["shading", "perspective"],
  );
  assert.deepEqual(tree.skills[0].exercises, ["Draw a line"]);
  assert.equal(tree.skills[0].children[1].description, "Practice depth.");
  assert.deepEqual(tree.skills[0].children[1].exercises, ["Sketch a room"]);
});

test("supports deeper nesting and returns to a new root", () => {
  const tree = parseSkillTree(
    withHierarchy("  fundamentals:\n    shading:\n      perspective:\n  observation:"),
    files,
  );
  assert.deepEqual(
    tree.skills.map((skill) => skill.id),
    ["fundamentals", "observation"],
  );
  assert.equal(tree.skills[0].children[0].children[0].id, "perspective");
});

test("places every skill at the top level in filename order without an explicit hierarchy", () => {
  const tree = parseSkillTree(overview, files);
  assert.deepEqual(
    tree.skills.map((skill) => skill.id),
    ["perspective", "fundamentals", "observation", "shading"],
  );
  assert.ok(tree.skills.every((skill) => skill.children.length === 0));
});

test("reports the overview file and line for unknown IDs, repeated IDs, and skipped indentation", () => {
  assert.throws(
    () => parseSkillTree(withHierarchy("  missing:"), files),
    /drawing\.skill-tree\.md:3: Unknown skill ID "missing"/,
  );
  assert.throws(
    () => parseSkillTree(withHierarchy("  fundamentals:\n    fundamentals:"), files),
    /drawing\.skill-tree\.md:4: Skill ID "fundamentals" appears more than once/,
  );
  assert.throws(
    () => parseSkillTree(withHierarchy("  fundamentals:\n      perspective:"), files),
    /drawing\.skill-tree\.md:4: Expected a skill ID/,
  );
});

test("reports duplicate file IDs", () => {
  assert.throws(
    () =>
      parseSkillTree(overview, [...files, { path: "z.skill.md", markdown: "---\nid: shading\n---\n# More shading" }]),
    /z\.skill\.md:2: Duplicate skill ID "shading"/,
  );
});
