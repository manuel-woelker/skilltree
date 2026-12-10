import { createSignal, For, Show } from "solid-js";
import { type MarkdownFile, parseSkillTree, type Skill, type SkillTree } from "./skill-tree.ts";

function SkillBranches(props: { skills: Skill[]; selected: Skill | undefined; onSelect: (skill: Skill) => void }) {
  return (
    <ul class="branches">
      <For each={props.skills}>
        {(skill) => (
          <li class="branch">
            <button
              type="button"
              class="skill-node"
              aria-pressed={props.selected === skill}
              aria-controls="skill-exercises"
              onClick={() => props.onSelect(skill)}
            >
              <span class="skill-name">{skill.name}</span>
              <Show when={skill.description}>
                <span class="skill-description">{skill.description}</span>
              </Show>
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

export function SkillTreeView(props: { overview: MarkdownFile; skills: MarkdownFile[] }) {
  let tree: SkillTree;
  try {
    tree = parseSkillTree(props.overview, props.skills);
  } catch (error) {
    if (!(error instanceof Error)) throw error;
    return (
      <main>
        <h1>Skilltree</h1>
        <p role="alert">Could not load the skill tree. {error.message}</p>
      </main>
    );
  }

  const [selected, setSelected] = createSignal<Skill>();

  return (
    <main>
      <div class="tree-viewport">
        <div class="tree">
          <header class="tree-root">
            <h1>{tree.title}</h1>
            <p>{tree.description}</p>
          </header>
          <SkillBranches skills={tree.skills} selected={selected()} onSelect={setSelected} />
        </div>
      </div>
      <div id="skill-exercises" aria-live="polite">
        <Show when={selected()}>
          {(skill) => (
            <section class="exercise-panel" aria-labelledby="exercise-heading">
              <h2 id="exercise-heading">{skill().name} exercises</h2>
              <Show when={skill().exercises.length} fallback={<p>This skill has no exercises yet.</p>}>
                <ul>
                  <For each={skill().exercises}>{(exercise) => <li>{exercise}</li>}</For>
                </ul>
              </Show>
            </section>
          )}
        </Show>
      </div>
    </main>
  );
}
