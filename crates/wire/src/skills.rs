//! Skills: documents that say how to do a job, their files, and why one can't be saved.

use serde::{Deserialize, Serialize};

/// Whose a skill is; the app's own can be turned off, not edited or deleted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum SkillSource {
    App,
    User,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct Skill {
    pub id: String,
    pub name: String,
    /// What it does and when to use it; empty: only "@" and "/" offer it.
    pub description: String,
    /// What it does, for people to read.
    pub purpose: String,
    pub body: String,
    pub source: SkillSource,
    pub enabled: bool,
}

/// A skill to save: a new one (nil id) or an edit; `meta` is an imported one's other fields.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct SkillDraft {
    pub id: Option<String>,
    pub name: String,
    pub description: String,
    pub body: String,
    pub meta: Option<String>,
}

/// Why a skill wasn't saved.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum SkillProblem {
    NeedsNameAndInstructions,
    NameTooLong { max: u32 },
    DescriptionTooLong { max: u32 },
    InstructionsTooLong { max: u32 },
    NameTaken { name: String },
    TooMany { max: u32 },
}

/// A chosen skill file, read but not saved: the skill, and how many files beside it are left out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct SkillFile {
    pub draft: SkillDraft,
    pub scripts: u32,
    pub files: u32,
}

/// A skill as a file to save: its name without an extension, and its text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct SkillExport {
    pub file_name: String,
    pub text: String,
}
