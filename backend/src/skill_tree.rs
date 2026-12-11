use std::{
    collections::{HashMap, HashSet},
    fmt, fs,
    path::Path,
};

use serde::Serialize;

use crate::report::{Report, WithContext};

#[derive(Debug, Serialize)]
pub struct SkillTree {
    pub title: String,
    pub description: String,
    pub skills: Vec<Skill>,
}

#[derive(Debug, Serialize)]
pub struct Skill {
    pub id: String,
    pub name: String,
    pub description: String,
    pub exercises: Vec<String>,
    pub children: Vec<Skill>,
}

pub fn is_slug(value: &str) -> bool {
    value.split('-').all(|segment| {
        !segment.is_empty()
            && segment
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
    })
}

/// A syntax or hierarchy error with an optional, safe authoring location.
#[derive(Debug)]
pub struct DefinitionDiagnostic {
    detail: String,
    location: Option<String>,
}

impl DefinitionDiagnostic {
    pub fn location(&self) -> Option<&str> {
        self.location.as_deref()
    }
}

impl fmt::Display for DefinitionDiagnostic {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(&self.detail)
    }
}

impl std::error::Error for DefinitionDiagnostic {}

struct Document<'a> {
    path: &'a Path,
    lines: Vec<&'a str>,
}

impl<'a> Document<'a> {
    fn new(path: &'a Path, markdown: &'a str) -> Self {
        Self {
            path,
            lines: markdown
                .trim_start_matches('\u{feff}')
                .lines()
                .map(str::trim_end)
                .collect(),
        }
    }

    fn error(&self, index: usize, message: impl fmt::Display) -> Report {
        let line = index + 1;
        let location = self
            .path
            .file_name()
            .and_then(|name| name.to_str())
            .filter(|name| {
                name.bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || b"-_.".contains(&byte))
            })
            .map(|name| format!("{name}:{line}"));
        Report::from_source(DefinitionDiagnostic {
            detail: format!("{}:{line}: {message}", self.path.display()),
            location,
        })
    }

    fn front_matter_end(&self) -> Result<usize, Report> {
        if self.lines.first() == Some(&"---")
            && let Some(index) = self.lines.iter().skip(1).position(|line| *line == "---")
        {
            return Ok(index + 1);
        }
        Err(self.error(0, "Expected YAML front matter between --- lines."))
    }

    fn metadata(&self, end: usize) -> impl Iterator<Item = (usize, &'a str)> + '_ {
        self.lines
            .iter()
            .copied()
            .enumerate()
            .take(end)
            .skip(1)
            .filter(|(_, line)| !line.is_empty() && !line.trim_start().starts_with('#'))
    }

    fn heading(&self, start: usize) -> Result<(usize, &'a str), Report> {
        let (index, line) = self
            .lines
            .iter()
            .copied()
            .enumerate()
            .skip(start)
            .find(|(_, line)| !line.is_empty())
            .unwrap_or((start, ""));
        let title = after_marker(line, '#')
            .filter(|title| !title.is_empty())
            .ok_or_else(|| self.error(index, "Expected a # title."))?;
        Ok((index, title))
    }
}

fn after_marker(line: &str, marker: char) -> Option<&str> {
    let rest = line.strip_prefix(marker)?;
    (rest.is_empty() || rest.starts_with([' ', '\t'])).then(|| rest.trim_start())
}

fn parse_skill(document: &Document<'_>) -> Result<(usize, Skill), Report> {
    let end = document.front_matter_end()?;
    let mut metadata = document.metadata(end);
    let (id_index, id_line) = metadata
        .next()
        .ok_or_else(|| document.error(0, "Skill front matter requires an id."))?;
    let id = id_line
        .strip_prefix("id: ")
        .map(|id| id.trim_start_matches(' '))
        .filter(|id| is_slug(id))
        .ok_or_else(|| {
            document.error(id_index, "Expected a single id key with a lowercase slug.")
        })?;
    if let Some((index, _)) = metadata.next() {
        return Err(document.error(index, "Expected a single id key with a lowercase slug."));
    }

    let (heading, name) = document.heading(end + 1)?;
    let body = &document.lines[heading + 1..];
    let split = body
        .iter()
        .position(|line| after_marker(line, '-').is_some())
        .unwrap_or(body.len());
    let mut exercises = Vec::new();
    for (offset, line) in body.iter().enumerate().skip(split) {
        if !line.is_empty() {
            let exercise = after_marker(line, '-')
                .filter(|text| !text.is_empty())
                .ok_or_else(|| {
                    document.error(heading + 1 + offset, "Expected an exercise bullet.")
                })?;
            exercises.push(exercise.to_owned());
        }
    }

    Ok((
        id_index,
        Skill {
            id: id.into(),
            name: name.into(),
            description: body[..split].join("\n").trim().into(),
            exercises,
            children: Vec::new(),
        },
    ))
}

fn finish_branch(path: &mut Vec<Skill>, roots: &mut Vec<Skill>) {
    if let Some(skill) = path.pop() {
        match path.last_mut() {
            Some(parent) => parent.children.push(skill),
            None => roots.push(skill),
        }
    }
}

