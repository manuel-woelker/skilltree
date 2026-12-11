import { createSignal, For, Show } from "solid-js";
import { createExerciseActions, ExerciseView } from "./exercise-view.tsx";
import type { Skill, SkillTree } from "./skill-tree.ts";

const startingLevel = 1;

function SkillBranches(props: { skills: Skill[]; selected: Skill | undefined; onSelect: (skill: Skill) => void }) {
  return (
    <ul class="branches">
      <For each={props.skills}>
        {(skill) => (
          <li class="branch">
            <button
              type="button"
              class="skill-node"
              aria-label={`${skill.name}, level ${startingLevel}`}
              aria-pressed={props.selected === skill}
              aria-controls="skill-details"
              onClick={() => props.onSelect(skill)}
            >
              <span class="skill-name">{skill.name}</span>
              <span class="skill-level">{startingLevel}</span>
            </button>
            <Show when={skill.children.length}>
              <SkillBranches skills={skill.children} selected={props.selected} onSelect={props.onSelect} />
            </Show>
          </li>
        )}
      </For>
    </ul>
  );
}

export function SkillTreeView(props: { tree: SkillTree; treeId: string }) {
  const [selected, setSelected] = createSignal<Skill>();
  const actions = createExerciseActions(props.treeId);

  return (
    <main class="skill-workspace">
      <header class="workspace-header">
        <h1>{props.tree.title}</h1>
      </header>
      <div class="tree-viewport">
        <div class="tree">
          <SkillBranches skills={props.tree.skills} selected={selected()} onSelect={setSelected} />
        </div>
      </div>
      <aside class="details-pane" id="skill-details" aria-label="Skill details" aria-live="polite">
        <Show when={selected()} fallback={<p class="details-description">{props.tree.description}</p>}>
          {(skill) => (
            <>
              <h2>{skill().name}</h2>
              <Show when={skill().description}>
                <p class="details-description">{skill().description}</p>
              </Show>
              <h3>Exercises</h3>
              <Show when={skill().exercises.length} fallback={<p>This skill has no exercises yet.</p>}>
                <ul class="exercise-list">
                  <For each={skill().exercises}>
                    {(exercise) => <ExerciseView exercise={exercise} skillId={skill().id} actions={actions} />}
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
