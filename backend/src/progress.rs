use std::{
    collections::HashMap,
    fs::OpenOptions,
    io,
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::Path,
};

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

use crate::{
    events::{Event, EventKind},
    report::{Report, WithContext},
    skill_tree::SkillTree,
};

const PROJECTION_VERSION: u32 = 1;
const XP_PER_COMPLETION: i64 = 10;
const XP_PER_LEVEL: i64 = 100;

pub struct ProgressStore {
    connection: Connection,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TreeProgress {
    xp_per_level: i64,
    skills: Vec<SkillProgress>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
struct SkillProgress {
    skill_id: String,
    xp: i64,
    level: i64,
    completions: i64,
    xp_to_next_level: i64,
}

impl SkillProgress {
    fn new(skill_id: String, completions: i64) -> Self {
        let xp = completions.saturating_mul(XP_PER_COMPLETION);
        Self {
            skill_id,
            xp,
            level: 1 + xp / XP_PER_LEVEL,
            completions,
            xp_to_next_level: XP_PER_LEVEL - xp % XP_PER_LEVEL,
        }
    }
}

impl TreeProgress {
    pub fn for_tree(tree: &SkillTree, mut counts: HashMap<String, i64>) -> Self {
        let mut skills = Vec::new();
        let mut pending: Vec<_> = tree.skills.iter().rev().collect();
        while let Some(skill) = pending.pop() {
            let count = counts.remove(&skill.id).unwrap_or_default();
            skills.push(SkillProgress::new(skill.id.clone(), count));
            pending.extend(skill.children.iter().rev());
        }
        Self {
            xp_per_level: XP_PER_LEVEL,
            skills,
        }
    }
}

impl ProgressStore {
    pub fn open(path: &Path) -> Result<Self, Report> {
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(path)
        {
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                let metadata = path
                    .symlink_metadata()
                    .with_context(|| format!("inspect the progress database {}", path.display()))?;
                if !metadata.is_file() || metadata.nlink() != 1 {
                    return Err(Report::message(
                        "Expected a regular SQLite progress file without additional hard links.",
                    ));
                }
            }
            result => {
                result
                    .with_context(|| format!("create the progress database {}", path.display()))?;
            }
        }
        let connection = Connection::open(path)
            .with_context(|| format!("open the progress database {}", path.display()))?;
        connection
            .execute_batch(
                "CREATE TABLE IF NOT EXISTS skill_progress (
                user_id TEXT NOT NULL,
                tree_id TEXT NOT NULL,
                skill_id TEXT NOT NULL,
                completions INTEGER NOT NULL CHECK (completions >= 0),
                PRIMARY KEY (user_id, tree_id, skill_id)
            ) WITHOUT ROWID;
            CREATE TABLE IF NOT EXISTS projection_checkpoint (
                singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
                version INTEGER NOT NULL,
                position INTEGER NOT NULL CHECK (position >= 0),
                last_event_id TEXT
            );",
            )
            .with_context(|| "initialize the SQLite progress schema")?;
        Ok(Self { connection })
    }

    pub fn catch_up(&mut self, history: &[Event]) -> Result<(), Report> {
        self.apply_events(history)
            .with_context(|| "project exercise events into SQLite")
    }

    fn apply_events(&mut self, history: &[Event]) -> rusqlite::Result<()> {
        let transaction = self.connection.transaction()?;
        let checkpoint = transaction.query_row(
            "SELECT version, position, last_event_id FROM projection_checkpoint WHERE singleton = 1",
            [],
            |row| Ok((row.get::<_, u32>(0)?, row.get::<_, i64>(1)?, row.get::<_, Option<String>>(2)?)),
        ).optional()?;
        let valid_position = checkpoint.and_then(|(version, position, last_id)| {
            let position = usize::try_from(position).ok()?;
            if version != PROJECTION_VERSION || position > history.len() {
                return None;
            }
            let expected_id = history
                .get(..position)?
                .last()
                .map(|event| event.event_id.to_string());
            (last_id == expected_id).then_some(position)
        });

        if valid_position == Some(history.len()) {
            return Ok(());
        }
        if valid_position.is_none() {
            transaction.execute("DELETE FROM skill_progress", [])?;
        }

        {
            let mut upsert = transaction.prepare_cached(
                "INSERT INTO skill_progress (user_id, tree_id, skill_id, completions)
                 VALUES (?1, ?2, ?3, 1)
                 ON CONFLICT (user_id, tree_id, skill_id)
                 DO UPDATE SET completions = completions + 1",
            )?;
            for event in &history[valid_position.unwrap_or(0)..] {
                if event.kind == EventKind::ExerciseCompleted {
                    upsert.execute(params![
                        event.user_id,
                        event.exercise.tree_id,
                        event.exercise.skill_id
                    ])?;
                }
            }
        }

        let last_event_id = history.last().map(|event| event.event_id.to_string());
        transaction.execute(
            "INSERT INTO projection_checkpoint (singleton, version, position, last_event_id)
             VALUES (1, ?1, ?2, ?3)
             ON CONFLICT (singleton) DO UPDATE SET
                 version = excluded.version,
                 position = excluded.position,
                 last_event_id = excluded.last_event_id",
            params![PROJECTION_VERSION, history.len() as i64, last_event_id],
        )?;
        transaction.commit()
    }

