import { createResource, Match, Switch } from "solid-js";
import { render } from "solid-js/web";
import { SkillTreeView } from "./skill-tree-view.tsx";
import type { SkillTree } from "./skill-tree.ts";
import "./style.css";

const treeId = "drawing";

async function loadDrawing(): Promise<SkillTree> {
  const response = await fetch(`/api/skill-trees/${treeId}`);
  if (!response.ok) {
    const body = await response.json().catch(() => undefined);
    const message = typeof body?.error === "string" ? body.error : `HTTP ${response.status}`;
    throw new Error(message);
  }
  return response.json();
}

function App() {
  const [tree] = createResource(loadDrawing);

  return (
    <Switch>
      <Match when={tree.loading}>
        <main>
          <h1>Skilltree</h1>
          <p role="status">Loading the skill tree…</p>
        </main>
      </Match>
      <Match when={tree.error}>
        {(error) => (
          <main>
            <h1>Skilltree</h1>
            <p role="alert">Could not load the skill tree. {error().message}</p>
          </main>
        )}
      </Match>
      <Match when={tree()}>{(data) => <SkillTreeView tree={data()} treeId={treeId} />}</Match>
    </Switch>
  );
}

const root = document.getElementById("root");
if (!root) {
  throw new Error("Missing Skilltree root element");
}

render(() => <App />, root);
