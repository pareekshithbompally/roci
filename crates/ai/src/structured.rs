//! Structured output: the one way every job that wants fields back asks a model. The schema it is given and its reply
//! is read against come from one definition (`schema`); every provider holds the reply to that schema (cloud APIs
//! natively, local servers and on-device models through schema-constrained decoding, and a server that ignores schemas
//! with the schema in its instructions too); the usage of every reply received is recorded; failures become the crate's
//! errors; and a prompt that didn't fit gets one shorter try. Meeting analysis (`analysis`) is built on it.

pub mod analysis;
pub mod schema;

use std::sync::Arc;

use rig_core::completion::{CompletionRequest, Message};
use roci_core::models::registry::sources::ResolvedModel;
use serde_json::Value;

use crate::providers::{
    ProviderModel, TokenUsage, extract_token_usage, ignores_schema, is_context_overflow, to_ai_error,
};
use crate::{Error, Result};
pub use schema::{Field, make_json_schema};

pub use analysis::{
    AnalysisInput, AnalysisResult, GAP_MARKER, MeetingSummary, SummaryActionItem, analyze_meeting, excerpt_transcript,
    find_context_tokens, find_transcript_budget, has_summary, make_analysis_schema, make_meeting_summary_schema,
    make_transcription_request, parse_meeting_summary,
};
pub use schema::read_reply;

/// What the titles & follow-ups call asks for (`prompts::chat_extras`).
pub use crate::prompts::ChatExtrasWant;

/// Where a call's usage is recorded: its category (`chat`, `summary`, `image` …) and the meeting or chat it belongs to.
#[derive(Clone)]
pub struct UsageLog {
    pub store: roci_core::store::Store,
    pub models_dev: roci_core::models::ModelsDev,
    pub category: String,
    pub session_id: Option<String>,
}

impl UsageLog {
    async fn record(&self, resolved: &ResolvedModel, usage: &TokenUsage) {
        roci_core::models::usage::log_usage(
            &self.store,
            &self.models_dev,
            roci_core::models::usage::UsageCall {
                category: self.category.clone(),
                session_id: self.session_id.clone(),
                provider: Some(resolved.provider.clone()),
                model: Some(resolved.model_id.clone()),
                usage: Some(usage.to_core()),
                reasoning_tokens: usage.reasoning_tokens.map(|n| i64::try_from(n).unwrap_or(i64::MAX)),
                audio_seconds: None,
            },
        )
        .await;
    }
}

/// One structured call.
pub struct StructuredCall<'a> {
    pub resolved: &'a ResolvedModel,
    pub model: &'a ProviderModel,
    pub instructions: String,
    pub prompt: String,
    pub schema: &'a Field,
    /// A shorter prompt for one more try when this one didn't fit the model; None gives up.
    pub shorter: Option<Arc<dyn Fn() -> Option<String> + Send + Sync>>,
}

/// What a structured call gives back: the reply read against the schema, and what it used.
#[derive(Debug, Clone, PartialEq)]
pub struct StructuredReply {
    pub output: Value,
    pub usage: TokenUsage,
}

/// The request's history with `message` after its leading system messages.
fn insert_after_system(request: &mut CompletionRequest, message: Message) {
    let at = request
        .chat_history
        .iter()
        .position(|m| !matches!(**m, Message::System { .. }))
        .unwrap_or(request.chat_history.len());
    request.chat_history.insert(at, Arc::new(message));
}

/// A reply's JSON read out of any code fences (`json` or none), trimmed.
pub fn extract_json(text: &str) -> &str {
    let text = text.strip_prefix("```").map_or(text, |rest| {
        let rest = rest.strip_prefix("json").unwrap_or(rest);
        let rest = rest.trim_start_matches(|c: char| c.is_whitespace() && c != '\n');
        rest.strip_prefix('\n').unwrap_or(rest)
    });
    let trimmed_end = text.trim_end();
    let text = trimmed_end
        .strip_suffix("```")
        .map_or(text, |rest| rest.strip_suffix('\n').unwrap_or(rest));
    text.trim()
}

/// A failed call: whether it didn't fit (for the shorter retry), and the error.
struct Failed {
    overflow: bool,
    error: Error,
}

impl From<Error> for Failed {
    fn from(error: Error) -> Self {
        Failed {
            overflow: matches!(error, Error::ContextTooLong(_)),
            error,
        }
    }
}