fn place_skills<'a>(
    overview: &Document<'_>,
    entries: impl Iterator<Item = (usize, &'a str)>,
    mut definitions: HashMap<String, Skill>,
    order: Vec<String>,
) -> Result<Vec<Skill>, Report> {
    let mut roots = Vec::new();
    let mut path = Vec::new();
    let mut placed = HashSet::new();
    for (index, text) in entries {
        let key = text.trim_start_matches(' ');
        let indent = text.len() - key.len();
        let depth = indent / 2;
        let id = key
            .strip_suffix(':')
            .filter(|id| is_slug(id))
            .filter(|_| indent.is_multiple_of(2) && depth > 0 && depth <= path.len() + 1)
            .ok_or_else(|| {
                overview.error(
                    index,
                    "Expected a skill ID followed by a colon, indented two spaces per level.",
                )
            })?;

        if !placed.insert(id) {
            return Err(overview.error(
                index,
                format!("Skill ID \"{id}\" appears more than once in the hierarchy."),
            ));
        }
        let skill = definitions
            .remove(id)
            .ok_or_else(|| overview.error(index, format!("Unknown skill ID \"{id}\".")))?;
        while path.len() >= depth {
            finish_branch(&mut path, &mut roots);
        }
        path.push(skill);
    }

    while !path.is_empty() {
        finish_branch(&mut path, &mut roots);
    }
    roots.extend(order.iter().filter_map(|id| definitions.remove(id)));
    Ok(roots)
}

fn read_markdown(path: &Path) -> Result<String, Report> {
    let metadata = path
        .symlink_metadata()
        .with_context(|| format!("inspect Markdown file {}", path.display()))?;
    if !metadata.is_file() {
        return Err(Report::message(format!(
            "{}: Expected a regular Markdown file.",
            path.display()
        )));
    }
    fs::read_to_string(path).with_context(|| format!("read Markdown file {}", path.display()))
}

pub fn load(directory: &Path, id: &str) -> Result<SkillTree, Report> {
    let overview_path = directory.join(format!("{id}.skill-tree.md"));
    let markdown = read_markdown(&overview_path)?;
    let overview = Document::new(&overview_path, &markdown);
    let end = if overview.lines.first() == Some(&"---") {
        overview.front_matter_end()?
    } else {
        0
    };
    let mut entries = overview.metadata(end);
    if end > 0 {
        let key = entries.next();
        if !matches!(key, Some((_, "skills:"))) {
            return Err(overview.error(
                key.map_or(1, |(index, _)| index),
                "Expected a skills mapping.",
            ));
        }
    }
    let (heading, title) = overview.heading(if end == 0 { 0 } else { end + 1 })?;
    let description = overview.lines[heading + 1..]
        .iter()
        .map(|line| line.trim())
        .collect::<Vec<_>>()
        .join("\n");
    if description.trim().is_empty() {
        return Err(overview.error(heading, "Add a description below the tree title."));
    }

    let listing = fs::read_dir(directory)
        .with_context(|| format!("list skill files in {}", directory.display()))?;
    let mut files = Vec::new();
    for entry in listing {
        let entry =
            entry.with_context(|| format!("read a directory entry in {}", directory.display()))?;
        if entry.file_name().to_string_lossy().ends_with(".skill.md") {
            files.push(entry.path());
        }
    }
    files.sort();
    if files.is_empty() {
        return Err(overview.error(
            heading,
            "The tree must contain at least one .skill.md file.",
        ));
    }

    let mut definitions = HashMap::new();
    let mut order = Vec::new();
    for path in files {
        let markdown = read_markdown(&path)?;
        let document = Document::new(&path, &markdown);
        let (index, skill) = parse_skill(&document)?;
        let id = skill.id.clone();
        if definitions.insert(id.clone(), skill).is_some() {
            return Err(document.error(index, format!("Duplicate skill ID \"{id}\".")));
        }
        order.push(id);
    }

    Ok(SkillTree {
        title: title.into(),
        description: description.trim().into(),
        skills: place_skills(&overview, entries, definitions, order)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(path: &str, text: &str) -> Skill {
        parse_skill(&Document::new(Path::new(path), text))
            .unwrap()
            .1
    }

    #[test]
    fn keeps_descriptions_and_exercises_separate() {
        let skill = fixture(
            "example.skill.md",
            "\u{feff}---\r\nid: example\r\n---\r\n# Example\r\n\r\nPractice depth.\r\n\r\n- Sketch a room",
        );
        assert_eq!(skill.id, "example");
        assert_eq!(skill.description, "Practice depth.");
        assert_eq!(skill.exercises, ["Sketch a room"]);
    }

    #[test]
    fn rejects_unknown_repeated_and_misindented_hierarchy_entries() {
        for (markdown, line, expected) in [
            ("---\nskills:\n  missing:\n---", 3, "Unknown skill ID"),
            (
                "---\nskills:\n  sample:\n    sample:\n---",
                4,
                "appears more than once",
            ),
            (
                "---\nskills:\n    sample:\n---",
                3,
                "indented two spaces per level",
            ),
        ] {
            let overview = Document::new(Path::new("example.skill-tree.md"), markdown);
            let end = overview.front_matter_end().unwrap();
            let skill = fixture("sample.skill.md", "---\nid: sample\n---\n# Sample");
            let report = place_skills(
                &overview,
                overview.metadata(end).skip(1),
                HashMap::from([(skill.id.clone(), skill)]),
                vec!["sample".into()],
            )
            .unwrap_err();
            let error = report.to_string();
            assert!(error.starts_with(&format!("example.skill-tree.md:{line}:")));
            assert!(error.contains(expected), "{error}");
        }
    }
}
