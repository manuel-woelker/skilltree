mod skill_tree;

use std::{io, net::SocketAddr, path::PathBuf, sync::Arc};

use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::get,
};
use serde::Serialize;
use skill_tree::{SkillTree, is_slug, load};

#[derive(Serialize)]
struct ErrorBody {
    error: String,
}

type ApiError = (StatusCode, Json<ErrorBody>);

fn error(status: StatusCode, message: impl Into<String>) -> ApiError {
    (
        status,
        Json(ErrorBody {
            error: message.into(),
        }),
    )
}

async fn get_tree(
    State(root): State<Arc<PathBuf>>,
    Path(id): Path<String>,
) -> Result<Json<SkillTree>, ApiError> {
    if !is_slug(&id) {
        return Err(error(StatusCode::NOT_FOUND, "Unknown skill tree."));
    }

    tokio::task::spawn_blocking(move || {
        let directory = root.join(&id);
        match directory.symlink_metadata() {
            Ok(metadata) if metadata.is_dir() => {}
            Ok(_) => return Err(error(StatusCode::NOT_FOUND, "Unknown skill tree.")),
            Err(source) if source.kind() == io::ErrorKind::NotFound => {
                return Err(error(StatusCode::NOT_FOUND, "Unknown skill tree."));
            }
            Err(source) => {
                return Err(error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    format!("{}: {source}", directory.display()),
                ));
            }
        }

        load(&directory, &id)
            .map(Json)
            .map_err(|message| error(StatusCode::INTERNAL_SERVER_ERROR, message))
    })
    .await
    .map_err(|source| {
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Could not read the skill tree: {source}"),
        )
    })?
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let root = PathBuf::from(args.next().unwrap_or_else(|| "skill-trees".into()));
    let address: SocketAddr = args
        .next()
        .unwrap_or_else(|| "127.0.0.1:3000".into())
        .parse()?;
    if args.next().is_some() {
        return Err("Usage: skilltree-backend [definitions-root] [listen-address]".into());
    }

    let app = Router::new()
        .route("/api/skill-trees/{id}", get(get_tree))
        .with_state(Arc::new(root));
    let listener = tokio::net::TcpListener::bind(address).await?;
    println!(
        "Skilltree API listening on http://{}",
        listener.local_addr()?
    );
    axum::serve(listener, app).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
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
            assert!(matches!(response, Err((StatusCode::NOT_FOUND, _))));
        }
    }
}
