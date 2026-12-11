import { createMemo, createResource, createSignal, type JSX, Match, onCleanup, Show, Switch } from "solid-js";
import { render } from "solid-js/web";
import { SkillTreeView } from "./skill-tree-view.tsx";
import type { SkillTree } from "./skill-tree.ts";
import { listUniverses, UniversePicker, universeUrl } from "./universe.tsx";
import "./style.css";

const treeId = "drawing";
const selectedUniverse = () => new URLSearchParams(location.search).get("universe") ?? "main";

async function loadDrawing(universe: string): Promise<SkillTree> {
  const response = await fetch(universeUrl(`/api/skill-trees/${treeId}`, universe));
  if (!response.ok) {
    const body = await response.json().catch(() => undefined);
    const message = typeof body?.error === "string" ? body.error : `HTTP ${response.status}`;
    throw new Error(message);
  }
  return response.json();
}

function UniverseTree(props: { universe: string; controls: () => JSX.Element }) {
  const [tree] = createResource(() => loadDrawing(props.universe));
  const placeholder = (message: string, role: "status" | "alert") => (
    <main>
      <header class="workspace-header">
        <h1>Skilltree</h1>
        {props.controls()}
      </header>
      <p role={role}>{message}</p>
    </main>
  );

  return (
    <Switch>
      <Match when={tree.loading}>{placeholder("Loading the skill tree…", "status")}</Match>
      <Match when={tree.error}>
        {(error) => placeholder(`Could not load the skill tree. ${error().message}`, "alert")}
      </Match>
      <Match when={tree()}>
        {(data) => <SkillTreeView tree={data()} treeId={treeId} universe={props.universe} controls={props.controls} />}
      </Match>
    </Switch>
  );
}

function App() {
  const [current, setCurrent] = createSignal(selectedUniverse());
  const selection = createMemo(() => ({ id: current() }));
  const [universes, { refetch }] = createResource(listUniverses);
  const [created, setCreated] = createSignal<string[]>([]);
  const ids = createMemo(() => [...new Set([...(universes.latest?.ids ?? ["main"]), ...created()])]);

  const restore = () => setCurrent(selectedUniverse());
  window.addEventListener("popstate", restore);
  onCleanup(() => window.removeEventListener("popstate", restore));

  function select(id: string) {
    if (current() === id) return;
    const url = new URL(location.href);
    url.searchParams.set("universe", id);
    history.pushState(null, "", url);
    setCurrent(id);
  }

  return (
    <Show when={selection()} keyed>
      {({ id }) => (
        <UniverseTree
          universe={id}
          controls={() => (
            <UniversePicker
              current={id}
              ids={ids()}
              listError={universes.latest?.error}
              onSelect={select}
              onCreate={(createdId) => {
                setCreated((previous) => [...previous, createdId]);
                void refetch();
                select(createdId);
              }}
            />
          )}
        />
      )}
    </Show>
  );
}

const root = document.getElementById("root");
if (!root) {
  throw new Error("Missing Skilltree root element");
}

render(() => <App />, root);
