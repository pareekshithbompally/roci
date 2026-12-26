//! From the backend's skills types to the wire's, and back.

use roci_core::skills as core_skills;
use roci_core::skills::document::SkillFile as CoreSkillFile;

use crate::*;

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

impl From<roci_api::SkillExport> for SkillExport {
    fn from(export: roci_api::SkillExport) -> Self {
        Self {
            file_name: export.file_name,
            text: export.text,
        }
    }
}
