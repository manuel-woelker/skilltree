use std::{
    collections::HashMap,
    fs::{self, OpenOptions},
    io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use axum::{Json, extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use tempfile::{NamedTempFile, TempDir};
use uuid::Uuid;

use crate::{
    AppState,
    events::{Action, EventKind, EventLog, ExerciseKey, RecordError},
    http_error::ApiError,
    progress::ProgressStore,
    report::{Report, WithContext},
    skill_tree,
};

pub struct Universe {
    pub events: Mutex<EventLog>,
    pub progress: Mutex<ProgressStore>,
}

impl Universe {
    fn open(directory: &Path) -> Result<Self, Report> {
        let path = directory.join("events.jsonl");
        let events = EventLog::open(&path)?;
        let mut progress = ProgressStore::open(&path.with_added_extension("progress.sqlite3"))?;
        progress.catch_up(events.history())?;
        Ok(Self {
            events: Mutex::new(events),
            progress: Mutex::new(progress),
        })
    }
}

pub struct Universes {
    root: PathBuf,
    stores: Mutex<HashMap<String, Arc<Universe>>>,
    _demo_session: TempDir,
}

#[derive(Default, Deserialize)]
pub struct UniverseQuery {
    universe: Option<String>,
}

impl UniverseQuery {
    pub fn id(&self) -> Result<&str, ApiError> {
        let id = self.universe.as_deref().unwrap_or("main");
        if normalize(id).as_deref() != Some(id) {
            return Err(ApiError::client(
                StatusCode::BAD_REQUEST,
                "The universe ID is invalid.",
            ));
        }
        Ok(id)
    }
}

fn normalize(name: &str) -> Option<String> {
    let name = name.trim();
    let (prefix, name) = name
        .strip_prefix('_')
        .map_or(("", name), |name| ("_", name));
    let parts: Vec<_> = name
        .split(|character: char| !character.is_ascii_alphanumeric())
        .filter(|part| !part.is_empty())
        .collect();
    if parts.is_empty() {
        return None;
    }
    let id = format!("{prefix}{}", parts.join("-").to_ascii_lowercase());
    (id.len() <= 64).then_some(id)
}

fn storage_error(report: Report) -> ApiError {
    ApiError::internal_with_message(
        report,
        "We couldn’t open universe storage. Please try again.",
    )
}

fn checked_directory(path: &Path) -> Result<(), Report> {
    match fs::create_dir(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
            if path
                .symlink_metadata()
                .with_context(|| format!("inspect {}", path.display()))?
                .is_dir()
            {
                Ok(())
            } else {
                Err(Report::message(format!(
                    "Expected a universe directory at {}",
                    path.display()
                )))
            }
        }
        Err(error) => Err(error).with_context(|| format!("create {}", path.display())),
    }
}

fn import_main(legacy: &Path, main: &Path) -> Result<(), Report> {
    let destination = main.join("events.jsonl");
    if destination.symlink_metadata().is_ok() {
        return Ok(());
    }
    let mut source = match OpenOptions::new().read(true).write(true).open(legacy) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        result => result.with_context(|| format!("open the legacy log {}", legacy.display()))?,
    };
    source
        .try_lock()
        .with_context(|| "lock the legacy event log for migration")?;
    let mut copy =
        NamedTempFile::new_in(main).with_context(|| "prepare a copy of the legacy event log")?;
    io::copy(&mut source, &mut copy).with_context(|| "copy the legacy event log")?;
    copy.as_file()
        .sync_all()
        .with_context(|| "sync the copied legacy event log")?;
    match copy.persist_noclobber(destination) {
        Err(error) if error.error.kind() == io::ErrorKind::AlreadyExists => Ok(()),
        result => result
            .with_context(|| "publish the main universe event log")
            .map(|_| ()),
    }
}