async fn ask(call: &StructuredCall<'_>, prompt: &str, schema_json: &Value) -> Result<(Value, TokenUsage), Failed> {
    let schema =
        rig_core::schemars::Schema::try_from(schema_json.clone()).map_err(|e| Error::InvalidInput(e.to_string()))?;
    let mut request = CompletionRequest::new(prompt)
        .preamble(call.instructions.clone())
        .output_schema(schema);
    let in_prompt = ignores_schema(call.resolved);
    if in_prompt {
        insert_after_system(
            &mut request,
            Message::system(crate::prompts::build_schema_in_prompt(schema_json)),
        );
    }
    let request = call.model.settings.apply(request);
    let reply = call.model.model.call(request).await.map_err(|error| Failed {
        overflow: is_context_overflow(&error),
        error: to_ai_error(error),
    })?;
    let usage = extract_token_usage(&reply.usage);
    let text = reply.text();
    let json = if in_prompt { extract_json(&text) } else { text.trim() };
    let output = serde_json::from_str(json).map_err(|e| Error::InvalidOutput(e.to_string()))?;
    Ok((output, usage))
}

/// The call's reply read against its schema, with its usage recorded in `log` (a call that failed reports none). A
/// prompt that didn't fit gets one more try with `call.shorter`.
pub async fn generate_structured(call: &StructuredCall<'_>, log: Option<&UsageLog>) -> Result<StructuredReply> {
    let schema_json = make_json_schema(call.schema);
    let first = ask(call, &call.prompt, &schema_json).await;
    let (output, usage) = match first {
        Ok(reply) => reply,
        Err(failed) => {
            let retry = if failed.overflow {
                call.shorter.as_ref().and_then(|shorter| shorter())
            } else {
                None
            };
            match retry {
                Some(prompt) => ask(call, &prompt, &schema_json).await.map_err(|f| f.error)?,
                None => return Err(failed.error),
            }
        }
    };
    if let Some(log) = log {
        log.record(call.resolved, &usage).await;
    }
    if !output.is_object() {
        return Err(Error::InvalidOutput(
            "The model replied without the fields asked for.".into(),
        ));
    }
    Ok(StructuredReply {
        output: read_reply(call.schema, &output),
        usage,
    })
}

