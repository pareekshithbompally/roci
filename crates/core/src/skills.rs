//! Skills: named documents that say how to do a job, picked by chat from their description or by the user with "@" or "/".

mod app_skills;
pub mod document;

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};

use crate::events::Event;
use crate::store::Store;
use crate::{Error, Result, collapse_spaces, define_id, now_ms};

pub(crate) use app_skills::write_app_skill_rows;
pub use app_skills::write_app_skills;

define_id!(
    /// One skill.
    SkillId
);

/// Longest name, description and instructions, in characters.
pub const MAX_SKILL_NAME_CHARS: usize = 64;
pub const MAX_SKILL_DESCRIPTION_CHARS: usize = 1_024;
pub const MAX_SKILL_BODY_CHARS: usize = 30_000;
/// Most skills of the user's own.
pub const MAX_SKILLS: usize = 200;

/// Whose a skill is: one of the app's own is rewritten at each launch, so it can't be edited or deleted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SkillSource {
    App,
    User,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct Skill {
    pub id: SkillId,
    pub name: String,
    /// What it does and when to use it; empty: chat never picks it, only "@" and "/" offer it.
    pub description: String,
    pub body: String,
    pub source: SkillSource,
    pub enabled: bool,
    /// An imported document's other fields as written, for export.
    pub meta: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

/// A skill to save: a new one (no `id`) or an edit of one of the user's own; an edit keeps its `meta`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SkillDraft {
    pub id: Option<SkillId>,
    pub name: String,
    pub description: String,
    pub body: String,
    pub meta: Option<String>,
}

/// Why a skill can't be saved as written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SkillProblem {
    NeedsNameAndInstructions,
    NameTooLong {
        max: usize,
    },
    DescriptionTooLong {
        max: usize,
    },
    InstructionsTooLong {
        max: usize,
    },
    /// Another skill has this name (compared without case).
    NameTaken {
        name: String,
    },
    TooMany {
        max: usize,
    },
}

impl std::fmt::Display for SkillProblem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NeedsNameAndInstructions => write!(f, "A skill needs a name and instructions."),
            Self::NameTooLong { max } => write!(f, "A skill's name is at most {max} characters."),
            Self::DescriptionTooLong { max } => write!(f, "A skill's description is at most {max} characters."),
            Self::InstructionsTooLong { max } => write!(f, "A skill's instructions are at most {max} characters."),
            Self::NameTaken { name } => write!(f, "There is already a skill called \"{name}\"."),
            Self::TooMany { max } => write!(f, "There can be at most {max} skills."),
        }
    }
}

/// Runs `write` on the blocking pool, then announces that skills changed.
pub async fn write_skills<T, F>(store: &Store, write: F) -> Result<T>
where
    T: Send + 'static,
    F: FnOnce(&mut Connection) -> Result<T> + Send + 'static,
{
    let written = store.write_blocking(write).await?;
    store.events().send_event(Event::SkillsChanged);
    Ok(written)
}

const SKILL_COLUMNS: &str = "id, name, description, body, source, enabled, meta, created_at, updated_at";

fn read_skill(row: &Row<'_>) -> rusqlite::Result<Skill> {
    let source: String = row.get(4)?;
    Ok(Skill {
        id: row.get(0)?,
        name: row.get(1)?,
        description: row.get(2)?,
        body: row.get(3)?,
        source: if source == "app" {
            SkillSource::App
        } else {
            SkillSource::User
        },
        enabled: row.get(5)?,
        meta: row.get(6)?,
        created_at: row.get(7)?,
        updated_at: row.get(8)?,
    })
}

impl Skill {
    /// What it does, for people: the app's own words, else the description its owner wrote.
    pub fn purpose(&self) -> &str {
        app_skills::find_purpose(&self.id).unwrap_or(&self.description)
    }
}

/// Every skill: the user's own first, each part by name.
pub fn list_skills(conn: &Connection) -> Result<Vec<Skill>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {SKILL_COLUMNS} FROM skills ORDER BY source = 'app', name COLLATE NOCASE"
    ))?;
    let skills = stmt.query_map([], read_skill)?.collect::<rusqlite::Result<_>>()?;
    Ok(skills)
}

pub fn get_skill(conn: &Connection, id: &SkillId) -> Result<Skill> {
    conn.query_row(
        &format!("SELECT {SKILL_COLUMNS} FROM skills WHERE id = ?1"),
        [id],
        read_skill,
    )
    .optional()?
    .ok_or_else(|| Error::NotFound("That skill was deleted".into()))
}

