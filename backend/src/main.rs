mod events;
mod exercise_api;
mod http_error;
mod progress;
mod report;
mod skill_tree;
mod universes;

use std::{
    error::Error,
    io,
    net::SocketAddr,
    path::{Path as FsPath, PathBuf},
    process::ExitCode,
    sync::Arc,
};

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::{HeaderName, header::CACHE_CONTROL},
    middleware,
    routing::{get, post},
};
use events::LOCAL_USER;
use http_error::{ApiError, error_boundary};
use progress::TreeProgress;
use report::{Report, WithContext};
use skill_tree::{DefinitionDiagnostic, SkillTree, is_slug, load};
use universes::{UniverseQuery, Universes};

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
    universes: Universes,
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
    Query(universe): Query<UniverseQuery>,
) -> Result<Json<SkillTree>, ApiError> {
    tokio::task::spawn_blocking(move || {
        state.universes.resolve(&universe)?;
        load_tree(&state.root, &id).map(Json)
    })
    .await
    .with_context(|| "join the skill tree reader task")
    .map_err(ApiError::internal)?
}

async fn get_progress(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Query(universe): Query<UniverseQuery>,
) -> Result<([(HeaderName, &'static str); 1], Json<TreeProgress>), ApiError> {
    fn read_error(report: Report) -> ApiError {
        ApiError::internal_with_message(
            report,
            "We couldn’t load skill progress. Please try again.",
        )
    }

    tokio::task::spawn_blocking(move || {
        let store = state.universes.resolve(&universe)?;
        let tree = load_tree(&state.root, &id)?;
        let events = store
            .events
            .lock()
            .map_err(|_| read_error(Report::message("The event log lock was poisoned.")))?;
        let mut progress = store
            .progress
            .lock()
            .map_err(|_| read_error(Report::message("The progress database lock was poisoned.")))?;
        progress.catch_up(events.history()).map_err(read_error)?;
        let data = progress
            .tree_progress(LOCAL_USER, &id, &tree)
            .map_err(read_error)?;
        Ok(([(CACHE_CONTROL, "no-store")], Json(data)))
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
    let data_arg = PathBuf::from(args.next().unwrap_or_else(|| "data".into()));
    let (data, legacy) =
        if data_arg.is_file() || data_arg.extension().is_some_and(|ext| ext == "jsonl") {
            (data_arg.with_added_extension("data"), data_arg)
        } else {
            let legacy = data_arg.join("events.jsonl");
            (data_arg, legacy)
        };
    if args.next().is_some() {
        return Err(Report::message(
            "Usage: skilltree-backend [definitions-root] [listen-address] [data-root]",
        ));
    }

    let listener = tokio::net::TcpListener::bind(address)
        .await
        .with_context(|| format!("bind the Skilltree API to {address}"))?;
    let universes = Universes::open(&data, &legacy, &root)?;
    let app = Router::new()
        .route(
            "/api/universes",
            get(universes::list).post(universes::create),
        )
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
        .with_state(Arc::new(AppState { root, universes }));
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
            [
                "line-and-contour",
                "ellipses-and-axes",
                "perspective",
                "shading"
            ]
        );
        let perspective = drawing_basics
            .children
            .iter()
            .find(|skill| skill.id == "perspective")
            .unwrap();
        assert_eq!(
            perspective.exercises[0].name,
            "Sketch a room in one-point perspective"
        );

        let mut pending: Vec<_> = tree.skills.iter().collect();
        let mut skill_count = 0;
        while let Some(skill) = pending.pop() {
            assert!((3..=5).contains(&skill.exercises.len()), "{}", skill.id);
            assert!(
                skill
                    .exercises
                    .iter()
                    .all(|exercise| !exercise.description.is_empty() && exercise.link.is_some())
            );
            skill_count += 1;
            pending.extend(&skill.children);
        }
        assert!((20..=40).contains(&skill_count));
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
