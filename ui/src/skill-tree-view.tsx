import { createMemo, createResource, createSignal, For, type JSX, onCleanup, Show } from "solid-js";
import { createExerciseActions, ExerciseView } from "./exercise-view.tsx";
import { fetchProgress } from "./skill-progress.ts";
import type { Exercise, Skill, SkillTree } from "./skill-tree.ts";

interface ExerciseChoice {
  skill: Skill;
  exercise: Exercise;
  ancestors: string[];
}

function* exerciseChoices(skills: Skill[], ancestors: string[] = []): Generator<ExerciseChoice> {
  for (const skill of skills) {
    for (const exercise of skill.exercises) {
      yield { skill, exercise, ancestors };
    }
    yield* exerciseChoices(skill.children, [...ancestors, skill.id]);
  }
}

function SkillBranches(props: {
  skills: Skill[];
  selected: Skill | undefined;
  onSelect: (skill: Skill) => void;
  levelFor: (id: string) => number | undefined;
  isExpanded: (id: string) => boolean;
  onToggle: (id: string) => void;
}) {
  return (
    <ul class="branches">
      <For each={props.skills}>
        {(skill) => {
          const level = () => props.levelFor(skill.id);
          const expanded = () => props.isExpanded(skill.id);
          return (
            <li class="branch">
              <div class="skill-row">
                <Show when={skill.children.length} fallback={<span class="branch-spacer" aria-hidden="true" />}>
                  <button
                    class="branch-toggle"
                    type="button"
                    aria-expanded={expanded()}
                    aria-label={`${expanded() ? "Collapse" : "Expand"} ${skill.name}`}
                    onClick={() => props.onToggle(skill.id)}
                  >
                    <span aria-hidden="true" />
                  </button>
                </Show>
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
              </div>
              <Show when={skill.children.length && expanded()}>
                <SkillBranches {...props} skills={skill.children} />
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
  const [highlighted, setHighlighted] = createSignal<Exercise>();
  const allExercises = createMemo(() => [...exerciseChoices(props.tree.skills)]);
  const selectedExercises = createMemo(() => {
    const skill = selected();
    return skill
      ? allExercises().filter((choice) => choice.skill === skill || choice.ancestors.includes(skill.id))
      : [];
  });
  const localExercises = createMemo(() => selectedExercises().filter((choice) => choice.skill === selected()));
  const [collapsed, setCollapsed] = createSignal(new Set<string>());
  const branchIds = createMemo(() => {
    const ids = new Set<string>();
    const pending = [...props.tree.skills];
    for (let skill = pending.pop(); skill; skill = pending.pop()) {
      if (skill.children.length) {
        ids.add(skill.id);
        pending.push(...skill.children);
      }
    }
    return ids;
  });

  function toggleBranch(id: string) {
    const next = new Set(collapsed());
    if (!next.delete(id)) next.add(id);
    setCollapsed(next);
  }
  let detailsPane: HTMLElement | undefined;

  function selectSkill(skill: Skill) {
    setHighlighted(undefined);
    if (selected() === skill) return;
    setSelected(skill);
    if (detailsPane) detailsPane.scrollTop = 0;
  }

  function pickExercise(choices: ExerciseChoice[]) {
    const choice = choices[Math.floor(Math.random() * choices.length)];
    if (!choice) return;
    if (choice.ancestors.some((ancestor) => collapsed().has(ancestor))) {
      setCollapsed(new Set([...collapsed()].filter((id) => !choice.ancestors.includes(id))));
    }
    selectSkill(choice.skill);
    setHighlighted(choice.exercise);
    window.requestAnimationFrame(() => {
      if (!detailsPane?.isConnected || highlighted() !== choice.exercise) return;
      const card = detailsPane.querySelector(".exercise-card-highlighted");
      if (!card) return;
      const pane = detailsPane.getBoundingClientRect();
      const bounds = card.getBoundingClientRect();
      if (bounds.top < pane.top || bounds.bottom > pane.bottom) {
        detailsPane.scrollTop += bounds.top - pane.top;
      }
    });
  }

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
      <nav class="tree-viewport" aria-label="Skill tree">
        <div class="tree-controls">
          <button
            class="tree-random"
            type="button"
            disabled={!allExercises().length}
            onClick={() => pickExercise(allExercises())}
          >
            Random exercise
          </button>
          <button type="button" disabled={!collapsed().size} onClick={() => setCollapsed(new Set())}>
            Expand all
          </button>
          <button
            type="button"
            disabled={collapsed().size === branchIds().size}
            onClick={() => setCollapsed(branchIds())}
          >
            Collapse all
          </button>
        </div>
        <SkillBranches
          skills={props.tree.skills}
          selected={selected()}
          onSelect={selectSkill}
          levelFor={(id) => bySkill().get(id)?.level}
          isExpanded={(id) => !collapsed().has(id)}
          onToggle={toggleBranch}
        />
      </nav>
      <aside ref={detailsPane} class="details-pane" id="skill-details" aria-label="Skill details" aria-live="polite">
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
              <div class="exercise-picker">
                <button
                  type="button"
                  disabled={!localExercises().length}
                  onClick={() => pickExercise(localExercises())}
                >
                  Random in this skill
                </button>
                <button
                  type="button"
                  disabled={!selectedExercises().length}
                  onClick={() => pickExercise(selectedExercises())}
                >
                  Random including subskills
                </button>
              </div>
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
                        highlighted={highlighted() === exercise}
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
