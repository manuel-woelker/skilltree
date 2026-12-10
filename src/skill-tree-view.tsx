import { For, Show } from "solid-js";
import { Dynamic } from "solid-js/web";
import { parseSkillTree, type Skill, type SkillTree } from "./skill-tree.ts";

const skillHeadings = ["h2", "h3", "h4", "h5", "h6"] as const;

function SkillList(props: { skills: Skill[]; depth: number }) {
  return (
    <ul class="skills">
      <For each={props.skills}>
        {(skill) => (
          <li class="skill">
            <Dynamic component={skillHeadings[props.depth]}>{skill.name}</Dynamic>
            <Show when={skill.exercises.length}>
              <ul class="exercises" aria-label="Exercises">
                <For each={skill.exercises}>{(exercise) => <li>{exercise}</li>}</For>
              </ul>
            </Show>
            <Show when={skill.children.length}>
              <SkillList skills={skill.children} depth={props.depth + 1} />
            </Show>
          </li>
        )}
      </For>
    </ul>
  );
}

export function SkillTreeView(props: { markdown: string }) {
  let tree: SkillTree;
  try {
    tree = parseSkillTree(props.markdown);
  } catch (error) {
    if (!(error instanceof Error)) throw error;
    return (
      <main>
        <h1>Skilltree</h1>
        <p role="alert">Could not load the skill tree. {error.message}</p>
      </main>
    );
  }

  return (
    <main>
      <h1>{tree.title}</h1>
      <SkillList skills={tree.skills} depth={0} />
    </main>
  );
}
