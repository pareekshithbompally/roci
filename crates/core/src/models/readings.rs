//! Readings from the engines' shared ggml build that need no model running: a GGUF header (context length, chat
//! template), the memory llama.cpp projects for a model's context, and the app's memory (footprint, highest, how much
//! more it may use).

use std::ffi::{CStr, CString, c_char, c_int};
use std::path::Path;

use llama_shim_sys as sys;
use serde_json::Value;

use crate::{Error, Result};

/// What a model file's GGUF header says, with no weights loaded.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ModelInfo {
    /// The context length its own config states (`<architecture>.context_length`).
    pub context_tokens: Option<u64>,
    /// Its chat template (`tokenizer.chat_template`).
    pub chat_template: Option<String>,
}

/// A model file's context length and chat template, read from its GGUF header (no weights loaded); empty when the file
/// can't be read.
pub fn read_model_info(path: &Path) -> ModelInfo {
    let Ok(path) = to_c_path(path) else {
        return ModelInfo::default();
    };
    // SAFETY: a valid C string; the returned string is ours to free.
    let Ok(info) = take_reply(unsafe { sys::llama_shim_model_info(path.as_ptr()) }) else {
        return ModelInfo::default();
    };
    ModelInfo {
        context_tokens: info["contextTokens"].as_u64(),
        chat_template: info["chatTemplate"].as_str().map(str::to_string),
    }
}

/// The bytes llama.cpp projects for the model file at `path` run as llama-server runs it, with a context of `tokens` and
/// a KV cache of `kv_type` (f16, q8_0, q4_0): its KV cache and compute buffers, measured with no weights read (the
/// weights are memory-mapped, read from disk as needed, and not counted) (blocking).
pub fn project_memory(path: &Path, tokens: u32, kv_type: &str) -> Result<u64> {
    let path = to_c_path(path)?;
    let kv_type = CString::new(kv_type).map_err(|e| Error::InvalidInput(e.to_string()))?;
    let tokens = c_int::try_from(tokens).map_err(|e| Error::InvalidInput(e.to_string()))?;
    // SAFETY: valid C strings; the returned string is ours to free.
    let projection = take_reply(unsafe { sys::llama_shim_project_memory(path.as_ptr(), tokens, kv_type.as_ptr()) })?;
    projection["bytes"]
        .as_u64()
        .ok_or_else(|| Error::Internal("llama.cpp projected no memory".into()))
}

/// Logs what the app holds in memory after `event`: its footprint, the highest since launch, and how much more it may use.
pub fn log_memory(event: &str) {
    let Some(reading) = read_memory() else { return };
    let mb = |key: &str| {
        reading[key]
            .as_u64()
            .map_or_else(|| "-".to_string(), |bytes| (bytes >> 20).to_string())
    };
    tracing::info!(
        "{event}: footprint {} MB (highest {}) · available {} MB",
        mb("footprint"),
        mb("footprintPeak"),
        mb("available")
    );
}

/// The shim's memory reading (`footprint`, `footprintPeak`, `available`, bytes). `available` is iOS's own per-app answer
/// (`os_proc_available_memory`) on iPhone and iPad, and free plus inactive (reclaimable) memory on the Mac.
pub(crate) fn read_memory() -> Option<Value> {
    // SAFETY: no input; the returned string is ours to free.
    take_reply(unsafe { sys::llama_shim_memory() }).ok()
}

/// One figure of the memory reading, bytes (0 when unknown); the in-process engine's room check.
pub(crate) fn read_memory_figure(key: &str) -> u64 {
    read_memory().and_then(|m| m[key].as_u64()).unwrap_or(0)
}

pub(crate) fn to_c_path(path: &Path) -> Result<CString> {
    CString::new(path.to_string_lossy().into_owned()).map_err(|e| Error::InvalidInput(e.to_string()))
}

/// The shim's reply (`{"ok":…}`), freed after reading: the result on success, its error otherwise.
pub(crate) fn take_reply(reply: *mut c_char) -> Result<Value> {
    if reply.is_null() {
        return Err(Error::Internal("llama.cpp failed".into()));
    }
    // SAFETY: the shim returns a valid, owned C string; it is freed exactly once, below.
    let text = unsafe { CStr::from_ptr(reply) }.to_string_lossy().into_owned();
    // SAFETY: allocated by the shim, freed once.
    unsafe { sys::llama_shim_free_string(reply) };
    let mut value: Value = serde_json::from_str(&text).map_err(|e| Error::Internal(e.to_string()))?;
    if value["ok"].as_bool() == Some(true) {
        Ok(value)
    } else {
        Err(Error::Internal(
            value["error"].take().as_str().unwrap_or("llama.cpp failed").to_string(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A GGUF v3 header with no tensors and the given key–values (each: key, type, value bytes).
    fn gguf_bytes(entries: &[(&str, u32, Vec<u8>)]) -> Vec<u8> {
        let mut bytes = b"GGUF".to_vec();
        bytes.extend(3u32.to_le_bytes());
        bytes.extend(0u64.to_le_bytes());
        bytes.extend((entries.len() as u64).to_le_bytes());
        for (key, kind, value) in entries {
            bytes.extend((key.len() as u64).to_le_bytes());
            bytes.extend(key.as_bytes());
            bytes.extend(kind.to_le_bytes());
            bytes.extend(value);
        }
        bytes
    }

    fn gguf_string(text: &str) -> Vec<u8> {
        let mut bytes = (text.len() as u64).to_le_bytes().to_vec();
        bytes.extend(text.as_bytes());
        bytes
    }

    const GGUF_UINT32: u32 = 4;
    const GGUF_STRING: u32 = 8;

    #[test]
    fn a_gguf_header_gives_its_context_length_and_chat_template() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tiny.gguf");
        let template = "{%- if tools %}{{ tools | tojson }}{% endif %}";
        std::fs::write(
            &path,
            gguf_bytes(&[
                ("general.architecture", GGUF_STRING, gguf_string("llama")),
                ("llama.context_length", GGUF_UINT32, 32_768u32.to_le_bytes().to_vec()),
                ("tokenizer.chat_template", GGUF_STRING, gguf_string(template)),
            ]),
        )
        .unwrap();
        assert_eq!(
            read_model_info(&path),
            ModelInfo {
                context_tokens: Some(32_768),
                chat_template: Some(template.to_string()),
            }
        );
    }

    #[test]
    fn a_file_that_is_not_gguf_gives_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("not.gguf");
        std::fs::write(&path, b"not a model").unwrap();
        assert_eq!(read_model_info(&path), ModelInfo::default());
        assert_eq!(read_model_info(&dir.path().join("missing.gguf")), ModelInfo::default());
    }
}