/// The output of the titles & follow-ups call, defined once: only the fields a call asks for.
pub fn make_chat_extras_schema(want: ChatExtrasWant) -> Field {
    let title = Field::text().describe("2 to 6 words naming the conversation's specific subject, not the kind of request; sentence case, in the user's language; no quotes, no emoji, no ending punctuation.");
    let suggestions = Field::list(Field::line().describe("One follow-up, written as the user would type it."))
        .describe(&format!(
            "Exactly {} follow-ups.",
            crate::prompts::chat_extras::SUGGESTION_COUNT
        ));
    match (want.title, want.suggestions) {
        (true, true) => Field::object(vec![("title", title), ("suggestions", suggestions)]),
        (true, false) => Field::object(vec![("title", title)]),
        (false, _) => Field::object(vec![("suggestions", suggestions)]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::providers::ProviderModel;
    use rig_core::test_utils::{MockCompletionModel, MockTurn};
    use roci_core::models::registry::{ModelProvider, SavedModel};
    use serde_json::json;

    /// The JSON schemas zod wrote for the same definitions (`z.toJSONSchema(…, { target: 'draft-7' })`, made strict).
    const CHAT_EXTRAS_SCHEMA: &str = include_str!("structured/fixtures/chat_extras.json");
    const TITLE_SCHEMA: &str = include_str!("structured/fixtures/chat_title.json");

    fn resolved(provider: &str, server_app: Option<&str>) -> ResolvedModel {
        ResolvedModel {
            model_id: "m".into(),
            provider: provider.into(),
            api_key: String::new(),
            base_url: String::new(),
            model: SavedModel::new("m"),
            provider_config: ModelProvider {
                server_app: server_app.map(str::to_string),
                ..Default::default()
            },
        }
    }

    fn mock(turns: Vec<MockTurn>) -> (MockCompletionModel, ProviderModel) {
        let model = MockCompletionModel::from_turns(turns);
        let provider_model = ProviderModel {
            model: model.clone().into(),
            settings: Default::default(),
        };
        (model, provider_model)
    }

    #[test]
    fn chat_extras_schemas_are_the_ones_zod_wrote() {
        let both = make_json_schema(&make_chat_extras_schema(ChatExtrasWant {
            title: true,
            suggestions: true,
        }));
        assert_eq!(both.to_string(), CHAT_EXTRAS_SCHEMA.trim());
        let title = make_json_schema(&make_chat_extras_schema(ChatExtrasWant {
            title: true,
            suggestions: false,
        }));
        assert_eq!(title.to_string(), TITLE_SCHEMA.trim());
    }

    #[test]
    fn json_is_read_out_of_code_fences() {
        assert_eq!(extract_json("```json\n{\"a\":1}\n```"), "{\"a\":1}");
        assert_eq!(extract_json("```\n{\"a\":1}```"), "{\"a\":1}");
        assert_eq!(extract_json("  {\"a\":1}  "), "{\"a\":1}");
    }

    #[tokio::test]
    async fn a_reply_is_read_against_its_schema_with_its_schema_sent() {
        let (mock, model) = mock(vec![MockTurn::text(
            "{\"title\":\" Budget \",\"suggestions\":[\"More\", \"\"]}",
        )]);
        let resolved = resolved("openai", None);
        let schema = make_chat_extras_schema(ChatExtrasWant {
            title: true,
            suggestions: true,
        });
        let call = StructuredCall {
            resolved: &resolved,
            model: &model,
            instructions: "Name it.".into(),
            prompt: "Hi".into(),
            schema: &schema,
            shorter: None,
        };
        let reply = generate_structured(&call, None).await;
        assert_eq!(
            reply.map(|r| r.output).ok(),
            Some(json!({ "title": "Budget", "suggestions": ["More"] }))
        );
        let sent = mock.requests().remove(0);
        assert!(sent.output_schema.is_some());
        assert_eq!(sent.system_instructions(), Some("Name it."));
    }

    #[tokio::test]
    async fn a_server_that_ignores_schemas_gets_it_in_its_instructions_and_fenced_json_is_read() {
        let (mock, model) = mock(vec![MockTurn::text("```json\n{\"title\":\"Budget\"}\n```")]);
        let resolved = resolved("local:ollama", None);
        let schema = make_chat_extras_schema(ChatExtrasWant {
            title: true,
            suggestions: false,
        });
        let call = StructuredCall {
            resolved: &resolved,
            model: &model,
            instructions: "Name it.".into(),
            prompt: "Hi".into(),
            schema: &schema,
            shorter: None,
        };
        let reply = generate_structured(&call, None).await;
        assert_eq!(reply.map(|r| r.output).ok(), Some(json!({ "title": "Budget" })));
        let sent = mock.requests().remove(0);
        let system: Vec<String> = sent
            .chat_history
            .iter()
            .filter_map(|m| match &**m {
                Message::System { content } => Some(content.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(system[0], "Name it.");
        assert_eq!(
            system[1],
            format!(
                "Reply with only a JSON object, no other text, matching this JSON schema:\n{}",
                TITLE_SCHEMA.trim()
            )
        );
    }

    #[tokio::test]
    async fn a_prompt_that_did_not_fit_gets_one_shorter_try() {
        let overflow = MockTurn::provider_response_error(
            rig_core::http_client::StatusCode::BAD_REQUEST,
            "This model's maximum context length is 8192 tokens.",
            "req_1",
        );
        let (mock, model) = mock(vec![overflow, MockTurn::text("{\"title\":\"Short\"}")]);
        let resolved = resolved("openai", None);
        let schema = make_chat_extras_schema(ChatExtrasWant {
            title: true,
            suggestions: false,
        });
        let call = StructuredCall {
            resolved: &resolved,
            model: &model,
            instructions: String::new(),
            prompt: "long".into(),
            schema: &schema,
            shorter: Some(Arc::new(|| Some("short".to_string()))),
        };
        let reply = generate_structured(&call, None).await;
        assert_eq!(reply.map(|r| r.output).ok(), Some(json!({ "title": "Short" })));
        assert_eq!(mock.request_count(), 2);
    }

    #[tokio::test]
    async fn a_reply_without_json_is_invalid_output() {
        let (_, model) = mock(vec![MockTurn::text("Sorry, I can't.")]);
        let resolved = resolved("openai", None);
        let schema = make_chat_extras_schema(ChatExtrasWant {
            title: true,
            suggestions: false,
        });
        let call = StructuredCall {
            resolved: &resolved,
            model: &model,
            instructions: String::new(),
            prompt: "x".into(),
            schema: &schema,
            shorter: None,
        };
        let error = generate_structured(&call, None).await.err().map(|e| e.code());
        assert_eq!(error, Some("invalid_output"));
    }
}
