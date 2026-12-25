//! Skills: documents that say how to do a job, their files, and why one can't be saved.

use roci_core::skills as core_skills;
use roci_core::skills::document::SkillFile as CoreSkillFile;

/// Whose a skill is; the app's own can be turned off, not edited or deleted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum SkillSource {
    App,
    User,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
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

impl From<core_skills::Skill> for Skill {
    fn from(skill: core_skills::Skill) -> Self {
        Self {
            purpose: skill.purpose().to_owned(),
            id: skill.id.0,
            name: skill.name,
            description: skill.description,
            body: skill.body,
            source: match skill.source {
                core_skills::SkillSource::App => SkillSource::App,
                core_skills::SkillSource::User => SkillSource::User,
            },
            enabled: skill.enabled,
        }
    }
}

/// A skill to save: a new one (nil id) or an edit; `meta` is an imported one's other fields.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct SkillDraft {
    pub id: Option<String>,
    pub name: String,
    pub description: String,
    pub body: String,
    pub meta: Option<String>,
}

impl From<SkillDraft> for core_skills::SkillDraft {
    fn from(draft: SkillDraft) -> Self {
        Self {
            id: draft.id.map(core_skills::SkillId),
            name: draft.name,
            description: draft.description,
            body: draft.body,
            meta: draft.meta,
        }
    }
}

/// Why a skill wasn't saved.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum SkillProblem {
    NeedsNameAndInstructions,
    NameTooLong { max: u32 },
    DescriptionTooLong { max: u32 },
    InstructionsTooLong { max: u32 },
    NameTaken { name: String },
    TooMany { max: u32 },
}

impl From<core_skills::SkillProblem> for SkillProblem {
    fn from(problem: core_skills::SkillProblem) -> Self {
        use core_skills::SkillProblem as P;
        let count = |max: usize| u32::try_from(max).unwrap_or(u32::MAX);
        match problem {
            P::NeedsNameAndInstructions => Self::NeedsNameAndInstructions,
            P::NameTooLong { max } => Self::NameTooLong { max: count(max) },
            P::DescriptionTooLong { max } => Self::DescriptionTooLong { max: count(max) },
            P::InstructionsTooLong { max } => Self::InstructionsTooLong { max: count(max) },
            P::NameTaken { name } => Self::NameTaken { name },
            P::TooMany { max } => Self::TooMany { max: count(max) },
        }
    }
}

/// A chosen skill file, read but not saved: the skill, and how many files beside it are left out.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct SkillFile {
    pub draft: SkillDraft,
    pub scripts: u32,
    pub files: u32,
}

impl From<CoreSkillFile> for SkillFile {
    fn from(file: CoreSkillFile) -> Self {
        let count = |files: usize| u32::try_from(files).unwrap_or(u32::MAX);
        Self {
            draft: SkillDraft {
                id: None,
                name: file.document.name,
                description: file.document.description,
                body: file.document.body,
                meta: file.document.meta,
            },
            scripts: count(file.scripts),
            files: count(file.files),
        }
    }
}

/// A skill as a file to save: its name without an extension, and its text.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct SkillExport {
    pub file_name: String,
    pub text: String,
}

impl From<roci_api::SkillExport> for SkillExport {
    fn from(export: roci_api::SkillExport) -> Self {
        Self {
            file_name: export.file_name,
            text: export.text,
        }
    }
}
