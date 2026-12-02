//! Model reports: what one source says about a model, read from any list format and kept on the saved model.

use serde::{Deserialize, Serialize};

use super::SavedModel;
use super::spine::Modality;

/// What one source says about a model; a fact the source doesn't state stays unset.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelReport {
    /// What it takes in (text, image, audio, video).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input: Option<Vec<Modality>>,
    /// What it gives back (text, audio, image, vector).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output: Option<Vec<Modality>>,
    /// Takes tool definitions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tools: Option<bool>,
    /// Thinks before answering, so it takes a thinking level.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning: Option<bool>,
    /// Its context window in tokens.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_tokens: Option<u64>,
}

impl ModelReport {
    /// The report says nothing (a bare model id says nothing).
    pub fn is_empty(&self) -> bool {
        *self == ModelReport::default()
    }
}

/// The modalities the app knows out of a source's list, each source's own words read as the app's (`file` → `pdf`); the
/// rest are dropped, and each is kept once.
pub fn to_modalities(raw: &[impl AsRef<str>]) -> Vec<Modality> {
    let mut modalities = Vec::new();
    for modality in raw.iter().filter_map(|m| Modality::from_word(m.as_ref())) {
        if !modalities.contains(&modality) {
            modalities.push(modality);
        }
    }
    modalities
}

/// The report says nothing; true when there is none.
pub fn is_empty_report(report: Option<&ModelReport>) -> bool {
    report.is_none_or(ModelReport::is_empty)
}

/// A fresh report over the last one: what it states wins, what it leaves unset is kept (llama-server states tools only
/// while loaded).
pub fn merge_reports(previous: Option<&ModelReport>, next: &ModelReport) -> ModelReport {
    let previous = previous.cloned().unwrap_or_default();
    ModelReport {
        input: next.input.clone().or(previous.input),
        output: next.output.clone().or(previous.output),
        tools: next.tools.or(previous.tools),
        reasoning: next.reasoning.or(previous.reasoning),
        context_tokens: next.context_tokens.or(previous.context_tokens),
    }
}

/// One model a provider's list names, with what the list says about it.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ListedModel {
    pub id: String,
    pub report: ModelReport,
    /// In memory now; only servers that say so (llama-server, LM Studio) set it.
    pub loaded: Option<bool>,
}

impl ListedModel {
    /// A listed id the list says nothing more about.
    pub fn new(id: impl Into<String>) -> Self {
        ListedModel {
            id: id.into(),
            ..Default::default()
        }
    }
}

/// The saved model with a fresh report merged in; None when nothing changed.
fn merge_report_into(model: &SavedModel, report: Option<&ModelReport>) -> Option<SavedModel> {
    let report = report.filter(|r| !r.is_empty())?;
    let merged = merge_reports(model.reported.as_ref(), report);
    let same = model.reported.clone().unwrap_or_default() == merged;
    (!same).then(|| SavedModel {
        reported: Some(merged),
        ..model.clone()
    })
}

/// Saved models with what the list now says about each; None when nothing changed, so callers skip the save.
pub fn merge_listed_reports(models: &[SavedModel], listing: &[ListedModel]) -> Option<Vec<SavedModel>> {
    let report_of = |id: &str| listing.iter().rev().find(|m| m.id == id).map(|m| &m.report);
    let merged: Vec<Option<SavedModel>> = models.iter().map(|m| merge_report_into(m, report_of(&m.id))).collect();
    if merged.iter().all(Option::is_none) {
        return None;
    }
    Some(
        merged
            .into_iter()
            .zip(models)
            .map(|(changed, model)| changed.unwrap_or_else(|| model.clone()))
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use Modality::*;

    fn report(context_tokens: Option<u64>, tools: Option<bool>, reasoning: Option<bool>) -> ModelReport {
        ModelReport {
            context_tokens,
            tools,
            reasoning,
            ..Default::default()
        }
    }

    #[test]
    fn openrouters_file_input_reads_as_pdfs_once() {
        assert_eq!(to_modalities(&["text", "image", "file", "pdf"]), vec![Text, Image, Pdf]);
    }

    #[test]
    fn saves_what_the_listing_says_onto_saved_models_and_leaves_unlisted_ones_alone() {
        let saved = vec![
            SavedModel {
                name: Some("A".into()),
                ..SavedModel::new("a")
            },
            SavedModel::new("b"),
        ];
        let listing = [ListedModel {
            report: report(Some(10), None, None),
            ..ListedModel::new("a")
        }];
        assert_eq!(
            merge_listed_reports(&saved, &listing).unwrap(),
            vec![
                SavedModel {
                    name: Some("A".into()),
                    reported: Some(report(Some(10), None, None)),
                    ..SavedModel::new("a")
                },
                SavedModel::new("b"),
            ]
        );
    }

    #[test]
    fn nothing_changes_when_the_list_says_nothing_new_so_no_save_is_made() {
        let saved = vec![SavedModel {
            reported: Some(report(Some(10), None, None)),
            ..SavedModel::new("a")
        }];
        assert!(merge_listed_reports(&saved, &[ListedModel::new("a")]).is_none());
        let same = [ListedModel {
            report: report(Some(10), None, None),
            ..ListedModel::new("a")
        }];
        assert!(merge_listed_reports(&saved, &same).is_none());
    }

    #[test]
    fn a_fresh_report_keeps_what_it_leaves_unset() {
        assert_eq!(
            merge_reports(
                Some(&report(Some(8), Some(true), Some(false))),
                &report(Some(16), None, None)
            ),
            report(Some(16), Some(true), Some(false))
        );
    }

    #[test]
    fn what_the_report_states_now_wins_over_what_was_known() {
        assert_eq!(
            merge_reports(
                Some(&report(None, Some(true), Some(true))),
                &report(None, Some(false), Some(false))
            ),
            report(None, Some(false), Some(false))
        );
    }
}
