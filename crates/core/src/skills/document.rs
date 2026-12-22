//! A skill as a file: the open `SKILL.md` format, a header with `name` and `description`, then the instructions.

use std::path::{Path, PathBuf};

use super::Skill;
use crate::{Result, collapse_spaces};

/// The document's name inside a skill's folder.
const DOCUMENT_NAME: &str = "SKILL.md";
/// The folders the format gives a skill's other files.
const SCRIPTS: &str = "scripts";
const FILE_FOLDERS: [&str; 2] = ["references", "assets"];
/// Largest document read, in bytes.
const MAX_DOCUMENT_BYTES: u64 = 1_000_000;

/// A skill read from a file, before it is saved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillDocument {
    pub name: String,
    pub description: String,
    pub body: String,
    /// Its header's other fields as written.
    pub meta: Option<String>,
}

/// A chosen skill file or folder: its document, and how many files beside it are left out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillFile {
    pub document: SkillDocument,
    pub scripts: usize,
    pub files: usize,
}

/// Reads a skill file, or the `SKILL.md` of a skill's folder; None: it isn't one.
pub fn read_skill_file(path: &Path) -> Result<Option<SkillFile>> {
    let file = if path.is_dir() {
        path.join(DOCUMENT_NAME)
    } else {
        path.to_owned()
    };
    if !file.is_file() || file.metadata()?.len() > MAX_DOCUMENT_BYTES {
        return Ok(None);
    }
    let Ok(text) = String::from_utf8(std::fs::read(&file)?) else {
        return Ok(None);
    };
    let Some(document) = parse_document(&text) else {
        return Ok(None);
    };
    // Only a file named SKILL.md has a folder of its own; any other stands alone.
    let is_named = file
        .file_name()
        .is_some_and(|name| name.eq_ignore_ascii_case(DOCUMENT_NAME));
    let folder = file.parent().filter(|_| is_named);
    let (scripts, files) = folder.map_or((0, 0), |folder| count_left_out(folder, &document.body));
    Ok(Some(SkillFile {
        document,
        scripts,
        files,
    }))
}

/// The scripts and other files in a skill's folder; one beside the document counts when the instructions name it.
fn count_left_out(folder: &Path, body: &str) -> (usize, usize) {
    let named = list_files(folder)
        .iter()
        .filter_map(|file| file.file_name()?.to_str())
        .filter(|name| !name.eq_ignore_ascii_case(DOCUMENT_NAME) && body.contains(name))
        .count();
    let kept: usize = FILE_FOLDERS
        .iter()
        .map(|name| list_files(&folder.join(name)).len())
        .sum();
    (list_files(&folder.join(SCRIPTS)).len(), named + kept)
}

/// The files directly in `folder`, hidden ones aside; none when it isn't there.
fn list_files(folder: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_file())
        .filter(|path| {
            path.file_name()
                .is_some_and(|name| !name.to_string_lossy().starts_with('.'))
        })
        .collect()
}

/// Reads a document's header and instructions; None without a header that names it.
pub fn parse_document(text: &str) -> Option<SkillDocument> {
    let text = text.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let rest = text.trim_start().strip_prefix("---\n")?;
    let (header, body) = split_header(rest)?;
    let mut name = None;
    let mut description = String::new();
    let mut others = Vec::new();
    for field in split_fields(header) {
        match field.split_once(':') {
            Some(("name", value)) => name = Some(read_value(value)),
            Some(("description", value)) => description = read_value(value),
            _ => others.push(field.trim_end()),
        }
    }
    let meta = others.join("\n");
    Some(SkillDocument {
        name: make_title(&name.filter(|name| !name.is_empty())?),
        description,
        body: body.trim().to_owned(),
        meta: (!meta.trim().is_empty()).then_some(meta),
    })
}

/// The header's text and what follows its closing line.
fn split_header(rest: &str) -> Option<(&str, &str)> {
    let mut start = 0;
    for line in rest.split_inclusive('\n') {
        if line.trim_end() == "---" {
            return Some((&rest[..start], &rest[start + line.len()..]));
        }
        start += line.len();
    }
    None
}

/// The header's fields, each with the indented lines under it.
fn split_fields(header: &str) -> Vec<&str> {
    let mut starts = Vec::new();
    let mut at = 0;
    for line in header.split_inclusive('\n') {
        let goes_on = line.trim().is_empty() || line.starts_with([' ', '\t', '-']);
        if !goes_on || starts.is_empty() {
            starts.push(at);
        }
        at += line.len();
    }
    let ends = starts.iter().skip(1).copied().chain([header.len()]);
    starts
        .iter()
        .copied()
        .zip(ends)
        .map(|(start, end)| &header[start..end])
        .collect()
}

