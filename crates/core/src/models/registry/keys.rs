//! One string for one model wherever a setting or menu needs it: `provider::model`; provider ids never contain `::`.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ModelRef {
    pub provider: String,
    pub model: String,
}

impl ModelRef {
    pub fn new(provider: impl Into<String>, model: impl Into<String>) -> Self {
        ModelRef {
            provider: provider.into(),
            model: model.into(),
        }
    }
}

const SEPARATOR: &str = "::";

/// The model's key: `provider::model`.
pub fn make_model_key(model: &ModelRef) -> String {
    format!("{}{SEPARATOR}{}", model.provider, model.model)
}

/// The model a key names, or None when the string is not a key (a bare model id, `macos`).
pub fn parse_model_key(key: &str) -> Option<ModelRef> {
    key.split_once(SEPARATOR)
        .map(|(provider, model)| ModelRef::new(provider, model))
}

#[cfg(test)]
mod tests {
    use super::*;

    // T1: a saved choice whose model id holds "/" or "::" loads as the wrong model.
    #[test]
    fn a_key_names_provider_and_model_and_splits_at_the_first_separator() {
        let model = ModelRef::new("groq", "openai/gpt-oss-20b");
        assert_eq!(make_model_key(&model), "groq::openai/gpt-oss-20b");
        assert_eq!(parse_model_key("groq::openai/gpt-oss-20b"), Some(model));
        assert_eq!(parse_model_key("a::b::c"), Some(ModelRef::new("a", "b::c")));
        assert_eq!(parse_model_key("macos"), None);
    }
}