fn seed_demo(directory: &Path, definitions: &Path) -> Result<(), Report> {
    let drawing = definitions.join("drawing");
    if !drawing.join("drawing.skill-tree.md").is_file() {
        return Ok(());
    }
    let tree = match skill_tree::load(&drawing, "drawing") {
        Ok(tree) => tree,
        Err(report) => {
            eprintln!(
                "WARN Demo seed skipped because Drawing could not be loaded.\n{}",
                report.diagnostic()
            );
            return Ok(());
        }
    };
    let mut events = EventLog::open(&directory.join("events.jsonl"))?;
    for (skill, exercise, count) in [
        ("fundamentals", "draw-ten-straight-lines", 10),
        ("observation", "draw-an-object-from-life", 3),
    ] {
        if !tree.contains_exercise(skill, exercise) {
            continue;
        }
        for _ in 0..count {
            let action = Action {
                event_id: Uuid::new_v4(),
                attempt_id: None,
                kind: EventKind::ExerciseCompleted,
                exercise: ExerciseKey {
                    tree_id: "drawing".into(),
                    skill_id: skill.into(),
                    exercise_id: exercise.into(),
                },
            };
            events
                .append(action)
                .map_err(|error| match error {
                    RecordError::Storage(report) => report,
                    RecordError::Conflict(message) => Report::message(message),
                })
                .with_context(|| "seed demo exercise completions")?;
        }
    }
    Ok(())
}

impl Universes {
    pub fn open(data: &Path, legacy: &Path, definitions: &Path) -> Result<Self, Report> {
        fs::create_dir_all(data)
            .with_context(|| format!("create data directory {}", data.display()))?;
        let root = data.join("universes");
        checked_directory(&root)?;
        let main = root.join("main");
        let demo = root.join("demo");
        checked_directory(&main)?;
        checked_directory(&demo)?;
        import_main(legacy, &main)?;
        let demo_session = tempfile::Builder::new()
            .prefix("session-")
            .tempdir_in(&demo)
            .with_context(|| "create an isolated demo session")?;
        seed_demo(demo_session.path(), definitions)?;
        let stores = HashMap::from([
            ("main".into(), Arc::new(Universe::open(&main)?)),
            (
                "demo".into(),
                Arc::new(Universe::open(demo_session.path())?),
            ),
        ]);
        Ok(Self {
            root,
            stores: Mutex::new(stores),
            _demo_session: demo_session,
        })
    }

    pub fn resolve(&self, query: &UniverseQuery) -> Result<Arc<Universe>, ApiError> {
        let id = query.id()?;
        let mut stores = self.stores.lock().map_err(|_| {
            storage_error(Report::message("The universe registry lock was poisoned."))
        })?;
        if let Some(store) = stores.get(id) {
            return Ok(Arc::clone(store));
        }

        let directory = self.root.join(id);
        match directory.symlink_metadata() {
            Ok(metadata) if metadata.is_dir() => {}
            Err(error) if error.kind() != io::ErrorKind::NotFound => {
                return Err(storage_error(Report::from_source(error)));
            }
            _ => {
                return Err(ApiError::client(
                    StatusCode::NOT_FOUND,
                    "This universe doesn’t exist.",
                ));
            }
        }
        let store = Arc::new(Universe::open(&directory).map_err(storage_error)?);
        stores.insert(id.into(), Arc::clone(&store));
        Ok(store)
    }

    fn visible(&self) -> Result<Vec<String>, Report> {
        let mut ids = Vec::new();
        for entry in fs::read_dir(&self.root).with_context(|| "list universe directories")? {
            let entry = entry.with_context(|| "read a universe directory entry")?;
            if !entry
                .file_type()
                .with_context(|| "inspect a universe directory entry")?
                .is_dir()
            {
                continue;
            }
            if let Ok(id) = entry.file_name().into_string()
                && !id.starts_with('_')
                && normalize(&id).as_deref() == Some(id.as_str())
            {
                ids.push(id);
            }
        }
        ids.sort();
        Ok(ids)
    }

    fn create(&self, name: &str) -> Result<String, ApiError> {
        let id = normalize(name).ok_or_else(|| {
            ApiError::client(
                StatusCode::BAD_REQUEST,
                "Enter a universe name that yields 1 to 64 ID characters.",
            )
        })?;
        let directory = self.root.join(&id);
        match fs::create_dir(&directory) {
            Ok(()) => Ok(id),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => Err(ApiError::client(
                StatusCode::CONFLICT,
                "A universe with that name already exists.",
            )),
            Err(error) => Err(storage_error(Report::from_source(error))),
        }
    }
}

#[derive(Deserialize)]
pub struct NewUniverse {
    name: String,
}

#[derive(Serialize)]
pub struct CreatedUniverse {
    id: String,
}