/// A field's text on one line: plain, quoted, or a block under its name.
fn read_value(value: &str) -> String {
    let (first, rest) = value.split_once('\n').unwrap_or((value, ""));
    if first.trim_start().starts_with(['|', '>']) {
        return collapse_spaces(rest);
    }
    let text = collapse_spaces(value);
    if text.starts_with('"') {
        return serde_json::from_str::<String>(&text)
            .map_or_else(|_| text.trim_matches('"').to_owned(), |t| collapse_spaces(&t));
    }
    if let Some(quoted) = text.strip_prefix('\'').and_then(|text| text.strip_suffix('\'')) {
        return quoted.replace("''", "'");
    }
    text.split_once(" #")
        .map_or(text.as_str(), |(text, _)| text)
        .trim_end()
        .to_owned()
}

/// A file's name as people read it: `weekly-review` is "Weekly Review"; one already written with capitals or spaces stays.
fn make_title(name: &str) -> String {
    if name.contains(char::is_whitespace) || name.contains(char::is_uppercase) {
        return name.to_owned();
    }
    name.split(['-', '_'])
        .filter(|word| !word.is_empty())
        .map(|word| {
            let mut letters = word.chars();
            letters
                .next()
                .map(|first| first.to_uppercase().chain(letters).collect::<String>())
                .unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// A skill's name as the format writes it, and its file's: lowercase words joined by hyphens.
pub fn make_file_name(name: &str) -> String {
    let slug = name
        .to_lowercase()
        .split(|letter: char| !letter.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    if slug.is_empty() { "skill".to_owned() } else { slug }
}

/// The skill as a document to export, an imported one's other fields included.
pub fn write_document(skill: &Skill) -> String {
    let meta = skill
        .meta
        .as_deref()
        .map(|meta| format!("{meta}\n"))
        .unwrap_or_default();
    // A JSON string is a valid quoted value in the header.
    let description = serde_json::Value::from(skill.description.as_str());
    let name = make_file_name(&skill.name);
    format!(
        "---\nname: {name}\ndescription: {description}\n{meta}---\n\n{}\n",
        skill.body
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::skills::{SkillId, SkillSource};

    // T1: another app's skill loses its text or its own fields on the way in and out.
    #[test]
    fn a_document_reads_and_writes_back_whole() {
        let text = "---\r\nname: weekly-review\r\ndescription: >-\r\n  Sums up the week: what\r\n  slipped.\r\nlicense: MIT\r\nallowed-tools: Bash\r\nmetadata:\r\n  author: ana\r\n---\r\n\r\n# Steps\r\n\r\n---\r\n1. Read.\r\n";
        let read = parse_document(text).unwrap();
        assert_eq!(read.name, "Weekly Review");
        assert_eq!(read.description, "Sums up the week: what slipped.");
        assert_eq!(read.body, "# Steps\n\n---\n1. Read.");
        assert_eq!(
            read.meta.as_deref(),
            Some("license: MIT\nallowed-tools: Bash\nmetadata:\n  author: ana")
        );
        let skill = Skill {
            id: SkillId::from("s"),
            name: read.name.clone(),
            description: read.description.clone(),
            body: read.body.clone(),
            source: SkillSource::User,
            enabled: true,
            meta: read.meta.clone(),
            created_at: 1,
            updated_at: 1,
        };
        assert_eq!(parse_document(&write_document(&skill)), Some(read));
    }

    #[test]
    fn values_read_plain_or_quoted_and_a_file_without_a_name_is_no_skill() {
        let description = |value: &str| {
            parse_document(&format!("---\nname: x\ndescription: {value}\n---\nDo it."))
                .unwrap()
                .description
        };
        assert_eq!(description("Use for \"PDFs\". # note"), "Use for \"PDFs\".");
        assert_eq!(description(r#""Say \"hi\": now""#), "Say \"hi\": now");
        assert_eq!(description("'It''s ready'"), "It's ready");
        assert_eq!(parse_document("# Notes\nJust a page."), None);
        assert_eq!(parse_document("---\ntitle: Post\n---\nText"), None);
    }

    // T2: a skill that needs scripts is imported without a word.
    #[test]
    fn a_folder_says_what_is_left_out() {
        let folder = std::env::temp_dir().join(format!("skill-{}", crate::new_id()));
        std::fs::create_dir_all(folder.join("scripts")).unwrap();
        for (name, text) in [
            ("SKILL.md", "---\nname: pdf\n---\nSee forms.md."),
            ("forms.md", "x"),
            ("unrelated.txt", "x"),
            ("scripts/fill.py", "x"),
            ("scripts/.DS_Store", "x"),
        ] {
            std::fs::write(folder.join(name), text).unwrap();
        }
        let read = read_skill_file(&folder).unwrap().unwrap();
        assert_eq!((read.scripts, read.files), (1, 1));
        assert_eq!(read_skill_file(&folder.join("SKILL.md")).unwrap(), Some(read));
        assert_eq!(read_skill_file(&folder.join("forms.md")).unwrap(), None);
        std::fs::remove_dir_all(folder).unwrap();
    }
}
