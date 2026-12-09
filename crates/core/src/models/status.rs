//! The curated models' state (downloaded, downloading, what a chat model's GGUF says), their projected memory, the free
//! space for downloads, and deleting a model.

use parking_lot::Mutex;
use serde::Serialize;

use super::catalog::{self, Kind, MODELS};
use super::{ModelId, Models, llama_server, readings, storage};
use crate::Result;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct ModelStatus {
    pub id: &'static str,
    pub name: &'static str,
    /// Its Hugging Face repository (`org/name`) and that repository's page.
    pub repository: &'static str,
    pub page_url: String,
    pub maker: &'static str,
    pub kind: Kind,
    pub streams: bool,
    /// A speech model's languages, as it spells them; empty for other kinds.
    pub languages: &'static [&'static str],
    /// A speech model tells the language itself.
    pub detects_language: bool,
    pub bytes: u64,
    pub installed: bool,
    pub downloading: bool,
    /// An interrupted download: some of it is here and continues where it stopped.
    pub partial: bool,
    /// A downloaded chat model's context window, as its own config states (the chat's context ring); None otherwise.
    pub context_tokens: Option<u64>,
    /// A downloaded chat model's chat template takes tool definitions (tool calling); None otherwise.
    pub tools: Option<bool>,
    /// A downloaded chat model ships a vision encoder, so it reads images (`vision_config`); None otherwise.
    pub vision: Option<bool>,
    /// A chat model's quantization, as its weights file names it (`Q4_0`); None for other kinds.
    pub quant: Option<&'static str>,
    /// A chat model ships its own speculative-decoding draft (an MTP head or a DFlash model): replies come faster.
    pub drafts: bool,
}

/// One projection at a time: llama.cpp's measure swaps its global logger while it runs.
static PROJECTING: Mutex<()> = Mutex::new(());

impl Models {
    /// Every curated model: downloaded, downloading, or neither (off the async runtime: it reads the model files).
    pub async fn list_models(&self) -> Result<Vec<ModelStatus>> {
        let models = self.clone();
        tokio::task::spawn_blocking(move || models.list_models_now()).await?
    }

    fn list_models_now(&self) -> Result<Vec<ModelStatus>> {
        let paths = self.paths();
        MODELS
            .iter()
            .map(|m| {
                let installed = storage::is_installed(paths, m);
                let info = if installed && m.kind == Kind::Chat {
                    readings::read_model_info(&storage::get_file_path(paths, m, m.main_file()))
                } else {
                    readings::ModelInfo::default()
                };
                Ok(ModelStatus {
                    id: m.id,
                    name: m.name,
                    repository: m.repository(),
                    page_url: m.page_url(),
                    maker: m.maker,
                    kind: m.kind,
                    streams: m.streams,
                    languages: m.languages,
                    detects_language: m.detects_language,
                    bytes: m.bytes(),
                    installed,
                    downloading: self.is_downloading(m.id),
                    partial: !installed && storage::is_started(paths, m),
                    context_tokens: info.context_tokens,
                    tools: info.chat_template.as_deref().map(|t| uses_jinja_variable(t, "tools")),
                    // Images reach a model once the shim passes them (mtmd vision); until then none takes them.
                    vision: (installed && m.kind == Kind::Chat).then_some(false),
                    quant: (m.kind == Kind::Chat).then(|| read_quant(m.main_file().name)),
                    drafts: m.kind == Kind::Chat
                        && m.files
                            .iter()
                            .any(|f| f.name.starts_with("mtp-") || f.name.contains("DFlash")),
                })
            })
            .collect()
    }

    /// The memory llama.cpp projects for the downloaded chat model `id` at `context_tokens` with a KV cache of `kv_type`
    /// (f16, q8_0, q4_0), bytes: Model Tuning's context and memory-saver choices show it.
    pub async fn get_model_memory(
        &self,
        id: &ModelId,
        context_tokens: u32,
        kv_type: crate::models::tuning::KvType,
    ) -> Result<u64> {
        let model = catalog::find_model_of_kind(id.as_str(), Kind::Chat)?;
        let path = storage::get_installed_path(self.paths(), model, model.main_file())?;
        tokio::task::spawn_blocking(move || {
            let _turn = PROJECTING.lock();
            readings::project_memory(&path, context_tokens, kv_type.as_str())
        })
        .await?
    }

    /// Bytes free for downloads on the volume that keeps the app's data (off the async runtime: it asks the volume).
    pub async fn get_free_space(&self) -> Result<u64> {
        let models = self.clone();
        tokio::task::spawn_blocking(move || storage::get_free_space(models.paths())).await?
    }

    /// Deletes a model's files, after its engine lets go of it (off the async runtime: a server may still be loading
    /// it). The Mac's llama-server, for a model it serves, stops before the files go and again after, so one started in
    /// between doesn't keep listing it. A speech model's or voice's own engine (transcription, speech) is the caller's to
    /// tell first.
    pub async fn delete_model(&self, id: &ModelId) -> Result<()> {
        let model = catalog::find_model(id.as_str())?;
        let models = self.clone();
        tokio::task::spawn_blocking(move || {
            models.downloads.cancel_download(model.id);
            if matches!(model.kind, Kind::Embedding | Kind::Reranker | Kind::Chat | Kind::Voice) {
                models.engine().unload_model(model.kind);
            }
            llama_server::restart_for_model(model.kind);
            let removed = storage::remove_model_files(models.paths(), model);
            llama_server::restart_for_model(model.kind);
            removed
        })
        .await?
    }
}

/// A weights file's quantization: the last dash-separated part of its name (`gemma-4-E2B-it-Q4_0.gguf` → `Q4_0`).
fn read_quant(file: &str) -> &str {
    file.trim_end_matches(".gguf").rsplit('-').next().unwrap_or_default()
}

/// Whether any Jinja tag in `template` names `variable` as a whole word.
fn uses_jinja_variable(template: &str, variable: &str) -> bool {
    let word = |c: char| c.is_alphanumeric() || c == '_';
    template
        .split("{%")
        .skip(1)
        .chain(template.split("{{").skip(1))
        .any(|tail| {
            let tag = tail.split(['%', '}']).next().unwrap_or_default();
            tag.match_indices(variable).any(|(at, _)| {
                let before = tag[..at].chars().next_back().is_none_or(|c| !word(c));
                let after = tag[at + variable.len()..].chars().next().is_none_or(|c| !word(c));
                before && after
            })
        })
}

#[cfg(test)]
mod tests {
    use super::uses_jinja_variable;

    #[test]
    fn tools_counts_only_inside_a_jinja_tag() {
        assert!(uses_jinja_variable(
            "{%- if tools %}{{ tools | tojson }}{% endif %}",
            "tools"
        ));
        assert!(uses_jinja_variable("{{- tools[0].name }}", "tools"));
        assert!(!uses_jinja_variable("This model does not support tools.", "tools"));
        assert!(!uses_jinja_variable(
            "{% if toolset %}{{ my_tools_x }}{% endif %}",
            "tools"
        ));
    }
}
