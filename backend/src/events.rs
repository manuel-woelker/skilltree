use std::{
    collections::{HashMap, HashSet},
    fs::{self, File, OpenOptions},
    io::{self, BufRead, BufReader, Write},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::Path,
};

use serde::{Deserialize, Serialize};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use uuid::Uuid;

use crate::report::{Report, WithContext};

pub const LOCAL_USER: &str = "local";
const SCHEMA_VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EventKind {
    ExerciseStarted,
    ExerciseCompleted,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExerciseKey {
    pub tree_id: String,
    pub skill_id: String,
    pub exercise_id: String,
}

#[derive(Debug)]
pub struct Action {
    pub event_id: Uuid,
    pub attempt_id: Option<Uuid>,
    pub kind: EventKind,
    pub exercise: ExerciseKey,
}

impl Action {
    fn attempt(&self) -> Uuid {
        self.attempt_id.unwrap_or(self.event_id)
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Event {
    schema_version: u32,
    pub event_id: Uuid,
    pub attempt_id: Uuid,
    #[serde(rename = "type")]
    pub kind: EventKind,
    pub timestamp: String,
    pub user_id: String,
    #[serde(flatten)]
    pub exercise: ExerciseKey,
}

#[derive(Debug)]
pub enum RecordError {
    Conflict(&'static str),
    Storage(Report),
}

pub struct EventLog {
    file: File,
    history: Vec<Event>,
    event_positions: HashMap<Uuid, usize>,
    completed: HashSet<Uuid>,
    faulted: bool,
}

impl EventLog {
    pub fn open(path: &Path) -> Result<Self, Report> {
        if let Some(parent) = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
        {
            fs::create_dir_all(parent)
                .with_context(|| format!("create the event log directory {}", parent.display()))?;
        }
        match path.symlink_metadata() {
            Ok(metadata) if !metadata.is_file() || metadata.nlink() != 1 => {
                return Err(Report::message(
                    "Expected a regular event file without additional hard links.",
                ));
            }
            Err(error) if error.kind() != io::ErrorKind::NotFound => {
                return Err(error)
                    .with_context(|| format!("inspect the event log {}", path.display()));
            }
            _ => {}
        }
        let file = OpenOptions::new()
            .read(true)
            .append(true)
            .create(true)
            .mode(0o600)
            .open(path)
            .with_context(|| format!("open the event log {}", path.display()))?;
        file.try_lock()
            .with_context(|| format!("lock the event log {}", path.display()))?;

        let mut reader = BufReader::new(
            file.try_clone()
                .with_context(|| "open a reader for the locked event log")?,
        );
        let mut log = Self {
            file,
            history: Vec::new(),
            event_positions: HashMap::new(),
            completed: HashSet::new(),
            faulted: false,
        };
        let mut line = Vec::new();
        let mut number = 0;
        while reader
            .read_until(b'\n', &mut line)
            .with_context(|| "read the event log")?
            != 0
        {
            number += 1;
            if !line.ends_with(b"\n") {
                return Err(Report::message(format!(
                    "Incomplete event at {}:{number}",
                    path.display()
                )));
            }
            let event: Event = serde_json::from_slice(&line)
                .with_context(|| format!("decode event at {}:{number}", path.display()))?;
            if !log.valid_history_entry(&event) {
                return Err(Report::message(format!(
                    "Invalid or duplicate event at {}:{number}",
                    path.display()
                )));
            }
            log.index(event);
            line.clear();
        }
        drop(reader);
        let parent = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        File::open(parent)
            .and_then(|directory| directory.sync_all())
            .with_context(|| format!("sync the event log directory {}", parent.display()))?;
        Ok(log)
    }

    fn valid_history_entry(&self, event: &Event) -> bool {
        event.schema_version == SCHEMA_VERSION
            && event.user_id == LOCAL_USER
            && !self.event_positions.contains_key(&event.event_id)
            && if event.attempt_id == event.event_id {
                true
            } else {
                event.kind == EventKind::ExerciseCompleted
                    && self
                        .check_started_attempt(event.attempt_id, &event.exercise)
                        .is_ok()
            }
    }

    fn check_started_attempt(&self, id: Uuid, exercise: &ExerciseKey) -> Result<(), RecordError> {
        let start = self.event(id).filter(|event| {
            event.kind == EventKind::ExerciseStarted && &event.exercise == exercise
        });
        if start.is_none() {
            return Err(RecordError::Conflict(
                "This attempt was not started for this exercise.",
            ));
        }
        if self.completed.contains(&id) {
            return Err(RecordError::Conflict(
                "This attempt has already been completed.",
            ));
        }
        Ok(())
    }

    pub fn existing(&self, action: &Action) -> Result<Option<Event>, RecordError> {
        if self.faulted {
            return Err(RecordError::Storage(Report::message(
                "The event log needs to be reopened after a write failure.",
            )));
        }
        let Some(event) = self.event(action.event_id) else {
            return Ok(None);
        };
        if event.kind != action.kind
            || event.exercise != action.exercise
            || event.attempt_id != action.attempt()
        {
            return Err(RecordError::Conflict(
                "This event ID was already used for a different action.",
            ));
        }
        Ok(Some(event.clone()))
    }

    pub fn append(&mut self, action: Action) -> Result<(Event, bool), RecordError> {
        if let Some(event) = self.existing(&action)? {
            return Ok((event, false));
        }
        if let Some(attempt) = action.attempt_id {
            if action.kind != EventKind::ExerciseCompleted {
                return Err(RecordError::Conflict(
                    "Starting an exercise creates a new attempt.",
                ));
            }
            self.check_started_attempt(attempt, &action.exercise)?;
        }

        let timestamp = OffsetDateTime::now_utc()
            .format(&Rfc3339)
            .with_context(|| "format the server event timestamp")
            .map_err(RecordError::Storage)?;
        let event = Event {
            schema_version: SCHEMA_VERSION,
            event_id: action.event_id,
            attempt_id: action.attempt(),
            kind: action.kind,
            timestamp,
            user_id: LOCAL_USER.into(),
            exercise: action.exercise,
        };
        let mut bytes = serde_json::to_vec(&event)
            .with_context(|| "serialize the exercise event")
            .map_err(RecordError::Storage)?;
        bytes.push(b'\n');
        if let Err(report) = self
            .file
            .write_all(&bytes)
            .and_then(|()| self.file.sync_all())
            .with_context(|| "append and sync the exercise event")
        {
            self.faulted = true;
            return Err(RecordError::Storage(report));
        }
        self.index(event.clone());
        Ok((event, true))
    }

    pub fn history(&self) -> &[Event] {
        &self.history
    }

    fn event(&self, id: Uuid) -> Option<&Event> {
        self.event_positions
            .get(&id)
            .map(|&position| &self.history[position])
    }

    fn index(&mut self, event: Event) {
        if event.kind == EventKind::ExerciseCompleted {
            self.completed.insert(event.attempt_id);
        }
        self.event_positions
            .insert(event.event_id, self.history.len());
        self.history.push(event);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn action(event: u128, attempt: Option<u128>, kind: EventKind) -> Action {
        Action {
            event_id: Uuid::from_u128(event),
            attempt_id: attempt.map(Uuid::from_u128),
            kind,
            exercise: ExerciseKey {
                tree_id: "drawing".into(),
                skill_id: "fundamentals".into(),
                exercise_id: "draw-lines".into(),
            },
        }
    }

    #[test]
    fn replays_retries_and_keeps_distinct_attempts() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("events.jsonl");
        let timestamp;
        {
            let mut log = EventLog::open(&path).unwrap();
            let (start, created) = log
                .append(action(1, None, EventKind::ExerciseStarted))
                .unwrap();
            assert!(created);
            assert_eq!(start.attempt_id, start.event_id);
            let (finished, _) = log
                .append(action(2, Some(1), EventKind::ExerciseCompleted))
                .unwrap();
            timestamp = finished.timestamp;
            assert_eq!(finished.attempt_id, start.attempt_id);
            let (standalone, _) = log
                .append(action(3, None, EventKind::ExerciseCompleted))
                .unwrap();
            assert_eq!(standalone.attempt_id, standalone.event_id);
            assert!(EventLog::open(&path).is_err());
        }
        let mut log = EventLog::open(&path).unwrap();
        let (replayed, created) = log
            .append(action(2, Some(1), EventKind::ExerciseCompleted))
            .unwrap();
        assert!(!created);
        assert_eq!(replayed.timestamp, timestamp);
        assert!(matches!(
            log.append(action(4, Some(1), EventKind::ExerciseCompleted)),
            Err(RecordError::Conflict(_))
        ));
        assert!(matches!(
            log.append(action(3, None, EventKind::ExerciseStarted)),
            Err(RecordError::Conflict(_))
        ));
        log.append(action(4, None, EventKind::ExerciseCompleted))
            .unwrap();
        let jsonl = fs::read_to_string(path).unwrap();
        assert_eq!(jsonl.lines().count(), 4);
        for line in jsonl.lines() {
            let event: Event = serde_json::from_str(line).unwrap();
            assert!(event.timestamp.ends_with('Z'));
        }
    }

    #[test]
    fn rejects_an_incomplete_tail_without_modifying_it() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("events.jsonl");
        let partial = b"{\"schemaVersion\":1";
        fs::write(&path, partial).unwrap();
        assert!(EventLog::open(&path).is_err());
        assert_eq!(fs::read(path).unwrap(), partial);
    }
}
