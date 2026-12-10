export interface Skill {
  name: string;
  exercises: string[];
  children: Skill[];
}

export interface SkillTree {
  title: string;
  skills: Skill[];
}

/** Parse the heading-and-list format defined in the Markdown skill tree spec. */
export function parseSkillTree(markdown: string): SkillTree {
  const tree: SkillTree = { title: "", skills: [] };
  const path: Skill[] = [];
  const lines = markdown.replace(/^\uFEFF/, "").split(/\r?\n/);

  for (const [index, rawLine] of lines.entries()) {
    const line = rawLine.trimEnd();
    if (!line.trim()) continue;

    const heading = /^(#{1,6})[ \t]+(\S.*)$/.exec(line);
    if (!tree.title) {
      if (heading?.[1] !== "#") {
        throw new Error(`Line ${index + 1}: Start the tree with a # title.`);
      }
      tree.title = heading[2];
      continue;
    }

    if (heading) {
      const depth = heading[1].length - 1;
      if (depth === 0 || depth > path.length + 1) {
        throw new Error(`Line ${index + 1}: Use a skill heading without skipping levels.`);
      }

      const skill: Skill = { name: heading[2], exercises: [], children: [] };
      const siblings = path[depth - 2]?.children ?? tree.skills;
      siblings.push(skill);
      path.length = depth - 1;
      path.push(skill);
      continue;
    }

    const exercise = /^-[ \t]+(\S.*)$/.exec(line);
    if (!exercise) {
      throw new Error(`Line ${index + 1}: Expected a skill heading or an exercise bullet.`);
    }

    const skill = path.at(-1);
    if (!skill) {
      throw new Error(`Line ${index + 1}: Add a skill heading before its exercises.`);
    }
    skill.exercises.push(exercise[1]);
  }

  if (!tree.skills.length) {
    throw new Error("The tree must contain at least one ## skill heading.");
  }
  return tree;
}
