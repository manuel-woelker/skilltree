mod events;
mod exercise_api;
mod http_error;
mod progress;
mod report;
mod skill_tree;

use std::{
    error::Error,
    io,
    net::SocketAddr,
    path::{Path as FsPath, PathBuf},
    process::ExitCode,
    sync::{Arc, Mutex},
};

use axum::{
    Json, Router,
    extract::{Path, State},
    http::{HeaderName, header::CACHE_CONTROL},
    middleware,
    routing::{get, post},
};
use events::{EventLog, LOCAL_USER};
use http_error::{ApiError, error_boundary};
use progress::{ProgressStore, TreeProgress};
use report::{Report, WithContext};
use skill_tree::{DefinitionDiagnostic, SkillTree, is_slug, load};

fn tree_load_error(report: Report) -> ApiError {
    let diagnostic = report
        .source()
        .and_then(|source| source.downcast_ref::<DefinitionDiagnostic>());
    if let Some(diagnostic) = diagnostic {
        let message = match diagnostic.location() {
            Some(location) => format!("The skill tree definition is invalid. Check {location}."),
            None => "The skill tree definition is invalid.".into(),
        };
        return ApiError::internal_with_message(report, message);
    }
    ApiError::internal(report)
}

struct AppState {
    root: PathBuf,
    events: Mutex<EventLog>,
    progress: Mutex<ProgressStore>,
}

fn load_tree(root: &FsPath, id: &str) -> Result<SkillTree, ApiError> {
    if !is_slug(id) {
        return Err(ApiError::not_found());
    }
    let directory = root.join(id);
    let metadata = match directory.symlink_metadata() {
        Err(source) if source.kind() == io::ErrorKind::NotFound => {
            return Err(ApiError::not_found());
        }
        result => result
            .with_context(|| format!("inspect skill tree directory {}", directory.display()))
            .map_err(ApiError::internal)?,
    };
    if !metadata.is_dir() {
        return Err(ApiError::not_found());
    }

    load(&directory, id)
        .with_context(|| format!("load skill tree {id}"))
        .map_err(tree_load_error)
}

async fn get_tree(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Json<SkillTree>, ApiError> {
    tokio::task::spawn_blocking(move || load_tree(&state.root, &id).map(Json))
        .await
        .with_context(|| "join the skill tree reader task")
        .map_err(ApiError::internal)?
}

async fn get_progress(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<([(HeaderName, &'static str); 1], Json<TreeProgress>), ApiError> {
    fn read_error(report: Report) -> ApiError {
        ApiError::internal_with_message(
            report,
            "We couldn’t load skill progress. Please try again.",
        )
    }

    tokio::task::spawn_blocking(move || {
        let tree = load_tree(&state.root, &id)?;
        let events = state
            .events
            .lock()
            .map_err(|_| read_error(Report::message("The event log lock was poisoned.")))?;
        let mut progress = state
            .progress
            .lock()
            .map_err(|_| read_error(Report::message("The progress database lock was poisoned.")))?;
        progress.catch_up(events.history()).map_err(read_error)?;
        let counts = progress.counts(LOCAL_USER, &id).map_err(read_error)?;
        Ok((
            [(CACHE_CONTROL, "no-store")],
            Json(TreeProgress::for_tree(&tree, counts)),
        ))
    })
    .await
    .with_context(|| "join the skill progress reader task")
    .map_err(read_error)?
}

async fn run() -> Result<(), Report> {
    let mut args = std::env::args().skip(1);
    let root = PathBuf::from(args.next().unwrap_or_else(|| "skill-trees".into()));
    let address: SocketAddr = args
        .next()
        .unwrap_or_else(|| "127.0.0.1:3000".into())
        .parse()
        .with_context(|| "parse the API listen address")?;
    let event_path = PathBuf::from(args.next().unwrap_or_else(|| "data/events.jsonl".into()));
    if args.next().is_some() {
        return Err(Report::message(
            "Usage: skilltree-backend [definitions-root] [listen-address] [event-log]",
        ));
    }

    let listener = tokio::net::TcpListener::bind(address)
        .await
        .with_context(|| format!("bind the Skilltree API to {address}"))?;
    let events = EventLog::open(&event_path)?;
    let mut progress = ProgressStore::open(&event_path.with_added_extension("progress.sqlite3"))?;
    progress.catch_up(events.history())?;
    let app = Router::new()
        .route("/api/skill-trees/{id}", get(get_tree))
        .route("/api/skill-trees/{id}/progress", get(get_progress))
        .route(
            "/api/skill-trees/{tree}/skills/{skill}/exercises/{exercise}/start",
            post(exercise_api::start),
        )
        .route(
            "/api/skill-trees/{tree}/skills/{skill}/exercises/{exercise}/complete",
            post(exercise_api::complete),
        )
        .layer(middleware::from_fn(error_boundary))
        .with_state(Arc::new(AppState {
            root,
            events: Mutex::new(events),
            progress: Mutex::new(progress),
        }));
    let actual_address = listener
        .local_addr()
        .with_context(|| "read the bound API address")?;
    println!("Skilltree API listening on http://{actual_address}");
    axum::serve(listener, app)
        .await
        .with_context(|| "serve the Skilltree API")
}

#[tokio::main]
async fn main() -> ExitCode {
    if let Err(report) = run().await {
        eprintln!(
            "ERROR The Skilltree service could not run.\n{}",
            report.diagnostic()
        );
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{http::StatusCode, response::IntoResponse};

    fn definitions() -> PathBuf {
        FsPath::new(env!("CARGO_MANIFEST_DIR")).join("../skill-trees")
    }

    #[test]
    fn serves_drawing_from_the_filesystem() {
        let response = load_tree(&definitions(), "drawing");
        let Ok(tree) = response else {
            panic!("Drawing should load");
        };
        assert_eq!(tree.title, "Drawing");
        assert_eq!(
            tree.skills
                .iter()
                .map(|skill| skill.id.as_str())
                .collect::<Vec<_>>(),
            ["fundamentals", "observation"]
        );
        let drawing_basics = &tree.skills[0];
        assert_eq!(
            drawing_basics
                .children
                .iter()
                .map(|skill| skill.id.as_str())
                .collect::<Vec<_>>(),
            ["perspective", "shading"]
        );
        assert_eq!(
            drawing_basics.children[0].exercises[0].name,
            "Sketch a room in one-point perspective"
        );
    }

    #[test]
    fn rejects_unknown_trees_and_non_slug_paths() {
        for id in ["missing", "../drawing", "drawing/.."] {
            let response = load_tree(&definitions(), id);
            let error = response.err().expect("invalid tree ID should fail");
            assert_eq!(error.into_response().status(), StatusCode::NOT_FOUND);
        }
    }
}
