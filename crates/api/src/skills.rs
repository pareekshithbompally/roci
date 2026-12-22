//! Skills: list, change, import and export them, and the ones a chat's model may pick.

use std::path::PathBuf;

use roci_ai::prompts::SkillLine;
use roci_core::skills::document::{self, SkillFile};
use roci_core::skills::{self, Skill, SkillDraft, SkillId, SkillProblem, write_skills};

use crate::{ApiResult, Backend};

/// A skill as a file to save: its name without an extension, and its text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillExport {
    pub file_name: String,
    pub text: String,
}

impl Backend {
    /// Every skill, the user's own first.
    pub async fn list_skills(&self) -> ApiResult<Vec<Skill>> {
        Ok(self.store().read_blocking(skills::list_skills).await?)
    }

    /// Saves a new skill or a skill's changes; Some: why it can't be, and nothing was saved.
    pub async fn save_skill(&self, draft: SkillDraft) -> ApiResult<Option<SkillProblem>> {
        let saved = write_skills(self.store(), move |conn| {
            skills::save_skill(conn, &draft, roci_core::now_ms())
        });
        Ok(saved.await?.err())
    }

    pub async fn set_skill_enabled(&self, id: String, enabled: bool) -> ApiResult<()> {
        let id = SkillId(id);
        Ok(write_skills(self.store(), move |conn| skills::set_skill_enabled(conn, &id, enabled)).await?)
    }

    pub async fn delete_skill(&self, id: String) -> ApiResult<()> {
        let id = SkillId(id);
        Ok(write_skills(self.store(), move |conn| skills::delete_skill(conn, &id)).await?)
    }

    /// Copies a skill as one of the user's own; Some: why it can't be.
    pub async fn duplicate_skill(&self, id: String) -> ApiResult<Option<SkillProblem>> {
        let id = SkillId(id);
        let copied = write_skills(self.store(), move |conn| skills::duplicate_skill(conn, &id)).await?;
        Ok(copied.err())
    }

    /// Reads a skill's file or folder to show before it is saved, under a free name; None: it isn't a skill.
    pub async fn read_skill_file(&self, path: String) -> ApiResult<Option<SkillFile>> {
        let read = self.store().read_blocking(move |conn| {
            let Some(mut file) = document::read_skill_file(&PathBuf::from(path))? else {
                return Ok(None);
            };
            file.document.name = skills::find_free_name(conn, &file.document.name, None)?;
            Ok(Some(file))
        });
        Ok(read.await?)
    }

    pub async fn export_skill(&self, id: String) -> ApiResult<SkillExport> {
        let id = SkillId(id);
        let skill = self
            .store()
            .read_blocking(move |conn| skills::get_skill(conn, &id))
            .await?;
        Ok(SkillExport {
            file_name: document::make_file_name(&skill.name),
            text: document::write_document(&skill),
        })
    }

    /// The skills a chat's prompt lists: turned on, and saying when to use them.
    pub(crate) async fn list_skill_lines(&self) -> ApiResult<Vec<SkillLine>> {
        let offered = |skill: &Skill| skill.enabled && !skill.description.is_empty();
        Ok(self
            .list_skills()
            .await?
            .into_iter()
            .filter(offered)
            .map(|skill| SkillLine {
                name: skill.name,
                description: skill.description,
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::start_test_backend;

    // T1: a skill turned off, or one only for "/", is still offered to the model; or a good one isn't.
    #[tokio::test]
    async fn a_chat_is_offered_only_skills_turned_on_that_say_when() {
        let dir = tempfile::tempdir().unwrap();
        let backend = start_test_backend(dir.path()).await;
        for (name, description) in [("Digest", "Use for customer updates."), ("Quiet", "")] {
            let draft = SkillDraft {
                name: name.into(),
                description: description.into(),
                body: "Steps".into(),
                ..SkillDraft::default()
            };
            assert_eq!(backend.save_skill(draft).await.unwrap(), None);
        }
        let review = backend.list_skills().await.unwrap();
        let review = review.into_iter().find(|skill| skill.name == "Weekly Review").unwrap();
        backend.set_skill_enabled(review.id.0, false).await.unwrap();
        let prompt = backend.get_system_prompt_preview().await.unwrap();
        assert!(prompt.contains("- Digest: Use for customer updates."), "{prompt}");
        assert!(prompt.contains("- Morning Plan: "));
        assert!(!prompt.contains("- Quiet:") && !prompt.contains("- Weekly Review:"));
    }
}