/// The skill called `name`, compared without case.
pub fn find_skill(conn: &Connection, name: &str) -> Result<Option<Skill>> {
    Ok(conn
        .query_row(
            &format!("SELECT {SKILL_COLUMNS} FROM skills WHERE name = ?1 COLLATE NOCASE"),
            [collapse_spaces(name)],
            read_skill,
        )
        .optional()?)
}

/// `draft` as it is kept: the name and description on one line each, the instructions trimmed.
fn clean_draft(draft: &SkillDraft) -> SkillDraft {
    SkillDraft {
        id: draft.id.clone(),
        name: collapse_spaces(&draft.name),
        description: collapse_spaces(&draft.description),
        body: draft.body.trim().to_owned(),
        meta: draft.meta.clone(),
    }
}

fn check_lengths(draft: &SkillDraft) -> Option<SkillProblem> {
    let over = |text: &str, max: usize| text.chars().count() > max;
    if draft.name.is_empty() || draft.body.is_empty() {
        return Some(SkillProblem::NeedsNameAndInstructions);
    }
    if over(&draft.name, MAX_SKILL_NAME_CHARS) {
        return Some(SkillProblem::NameTooLong {
            max: MAX_SKILL_NAME_CHARS,
        });
    }
    if over(&draft.description, MAX_SKILL_DESCRIPTION_CHARS) {
        return Some(SkillProblem::DescriptionTooLong {
            max: MAX_SKILL_DESCRIPTION_CHARS,
        });
    }
    over(&draft.body, MAX_SKILL_BODY_CHARS).then_some(SkillProblem::InstructionsTooLong {
        max: MAX_SKILL_BODY_CHARS,
    })
}

/// Why `draft` can't be saved, if anything.
pub fn check_skill(conn: &Connection, draft: &SkillDraft) -> Result<Option<SkillProblem>> {
    let draft = clean_draft(draft);
    if let Some(problem) = check_lengths(&draft) {
        return Ok(Some(problem));
    }
    if let Some(other) = find_skill(conn, &draft.name)?.filter(|other| Some(&other.id) != draft.id.as_ref()) {
        return Ok(Some(SkillProblem::NameTaken { name: other.name }));
    }
    let own: i64 = conn.query_row("SELECT COUNT(*) FROM skills WHERE source = 'user'", [], |row| {
        row.get(0)
    })?;
    let is_full = draft.id.is_none() && usize::try_from(own).unwrap_or(usize::MAX) >= MAX_SKILLS;
    Ok(is_full.then_some(SkillProblem::TooMany { max: MAX_SKILLS }))
}

/// The skill, when it is the user's own to change.
fn get_own_skill(conn: &Connection, id: &SkillId) -> Result<Skill> {
    let skill = get_skill(conn, id)?;
    if skill.source == SkillSource::App {
        return Err(Error::InvalidInput(
            "The app's own skills can't be changed: duplicate it first".into(),
        ));
    }
    Ok(skill)
}

/// Saves a skill, or says why it can't be; nothing is saved then.
pub fn save_skill(
    conn: &Connection,
    draft: &SkillDraft,
    now: i64,
) -> Result<std::result::Result<SkillId, SkillProblem>> {
    let tx = conn.unchecked_transaction()?;
    let saved = write_skill(&tx, draft, now)?;
    tx.commit()?;
    Ok(saved)
}

/// `save_skill` inside the caller's transaction.
pub fn write_skill(
    conn: &Connection,
    draft: &SkillDraft,
    now: i64,
) -> Result<std::result::Result<SkillId, SkillProblem>> {
    if let Some(problem) = check_skill(conn, draft)? {
        return Ok(Err(problem));
    }
    let draft = clean_draft(draft);
    let id = match draft.id {
        Some(id) => {
            get_own_skill(conn, &id)?;
            conn.execute(
                "UPDATE skills SET name = ?2, description = ?3, body = ?4, updated_at = ?5 WHERE id = ?1",
                params![id, draft.name, draft.description, draft.body, now],
            )?;
            id
        }
        None => {
            let id = SkillId::new_random();
            conn.execute(
                "INSERT INTO skills (id, name, description, body, source, meta, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, 'user', ?5, ?6, ?6)",
                params![id, draft.name, draft.description, draft.body, draft.meta, now],
            )?;
            id
        }
    };
    Ok(Ok(id))
}

/// Turns a skill on or off: one turned off isn't offered by chat, "@" or "/".
pub fn set_skill_enabled(conn: &Connection, id: &SkillId, enabled: bool) -> Result<()> {
    conn.execute("UPDATE skills SET enabled = ?2 WHERE id = ?1", params![id, enabled])?;
    Ok(())
}

