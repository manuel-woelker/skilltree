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

function frontMatterEnd(file: MarkdownFile, lines: string[]): number {
  const end = lines.indexOf("---", 1);
  if (lines[0] !== "---" || end === -1) {
    throw new Error(`${file.path}:1: Expected YAML front matter between --- lines.`);
  }
  return end;
}

function metadataEntries(lines: string[], end: number) {
  return lines
    .slice(1, end)
    .map((text, index) => ({ text, line: index + 2 }))
    .filter(({ text }) => text && !text.trimStart().startsWith("#"));
}

function parseSkill(file: MarkdownFile): SkillDefinition {
  const lines = readLines(file);
  const end = frontMatterEnd(file, lines);
  let id: string | undefined;
  let idLine = 1;
  for (const { text, line } of metadataEntries(lines, end)) {
    const entry = /^id: +([a-z0-9]+(?:-[a-z0-9]+)*)$/.exec(text);
    if (!entry || id) {
      throw new Error(`${file.path}:${line}: Expected a single id key with a lowercase slug.`);
    }
    id = entry[1];
    idLine = line;
  }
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
    skill: { id, name: heading.title, description, exercises, children: [] },
    path: file.path,
    idLine,
  };
}

function placeSkills(
  overview: MarkdownFile,
  entries: ReturnType<typeof metadataEntries>,
  definitions: Map<string, Skill>,
) {
  const roots: Skill[] = [];
  const levels: Skill[][] = [roots];
  const placed = new Set<string>();

  for (const { text, line } of entries) {
    const entry = /^( +)([a-z0-9]+(?:-[a-z0-9]+)*):$/.exec(text);
    const depth = entry ? entry[1].length / 2 : 0;
    if (!entry || !Number.isInteger(depth) || depth > levels.length) {
      throw new Error(
        `${overview.path}:${line}: Expected a skill ID followed by a colon, indented two spaces per level.`,
      );
    }

    const id = entry[2];
    const skill = definitions.get(id);
    if (!skill) {
      throw new Error(`${overview.path}:${line}: Unknown skill ID "${id}".`);
    }
    if (placed.has(id)) {
      throw new Error(`${overview.path}:${line}: Skill ID "${id}" appears more than once in the hierarchy.`);
    }

    placed.add(id);
    levels[depth - 1].push(skill);
    levels.length = depth;
    levels.push(skill.children);
  }

  for (const skill of definitions.values()) {
    if (!placed.has(skill.id)) roots.push(skill);
  }
  return roots;
}

/** Assemble a tree from its overview and the skill files in the same folder. */
export function parseSkillTree(overview: MarkdownFile, files: MarkdownFile[]): SkillTree {
  const lines = readLines(overview);
  const end = lines[0] === "---" ? frontMatterEnd(overview, lines) : -1;
  const [hierarchy, ...entries] = end === -1 ? [] : metadataEntries(lines, end);
  if (end !== -1 && hierarchy?.text !== "skills:") {
    throw new Error(`${overview.path}:${hierarchy?.line ?? 2}: Expected a skills mapping.`);
  }
  const heading = readHeading(overview, lines, end + 1);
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

  const definitions = new Map<string, Skill>();
  for (const file of [...files].sort((a, b) => a.path.localeCompare(b.path, "en"))) {
    const definition = parseSkill(file);
    const { skill, path, idLine } = definition;
    if (definitions.has(skill.id)) {
      throw new Error(`${path}:${idLine}: Duplicate skill ID "${skill.id}".`);
    }
    definitions.set(skill.id, skill);
  }

  const skills = placeSkills(overview, entries, definitions);
  return { title: heading.title, description, skills };
}