pub async fn list(State(state): State<Arc<AppState>>) -> Result<Json<Vec<String>>, ApiError> {
    tokio::task::spawn_blocking(move || state.universes.visible().map(Json).map_err(storage_error))
        .await
        .with_context(|| "join the universe listing task")
        .map_err(storage_error)?
}

pub async fn create(
    State(state): State<Arc<AppState>>,
    Json(request): Json<NewUniverse>,
) -> Result<(StatusCode, Json<CreatedUniverse>), ApiError> {
    tokio::task::spawn_blocking(move || {
        let id = state.universes.create(&request.name)?;
        Ok((StatusCode::CREATED, Json(CreatedUniverse { id })))
    })
    .await
    .with_context(|| "join the universe creation task")
    .map_err(storage_error)?
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::events::LOCAL_USER;
    use axum::response::IntoResponse;

    fn query(id: &str) -> UniverseQuery {
        UniverseQuery {
            universe: Some(id.into()),
        }
    }

    fn resolve(universes: &Universes, id: &str) -> Arc<Universe> {
        universes
            .resolve(&query(id))
            .ok()
            .expect("universe should resolve")
    }

    fn append(store: &Universe, id: Uuid) {
        store
            .events
            .lock()
            .unwrap()
            .append(Action {
                event_id: id,
                attempt_id: None,
                kind: EventKind::ExerciseCompleted,
                exercise: ExerciseKey {
                    tree_id: "drawing".into(),
                    skill_id: "fundamentals".into(),
                    exercise_id: "draw-ten-straight-lines".into(),
                },
            })
            .unwrap();
    }

    #[test]
    fn imports_main_and_persists_only_durable_universe_changes() {
        let data = tempfile::tempdir().unwrap();
        let data = data.path();
        let legacy = data.join("events.jsonl");
        let definitions = Path::new(env!("CARGO_MANIFEST_DIR")).join("../skill-trees");
        let shared_id = Uuid::new_v4();
        {
            let legacy_store = Universe::open(data).unwrap();
            append(&legacy_store, shared_id);
        }
        let old_log = fs::read(&legacy).unwrap();
        {
            let universes = Universes::open(data, &legacy, &definitions).unwrap();
            let main = resolve(&universes, "main");
            assert_eq!(main.events.lock().unwrap().history().len(), 1);
            assert_eq!(
                universes.create("Sketch Practice").ok().as_deref(),
                Some("sketch-practice")
            );
            assert_eq!(universes.create("_Smoke").ok().as_deref(), Some("_smoke"));
            assert_eq!(
                universes.visible().unwrap(),
                ["demo", "main", "sketch-practice"]
            );
            let collision = universes
                .create(" sketch / practice ")
                .err()
                .unwrap()
                .into_response();
            assert_eq!(collision.status(), StatusCode::CONFLICT);
            let extra = resolve(&universes, "sketch-practice");
            let test = resolve(&universes, "_smoke");
            append(&extra, shared_id);
            assert_eq!(test.events.lock().unwrap().history().len(), 0);
            let demo = resolve(&universes, "demo");
            assert_eq!(demo.events.lock().unwrap().history().len(), 13);
            append(&demo, shared_id);
            let invalid = universes
                .resolve(&query("../main"))
                .err()
                .unwrap()
                .into_response();
            assert_eq!(invalid.status(), StatusCode::BAD_REQUEST);
        }

        let universes = Universes::open(data, &legacy, &definitions).unwrap();
        assert_eq!(
            resolve(&universes, "main")
                .events
                .lock()
                .unwrap()
                .history()
                .len(),
            1
        );
        assert_eq!(
            resolve(&universes, "demo")
                .events
                .lock()
                .unwrap()
                .history()
                .len(),
            13
        );
        let extra = resolve(&universes, "sketch-practice");
        let tree = skill_tree::load(&definitions.join("drawing"), "drawing").unwrap();
        let value = serde_json::to_value(
            extra
                .progress
                .lock()
                .unwrap()
                .tree_progress(LOCAL_USER, "drawing", &tree)
                .unwrap(),
        )
        .unwrap();
        assert_eq!(value["skills"][0]["xp"], 10);
        assert_eq!(fs::read(&legacy).unwrap(), old_log);
    }
}