    pub fn counts(&self, user: &str, tree: &str) -> Result<HashMap<String, i64>, Report> {
        self.read_counts(user, tree)
            .with_context(|| format!("read progress for tree {tree}"))
    }

    fn read_counts(&self, user: &str, tree: &str) -> rusqlite::Result<HashMap<String, i64>> {
        let mut query = self.connection.prepare_cached(
            "SELECT skill_id, completions FROM skill_progress WHERE user_id = ?1 AND tree_id = ?2",
        )?;
        query
            .query_map(params![user, tree], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::events::{Action, EventLog, ExerciseKey, LOCAL_USER};
    use uuid::Uuid;

    fn action(event_id: u128, kind: EventKind, skill: &str) -> Action {
        Action {
            event_id: Uuid::from_u128(event_id),
            attempt_id: None,
            kind,
            exercise: ExerciseKey {
                tree_id: "drawing".into(),
                skill_id: skill.into(),
                exercise_id: "exercise".into(),
            },
        }
    }

    #[test]
    fn replays_only_new_completions_and_rebuilds_the_same_totals() {
        let directory = tempfile::tempdir().unwrap();
        let event_path = directory.path().join("events.jsonl");
        let index = directory.path().join("progress.sqlite3");
        let mut events = EventLog::open(&event_path).unwrap();
        events
            .append(action(1, EventKind::ExerciseStarted, "fundamentals"))
            .unwrap();
        for id in 2..=10 {
            events
                .append(action(id, EventKind::ExerciseCompleted, "fundamentals"))
                .unwrap();
        }

        {
            let mut store = ProgressStore::open(&index).unwrap();
            store.catch_up(events.history()).unwrap();
            let counts = store.counts(LOCAL_USER, "drawing").unwrap();
            assert_eq!(counts, HashMap::from([("fundamentals".into(), 9)]));
            let skill = SkillProgress::new("fundamentals".into(), counts["fundamentals"]);
            assert_eq!((skill.xp, skill.level, skill.xp_to_next_level), (90, 1, 10));
        }

        let completion = || action(11, EventKind::ExerciseCompleted, "fundamentals");
        events.append(completion()).unwrap();
        assert!(!events.append(completion()).unwrap().1);
        events
            .append(action(12, EventKind::ExerciseCompleted, "observation"))
            .unwrap();

        let expected = HashMap::from([("fundamentals".into(), 10), ("observation".into(), 1)]);
        {
            let mut store = ProgressStore::open(&index).unwrap();
            store.catch_up(events.history()).unwrap();
            store.catch_up(events.history()).unwrap();
            assert_eq!(store.counts(LOCAL_USER, "drawing").unwrap(), expected);
            let skill = SkillProgress::new("fundamentals".into(), expected["fundamentals"]);
            assert_eq!(
                (skill.xp, skill.level, skill.xp_to_next_level),
                (100, 2, 100)
            );
            assert!(store.counts("another-user", "drawing").unwrap().is_empty());
            assert!(store.counts(LOCAL_USER, "other-tree").unwrap().is_empty());
        }

        drop(events);
        std::fs::remove_file(&index).unwrap();
        let restored = EventLog::open(&event_path).unwrap();
        let mut store = ProgressStore::open(&index).unwrap();
        store.catch_up(restored.history()).unwrap();
        assert_eq!(store.counts(LOCAL_USER, "drawing").unwrap(), expected);
    }

    #[test]
    fn rolls_back_progress_and_checkpoint_when_projection_fails() {
        let directory = tempfile::tempdir().unwrap();
        let event_path = directory.path().join("events.jsonl");
        let mut events = EventLog::open(&event_path).unwrap();
        let mut store = ProgressStore::open(&directory.path().join("progress.sqlite3")).unwrap();
        events
            .append(action(1, EventKind::ExerciseCompleted, "fundamentals"))
            .unwrap();
        store.catch_up(events.history()).unwrap();

        events
            .append(action(2, EventKind::ExerciseCompleted, "fundamentals"))
            .unwrap();
        events
            .append(action(3, EventKind::ExerciseCompleted, "observation"))
            .unwrap();
        store
            .connection
            .execute_batch(
                "CREATE TRIGGER reject_progress
             BEFORE INSERT ON skill_progress WHEN NEW.skill_id = 'observation'
             BEGIN SELECT RAISE(ABORT, 'test projection failure'); END;",
            )
            .unwrap();
        assert!(store.catch_up(events.history()).is_err());
        assert_eq!(
            store.counts(LOCAL_USER, "drawing").unwrap(),
            HashMap::from([("fundamentals".into(), 1)])
        );

        store
            .connection
            .execute("DROP TRIGGER reject_progress", [])
            .unwrap();
        store.catch_up(events.history()).unwrap();
        assert_eq!(
            store.counts(LOCAL_USER, "drawing").unwrap(),
            HashMap::from([("fundamentals".into(), 2), ("observation".into(), 1)])
        );
    }
}
