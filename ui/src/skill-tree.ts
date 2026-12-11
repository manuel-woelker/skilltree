interface ExerciseResource {
  label: string;
  url: string;
}

export interface Exercise {
  id: string;
  name: string;
  description: string;
  link?: ExerciseResource;
  image?: ExerciseResource;
}

export interface Skill {
  id: string;
  name: string;
  description: string;
  exercises: Exercise[];
  children: Skill[];
}

export interface SkillTree {
  title: string;
  description: string;
  skills: Skill[];
}
