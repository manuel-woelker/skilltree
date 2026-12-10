export interface MarkdownFile {
  path: string;
  markdown: string;
}

export interface Skill {
  id: string;
  name: string;
  description: string;
  exercises: string[];
  children: Skill[];
}

export interface SkillTree {
  title: string;
  description: string;
  skills: Skill[];
}

interface SkillDefinition {
  skill: Skill;
  path: string;
  idLine: number;
  parent?: { id: string; line: number };
}

function readLines(file: MarkdownFile): string[] {
  return file.markdown
    .replace(/^\uFEFF/, "")
    .split(/\r?\n/)
    .map((line) => line.trimEnd());
}

function readHeading(file: MarkdownFile, lines: string[], start: number) {
  const index = lines.findIndex((line, index) => index >= start && line !== "");
  const heading = /^#[ \t]+(\S.*)$/.exec(lines[index] ?? "");
  if (!heading) {
    throw new Error(`${file.path}:${index === -1 ? start + 1 : index + 1}: Expected a # title.`);
  }
  return { title: heading[1], index };
}

function parseSkill(file: MarkdownFile): SkillDefinition {
  const lines = readLines(file);
  const end = lines.indexOf("---", 1);
  if (lines[0] !== "---" || end === -1) {
    throw new Error(`${file.path}:1: Expected YAML front matter between --- lines.`);
  }

  const metadata = new Map<string, { id: string; line: number }>();
  for (let index = 1; index < end; index++) {
    const line = lines[index];
    if (!line || line.trimStart().startsWith("#")) continue;

    const entry = /^(id|parent):[ \t]+([a-z0-9]+(?:-[a-z0-9]+)*)$/.exec(line);
    if (!entry || metadata.has(entry[1])) {
      throw new Error(`${file.path}:${index + 1}: Expected a unique id or parent key with a lowercase slug.`);
    }
    metadata.set(entry[1], { id: entry[2], line: index + 1 });
  }
  const id = metadata.get("id");
  if (!id) {
    throw new Error(`${file.path}:1: Skill front matter requires an id.`);
  }

  const heading = readHeading(file, lines, end + 1);
  const body = lines.slice(heading.index + 1);
  const firstExercise = body.findIndex((line) => /^-(?:[ \t]|$)/.test(line));
  const descriptionEnd = firstExercise === -1 ? body.length : firstExercise;
  const description = body.slice(0, descriptionEnd).join("\n").trim();
  const exercises: string[] = [];
  for (const [index, line] of body.slice(descriptionEnd).entries()) {
    if (!line) continue;

    const bullet = /^-[ \t]+(\S.*)$/.exec(line);
    if (!bullet) {
      throw new Error(`${file.path}:${heading.index + descriptionEnd + index + 2}: Expected an exercise bullet.`);
    }
    exercises.push(bullet[1]);
  }

  return {
    skill: { id: id.id, name: heading.title, description, exercises, children: [] },
    path: file.path,
    idLine: id.line,
    parent: metadata.get("parent"),
  };
}

/** Assemble a tree from its overview and the skill files in the same folder. */
export function parseSkillTree(overview: MarkdownFile, files: MarkdownFile[]): SkillTree {
  const lines = readLines(overview);
  const heading = readHeading(overview, lines, 0);
  const description = lines
    .slice(heading.index + 1)
    .map((line) => line.trim())
    .join("\n")
    .trim();
  if (!description) {
    throw new Error(`${overview.path}: Add a description below the tree title.`);
  }
  if (!files.length) {
    throw new Error(`${overview.path}: The tree must contain at least one .skill.md file.`);
  }

  const definitions = new Map<string, SkillDefinition>();
  for (const file of [...files].sort((a, b) => a.path.localeCompare(b.path, "en"))) {
    const definition = parseSkill(file);
    const { skill, path, idLine } = definition;
    if (definitions.has(skill.id)) {
      throw new Error(`${path}:${idLine}: Duplicate skill ID "${skill.id}".`);
    }
    definitions.set(skill.id, definition);
  }

  const skills: Skill[] = [];
  for (const { skill, path, parent } of definitions.values()) {
    if (!parent) {
      skills.push(skill);
      continue;
    }
    const parentSkill = definitions.get(parent.id)?.skill;
    if (!parentSkill) {
      throw new Error(`${path}:${parent.line}: Unknown parent skill "${parent.id}".`);
    }
    parentSkill.children.push(skill);
  }

  // Each skill has at most one parent, so a cycle makes its branch unreachable from the roots.
  const reachable = new Set<string>();
  const pending = [...skills];
  for (let skill = pending.pop(); skill; skill = pending.pop()) {
    reachable.add(skill.id);
    for (const child of skill.children) pending.push(child);
  }
  for (const { skill, path, parent } of definitions.values()) {
    if (parent && !reachable.has(skill.id)) {
      throw new Error(`${path}:${parent.line}: Parent chain for "${skill.id}" leads to a cycle.`);
    }
  }

  return { title: heading.title, description, skills };
}
