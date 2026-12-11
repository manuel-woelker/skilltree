import { createMemo, createResource, createSignal, For, type JSX, onCleanup, Show } from "solid-js";
import { createExerciseActions, ExerciseView } from "./exercise-view.tsx";
import { fetchProgress } from "./skill-progress.ts";
import type { Skill, SkillTree } from "./skill-tree.ts";

function SkillBranches(props: {
  skills: Skill[];
  selected: Skill | undefined;
  onSelect: (skill: Skill) => void;
  levelFor: (id: string) => number | undefined;
}) {
  return (
    <ul class="branches">
      <For each={props.skills}>
        {(skill) => {
          const level = () => props.levelFor(skill.id);
          return (
            <li class="branch">
              <button
                type="button"
                class="skill-node"
                aria-label={level() === undefined ? skill.name : `${skill.name}, level ${level()}`}
                aria-pressed={props.selected === skill}
                aria-controls="skill-details"
                onClick={() => props.onSelect(skill)}
              >
                <span class="skill-name">{skill.name}</span>
                <span class="skill-level">{level() ?? "—"}</span>
              </button>
              <Show when={skill.children.length}>
                <SkillBranches
                  skills={skill.children}
                  selected={props.selected}
                  onSelect={props.onSelect}
                  levelFor={props.levelFor}
                />
              </Show>
            </li>
          );
        }}
      </For>
    </ul>
  );
}

export function SkillTreeView(props: {
  tree: SkillTree;
  treeId: string;
  universe: string;
  controls: () => JSX.Element;
}) {
  const [selected, setSelected] = createSignal<Skill>();
  const [progress, { refetch }] = createResource(() => fetchProgress(props.treeId, props.universe));
  const refreshProgress = () => void refetch();
  const data = () => {
    const result = progress.latest;
    return result && "data" in result ? result.data : undefined;
  };
  const error = () => {
    const result = progress.latest;
    return result && "error" in result ? result.error : undefined;
  };
  const bySkill = createMemo(() => new Map(data()?.skills.map((skill) => [skill.skillId, skill])));
  const byExercise = createMemo(
    () => new Map(data()?.exercises.map((exercise) => [`${exercise.skillId}/${exercise.exerciseId}`, exercise])),
  );
  const [now, setNow] = createSignal(Date.now());
  const clock = window.setInterval(() => setNow(Date.now()), 60_000);
  onCleanup(() => window.clearInterval(clock));
  const actions = createExerciseActions(props.treeId, props.universe, refreshProgress);

  return (
    <main class="skill-workspace">
      <header class="workspace-header">
        <h1>{props.tree.title}</h1>
        {props.controls()}
      </header>
      <div class="tree-viewport">
        <div class="tree">
          <SkillBranches
            skills={props.tree.skills}
            selected={selected()}
            onSelect={setSelected}
            levelFor={(id) => bySkill().get(id)?.level}
          />
        </div>
      </div>
      <aside class="details-pane" id="skill-details" aria-label="Skill details" aria-live="polite">
        <Show when={progress.loading && !progress.latest}>
          <p role="status">Loading skill progress…</p>
        </Show>
        <Show when={error()}>
          <p role="alert">{error()}</p>
          <button type="button" disabled={progress.loading} onClick={refreshProgress}>
            Retry loading progress
          </button>
        </Show>
        <Show when={selected()} fallback={<p class="details-description">{props.tree.description}</p>}>
          {(skill) => (
            <>
              <h2>{skill().name}</h2>
              <Show when={skill().description}>
                <p class="details-description">{skill().description}</p>
              </Show>
              <Show when={bySkill().get(skill().id)}>
                {(stats) => {
                  const levelXp = () => data()?.xpPerLevel ?? 0;
                  return (
                    <div class="skill-progress">
                      <p>
                        <strong>Level {stats().level}</strong> · {stats().xp} XP
                      </p>
                      <progress
                        aria-label={`Progress to level ${stats().level + 1}`}
                        value={levelXp() - stats().xpToNextLevel}
                        max={levelXp()}
                      />
                      <p>
                        {stats().xpToNextLevel} XP to level {stats().level + 1}
                      </p>
                    </div>
                  );
                }}
              </Show>
              <h3>Exercises</h3>
              <Show when={skill().exercises.length} fallback={<p>This skill has no exercises yet.</p>}>
                <ul class="exercise-list">
                  <For each={skill().exercises}>
                    {(exercise) => (
                      <ExerciseView
                        exercise={exercise}
                        skillId={skill().id}
                        actions={actions}
                        progress={byExercise().get(`${skill().id}/${exercise.id}`)}
                        now={now()}
                      />
                    )}
                  </For>
                </ul>
              </Show>
            </>
          )}
        </Show>
      </aside>
    </main>
  );
}
