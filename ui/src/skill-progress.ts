import { universeUrl } from "./universe.tsx";

export interface SkillProgress {
  skillId: string;
  xp: number;
  level: number;
  completions: number;
  xpToNextLevel: number;
}

export interface ExerciseProgress {
  skillId: string;
  exerciseId: string;
  completions: number;
  lastCompletedAt: string | null;
}

export interface TreeProgress {
  xpPerLevel: number;
  skills: SkillProgress[];
  exercises: ExerciseProgress[];
}

export async function fetchProgress(
  treeId: string,
  universe: string,
): Promise<{ data: TreeProgress } | { error: string }> {
  try {
    const response = await fetch(universeUrl(`/api/skill-trees/${treeId}/progress`, universe));
    if (response.ok) return { data: await response.json() };

    const body = await response.json().catch(() => undefined);
    const error = typeof body?.error === "string" ? body.error : "Could not load skill progress.";
    const reference = typeof body?.requestId === "string" ? ` Reference: ${body.requestId}.` : "";
    return { error: error + reference };
  } catch {
    return { error: "Could not load skill progress." };
  }
}
