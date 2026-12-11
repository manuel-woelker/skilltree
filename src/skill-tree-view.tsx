import { createSignal, For, Show } from "solid-js";
import { type MarkdownFile, parseSkillTree, type Skill, type SkillTree } from "./skill-tree.ts";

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
    <main class="skill-workspace">
      <header class="workspace-header">
        <h1>{selected()?.name ?? "Skilltree"}</h1>
      </header>
      <div class="tree-viewport">
        <div class="tree">
          <header class="tree-root">
            <h2>{tree.title}</h2>
            <p>{tree.description}</p>
          </header>
          <SkillBranches skills={tree.skills} selected={selected()} onSelect={setSelected} />
        </div>
      </div>
      <aside class="details-pane" id="skill-details" aria-label="Skill details" aria-live="polite">
        <Show
          when={selected()}
          fallback={<p class="details-prompt">Select a skill to see its details and exercises.</p>}
        >
          {(skill) => (
            <>
              <Show when={skill().description}>
                <p class="skill-description">{skill().description}</p>
              </Show>
              <h2>Exercises</h2>
              <Show when={skill().exercises.length} fallback={<p>This skill has no exercises yet.</p>}>
                <ul>
                  <For each={skill().exercises}>{(exercise) => <li>{exercise}</li>}</For>
                </ul>
              </Show>
            </>
          )}
        </Show>
      </aside>
    </main>
  );
}