/// Deletes one of the user's own skills; one already gone is no failure, one a routine uses is refused.
pub fn delete_skill(conn: &Connection, id: &SkillId) -> Result<()> {
    let users = crate::routines::list_skill_routines(conn, id)?;
    if !users.is_empty() {
        return Err(Error::InUse(users.join(", ")));
    }
    conn.execute("DELETE FROM skills WHERE id = ?1 AND source = 'user'", [id])?;
    Ok(())
}

/// Copies a skill as one of the user's own, under a free name.
pub fn duplicate_skill(conn: &Connection, id: &SkillId) -> Result<std::result::Result<SkillId, SkillProblem>> {
    let skill = get_skill(conn, id)?;
    let draft = SkillDraft {
        id: None,
        name: find_free_name(conn, &skill.name, None)?,
        description: skill.description,
        body: skill.body,
        meta: skill.meta,
    };
    save_skill(conn, &draft, now_ms())
}

/// `name`, or `name 2`, `name 3`… when another skill than `except` has it.
pub fn find_free_name(conn: &Connection, name: &str, except: Option<&SkillId>) -> Result<String> {
    let name = collapse_spaces(name);
    let mut free = name.clone();
    let mut number = 2;
    while find_skill(conn, &free)?.is_some_and(|skill| Some(&skill.id) != except) {
        let suffix = format!(" {number}");
        let kept: String = name.chars().take(MAX_SKILL_NAME_CHARS - suffix.len()).collect();
        free = format!("{}{suffix}", kept.trim_end());
        number += 1;
    }
    Ok(free)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::search::testing::open_test_store;

    fn draft(name: &str) -> SkillDraft {
        SkillDraft {
            name: name.into(),
            description: "Sums up customer calls.".into(),
            body: "Find this week's calls.".into(),
            ..SkillDraft::default()
        }
    }

    /// A store from before the app added its own skills and the routines that use them.
    fn open_bare_store() -> crate::store::Store {
        let store = open_test_store();
        let clear = |conn: &mut Connection| Ok(conn.execute_batch("DELETE FROM routines; DELETE FROM skills;")?);
        store.write_now(clear).unwrap();
        store
    }

    // T1: launch rewrites the app's skills and loses the user's choices, or takes a name the user has.
    #[test]
    fn launch_keeps_the_users_switch_and_names() {
        let store = open_bare_store();
        store
            .write_now(|conn| {
                let mine = save_skill(conn, &draft("weekly review"), 1)?.unwrap();
                write_app_skills(conn, 2)?;
                let app = find_skill(conn, "Weekly Review 2")?.unwrap();
                assert_eq!(app.source, SkillSource::App);
                set_skill_enabled(conn, &app.id, false)?;
                write_app_skills(conn, 3)?;
                let again = get_skill(conn, &app.id)?;
                assert!(
                    !again.enabled && again.updated_at == 2,
                    "unchanged text is not rewritten"
                );
                assert_eq!(get_skill(conn, &mine)?.name, "weekly review");
                // The user's own come first.
                assert_eq!(list_skills(conn)?[0].id, mine);
                Ok(())
            })
            .unwrap();
    }

    // T2: one of the app's own is edited or deleted, or two skills share a name.
    #[test]
    fn the_apps_own_stay_and_names_are_one_skills_each() {
        let store = open_bare_store();
        store
            .write_now(|conn| {
                write_app_skills(conn, 1)?;
                let app = find_skill(conn, "morning plan")?.unwrap();
                assert_eq!(app.purpose(), "Plans the day from the calendar and to-dos.");
                let edit = SkillDraft {
                    id: Some(app.id.clone()),
                    ..draft("Mine now")
                };
                assert!(save_skill(conn, &edit, 2).is_err());
                delete_skill(conn, &app.id)?;
                assert_eq!(get_skill(conn, &app.id)?.name, "Morning Plan");
                assert_eq!(
                    save_skill(conn, &draft("MORNING  plan"), 2)?,
                    Err(SkillProblem::NameTaken {
                        name: "Morning Plan".into()
                    })
                );
                let copy = duplicate_skill(conn, &app.id)?.unwrap();
                let copy = get_skill(conn, &copy)?;
                assert_eq!((copy.name.as_str(), copy.source), ("Morning Plan 2", SkillSource::User));
                delete_skill(conn, &copy.id)?;
                assert!(get_skill(conn, &copy.id).is_err());
                Ok(())
            })
            .unwrap();
    }
}
