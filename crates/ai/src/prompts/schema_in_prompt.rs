//! The schema as one more system message, for a server that takes a JSON schema but doesn't hold replies to it.

use serde_json::Value;

/// The instruction carrying the schema.
pub fn build_schema_in_prompt(schema: &Value) -> String {
    format!("Reply with only a JSON object, no other text, matching this JSON schema:\n{schema}")
}
