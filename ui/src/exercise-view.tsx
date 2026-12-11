import { Show } from "solid-js";
import { createStore } from "solid-js/store";
import type { Exercise } from "./skill-tree.ts";

type Action = "start" | "complete";

interface Command {
  action: Action;
  eventId: string;
  attemptId?: string;
}

interface ExerciseState {
  attemptId?: string;
  busy?: boolean;
  retry?: Command;
  message?: string;
  error?: string;
}

export function createExerciseActions(treeId: string, onCompletion: () => void) {
  const [states, setStates] = createStore<Record<string, ExerciseState>>({});
  const keyFor = (skillId: string, exerciseId: string) => `${skillId}/${exerciseId}`;

  return {
    state(skillId: string, exerciseId: string) {
      return states[keyFor(skillId, exerciseId)];
    },
    async record(skillId: string, exerciseId: string, action: Action, attemptId?: string) {
      const key = keyFor(skillId, exerciseId);
      const previous = states[key];
      if (previous?.busy) return;

      const retry = previous?.retry;
      const command =
        retry?.action === action && retry.attemptId === attemptId
          ? retry
          : { action, attemptId, eventId: crypto.randomUUID() };
      setStates(key, { busy: true, retry: command, message: undefined, error: undefined });
      try {
        const response = await fetch(`/api/skill-trees/${treeId}/skills/${skillId}/exercises/${exerciseId}/${action}`, {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({ eventId: command.eventId, attemptId: command.attemptId }),
        });
        if (!response.ok) {
          const body = await response.json().catch(() => undefined);
          const message = typeof body?.error === "string" ? body.error : "Could not save this action. Try again.";
          const reference = typeof body?.requestId === "string" ? ` Reference: ${body.requestId}.` : "";
          throw new Error(message + reference);
        }
        const event: { attemptId: string } = await response.json();
        if (action === "start") {
          setStates(key, { attemptId: event.attemptId, message: "Attempt started." });
        } else {
          if (attemptId) setStates(key, { attemptId: undefined });
          setStates(key, { message: "Completion recorded." });
          onCompletion();
        }
        setStates(key, { retry: undefined });
      } catch (error) {
        setStates(key, { error: error instanceof Error ? error.message : "Could not save this action. Try again." });
      } finally {
        setStates(key, { busy: false });
      }
    },
  };
}

export function ExerciseView(props: {
  exercise: Exercise;
  skillId: string;
  actions: ReturnType<typeof createExerciseActions>;
}) {
  const state = () => props.actions.state(props.skillId, props.exercise.id);
  const record = (action: Action, attemptId?: string) =>
    props.actions.record(props.skillId, props.exercise.id, action, attemptId);

  return (
    <li class="exercise-card">
      <h4>{props.exercise.name}</h4>
      <Show when={props.exercise.description}>
        <p class="exercise-instructions">{props.exercise.description}</p>
      </Show>
      <Show when={props.exercise.image}>
        {(image) => (
          <img
            class="exercise-image"
            src={image().url}
            alt={image().label}
            loading="lazy"
            referrerpolicy="no-referrer"
          />
        )}
      </Show>
      <Show when={props.exercise.link}>
        {(link) => (
          <a class="exercise-link" href={link().url} target="_blank" rel="noreferrer">
            {link().label}
          </a>
        )}
      </Show>
      <div class="exercise-actions">
        <Show
          when={state()?.attemptId}
          fallback={
            <button type="button" disabled={state()?.busy} onClick={() => void record("start")}>
              Start exercise
            </button>
          }
        >
          {(attempt) => (
            <button type="button" disabled={state()?.busy} onClick={() => void record("complete", attempt())}>
              Complete attempt
            </button>
          )}
        </Show>
        <button type="button" disabled={state()?.busy} onClick={() => void record("complete")}>
          Complete without starting
        </button>
      </div>
      <Show when={state()?.busy}>
        <p class="exercise-feedback" role="status">
          Saving…
        </p>
      </Show>
      <Show when={state()?.message}>
        <p class="exercise-feedback" role="status">
          {state()?.message}
        </p>
      </Show>
      <Show when={state()?.error}>
        <p class="exercise-feedback" role="alert">
          {state()?.error}
        </p>
      </Show>
    </li>
  );
}
