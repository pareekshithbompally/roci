//! For a server that takes a JSON schema but doesn't hold replies to it (Ollama): the schema as one more system
//! message, after the call's own instructions.

use serde_json::Value;

/// The instruction carrying the schema.
pub fn build_schema_in_prompt(schema: &Value) -> String {
    format!("Reply with only a JSON object, no other text, matching this JSON schema:\n{schema}")
}
