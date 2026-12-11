export interface SkillProgress {
  skillId: string;
  xp: number;
  level: number;
  completions: number;
  xpToNextLevel: number;
}

export interface TreeProgress {
  xpPerLevel: number;
  skills: SkillProgress[];
}

export async function fetchProgress(treeId: string): Promise<{ data: TreeProgress } | { error: string }> {
  try {
    const response = await fetch(`/api/skill-trees/${treeId}/progress`);
    if (response.ok) return { data: await response.json() };

    const body = await response.json().catch(() => undefined);
    const error = typeof body?.error === "string" ? body.error : "Could not load skill progress.";
    const reference = typeof body?.requestId === "string" ? ` Reference: ${body.requestId}.` : "";
    return { error: error + reference };
  } catch {
    return { error: "Could not load skill progress." };
  }
}
