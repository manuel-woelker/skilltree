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
