import { createSignal, For, Show } from "solid-js";

export function universeUrl(path: string, universe: string): string {
  return `${path}?universe=${encodeURIComponent(universe)}`;
}

export async function listUniverses(): Promise<{ ids: string[]; error?: string }> {
  try {
    const response = await fetch("/api/universes", { cache: "no-store" });
    if (response.ok) return { ids: await response.json() };
  } catch {
    // Keep the main selector available if discovery is temporarily unavailable.
  }
  return { ids: ["main"], error: "Could not load the universe list." };
}

export function UniversePicker(props: {
  current: string;
  ids: string[];
  listError?: string;
  onSelect: (id: string) => void;
  onCreate: (id: string) => void;
}) {
  const [creating, setCreating] = createSignal(false);
  const [name, setName] = createSignal("");
  const [busy, setBusy] = createSignal(false);
  const [error, setError] = createSignal("");

  async function create(event: SubmitEvent) {
    event.preventDefault();
    if (busy()) return;
    if (name().trim().startsWith("_")) {
      setError("Names starting with an underscore are reserved for automatic tests.");
      return;
    }
    setBusy(true);
    setError("");
    try {
      const response = await fetch("/api/universes", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ name: name() }),
      });
      const result = await response.json();
      if (!response.ok) {
        setError(result.error ?? "Could not create the universe.");
        return;
      }
      setName("");
      setCreating(false);
      props.onCreate(result.id);
    } catch {
      setError("Could not create the universe. Please try again.");
    } finally {
      setBusy(false);
    }
  }

  return (
    <div class="universe-picker">
      <div class="universe-controls">
        <label>
          Universe{" "}
          <select disabled={busy()} onChange={(event) => props.onSelect(event.currentTarget.value)}>
            <Show when={!props.ids.includes(props.current)}>
              <option value={props.current} disabled selected>
                {props.current.startsWith("_") ? "Test universe" : "Unavailable universe"}
              </option>
            </Show>
            <For each={props.ids}>
              {(id) => (
                <option value={id} selected={id === props.current}>
                  {id}
                </option>
              )}
            </For>
          </select>
        </label>
        <button type="button" aria-expanded={creating()} onClick={() => setCreating(!creating())}>
          New universe
        </button>
      </div>
      <Show when={creating()}>
        <form class="universe-controls" onSubmit={(event) => void create(event)}>
          <label>
            Universe name{" "}
            <input required maxlength={128} value={name()} onInput={(event) => setName(event.currentTarget.value)} />
          </label>
          <button type="submit" disabled={busy()}>
            Create
          </button>
        </form>
      </Show>
      <Show when={error() || props.listError}>
        <p role="alert">{error() || props.listError}</p>
      </Show>
    </div>
  );
}
