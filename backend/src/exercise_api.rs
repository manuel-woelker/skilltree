use std::sync::Arc;

use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use serde::Deserialize;
use uuid::Uuid;

use crate::{
    AppState,
    events::{Action, Event, EventKind, ExerciseKey, RecordError},
    http_error::ApiError,
    load_tree,
    report::{Report, WithContext},
    skill_tree::is_slug,
    universes::UniverseQuery,
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ActionRequest {
    event_id: Uuid,
    attempt_id: Option<Uuid>,
}

type ExercisePath = Path<(String, String, String)>;

pub async fn start(
    State(state): State<Arc<AppState>>,
    Path(ids): ExercisePath,
    Query(universe): Query<UniverseQuery>,
    Json(request): Json<ActionRequest>,
) -> Result<(StatusCode, Json<Event>), ApiError> {
    record(state, universe, ids, request, EventKind::ExerciseStarted).await
}

pub async fn complete(
    State(state): State<Arc<AppState>>,
    Path(ids): ExercisePath,
    Query(universe): Query<UniverseQuery>,
    Json(request): Json<ActionRequest>,
) -> Result<(StatusCode, Json<Event>), ApiError> {
    record(state, universe, ids, request, EventKind::ExerciseCompleted).await
}

fn write_error(report: Report) -> ApiError {
    ApiError::internal_with_message(
        report,
        "We couldn’t save the exercise action. Please try again.",
    )
}

fn record_error(error: RecordError) -> ApiError {
    match error {
        RecordError::Conflict(message) => ApiError::client(StatusCode::CONFLICT, message),
        RecordError::Storage(report) => write_error(report),
    }
}

async fn record(
    state: Arc<AppState>,
    universe: UniverseQuery,
    (tree_id, skill_id, exercise_id): (String, String, String),
    request: ActionRequest,
    kind: EventKind,
) -> Result<(StatusCode, Json<Event>), ApiError> {
    if !is_slug(&tree_id) || !is_slug(&skill_id) || !is_slug(&exercise_id) {
        return Err(ApiError::client(
            StatusCode::NOT_FOUND,
            "This exercise doesn’t exist.",
        ));
    }
    if kind == EventKind::ExerciseStarted && request.attempt_id.is_some() {
        return Err(ApiError::client(
            StatusCode::BAD_REQUEST,
            "Starting an exercise creates a new attempt.",
        ));
    }
    if request.event_id.is_nil()
        || request
            .attempt_id
            .is_some_and(|id| id.is_nil() || id == request.event_id)
    {
        return Err(ApiError::client(
            StatusCode::BAD_REQUEST,
            "Use a new event ID for each action.",
        ));
    }
    let action = Action {
        event_id: request.event_id,
        attempt_id: request.attempt_id,
        kind,
        exercise: ExerciseKey {
            tree_id,
            skill_id,
            exercise_id,
        },
    };

    let (event, created) = tokio::task::spawn_blocking(move || {
        let store = state.universes.resolve(&universe)?;
        let mut events = store
            .events
            .lock()
            .map_err(|_| write_error(Report::message("The event log lock was poisoned.")))?;
        if let Some(event) = events.existing(&action).map_err(record_error)? {
            return Ok((event, false));
        }
        let exercise = &action.exercise;
        let tree = load_tree(&state.root, &exercise.tree_id)?;
        if !tree.contains_exercise(&exercise.skill_id, &exercise.exercise_id) {
            return Err(ApiError::client(
                StatusCode::NOT_FOUND,
                "This exercise doesn’t exist.",
            ));
        }
        events.append(action).map_err(record_error)
    })
    .await
    .with_context(|| "join the exercise event writer task")
    .map_err(write_error)??;

    let status = if created {
        StatusCode::CREATED
    } else {
        StatusCode::OK
    };
    Ok((status, Json(event)))
}
