mod http_error;
mod report;
mod skill_tree;

use std::{error::Error, io, net::SocketAddr, path::PathBuf, process::ExitCode, sync::Arc};

use axum::{
    Json, Router,
    extract::{Path, State},
    middleware,
    routing::get,
};
use http_error::{ApiError, error_boundary};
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

async fn get_tree(
    State(root): State<Arc<PathBuf>>,
    Path(id): Path<String>,
) -> Result<Json<SkillTree>, ApiError> {
    if !is_slug(&id) {
        return Err(ApiError::not_found());
    }

    tokio::task::spawn_blocking(move || {
        let directory = root.join(&id);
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

        load(&directory, &id)
            .with_context(|| format!("load skill tree {id}"))
            .map(Json)
            .map_err(tree_load_error)
    })
    .await
    .with_context(|| "join the skill tree reader task")
    .map_err(ApiError::internal)?
}

async fn run() -> Result<(), Report> {
    let mut args = std::env::args().skip(1);
    let root = PathBuf::from(args.next().unwrap_or_else(|| "skill-trees".into()));
    let address: SocketAddr = args
        .next()
        .unwrap_or_else(|| "127.0.0.1:3000".into())
        .parse()
        .with_context(|| "parse the API listen address")?;
    if args.next().is_some() {
        return Err(Report::message(
            "Usage: skilltree-backend [definitions-root] [listen-address]",
        ));
    }

    let app = Router::new()
        .route("/api/skill-trees/{id}", get(get_tree))
        .layer(middleware::from_fn(error_boundary))
        .with_state(Arc::new(root));
    let listener = tokio::net::TcpListener::bind(address)
        .await
        .with_context(|| format!("bind the Skilltree API to {address}"))?;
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
    use std::path::Path as FsPath;

    fn definitions() -> State<Arc<PathBuf>> {
        State(Arc::new(
            FsPath::new(env!("CARGO_MANIFEST_DIR")).join("../skill-trees"),
        ))
    }

    #[tokio::test]
    async fn serves_drawing_from_the_filesystem() {
        let response = get_tree(definitions(), Path("drawing".into())).await;
        let Ok(Json(tree)) = response else {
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
            drawing_basics.children[0].exercises,
            ["Sketch a room in one-point perspective"]
        );
    }

    #[tokio::test]
    async fn rejects_unknown_trees_and_non_slug_paths() {
        for id in ["missing", "../drawing", "drawing/.."] {
            let response = get_tree(definitions(), Path(id.into())).await;
            let error = response.err().expect("invalid tree ID should fail");
            assert_eq!(error.into_response().status(), StatusCode::NOT_FOUND);
        }
    }
}
