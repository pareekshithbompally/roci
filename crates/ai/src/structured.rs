//! Structured output: the one way every job that wants fields back asks a model (meeting analysis, a chat's title and
//! follow-ups). The schema it is given and its reply is read against come from one definition (`schema`); every provider
//! holds the reply to that schema (cloud APIs natively, local servers and on-device models through schema-constrained
//! decoding, and a model whose replies drift from it with the schema in its instructions too); the reply's JSON is read
//! wherever it sits in the text (fences, a sentence around it); a reply that isn't the JSON asked for gets one more try
//! with the schema in the instructions; a prompt that didn't fit gets one shorter try; and the usage of every reply
//! received is recorded.

pub mod analysis;
pub mod schema;

use std::sync::Arc;

use rig_core::completion::{CompletionRequest, Message};
use rig_core::structured_output::json_in_text;
use serde_json::Value;

use crate::providers::{ProviderModel, TokenUsage, extract_token_usage, is_context_overflow, to_ai_error};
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

/// Where a call's usage is recorded: its category (`chat`, `summary`, `image` …), the meeting or chat it belongs to,
/// and the provider and model that answered.
#[derive(Clone)]
pub struct UsageLog {
    pub store: roci_core::store::Store,
    pub models_dev: roci_core::models::ModelsDev,
    pub category: String,
    pub session_id: Option<String>,
    pub provider: String,
    pub model: String,
}

impl UsageLog {
    async fn record(&self, usage: &TokenUsage) {
        roci_core::models::usage::log_usage(
            &self.store,
            &self.models_dev,
            roci_core::models::usage::UsageCall {
                category: self.category.clone(),
                session_id: self.session_id.clone(),
                provider: Some(self.provider.clone()),
                model: Some(self.model.clone()),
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

/// A failed call: what to try next (a shorter prompt for one that didn't fit, the schema in the instructions for a reply
/// that wasn't the JSON asked for), and the error.
struct Failed {
    overflow: bool,
    unreadable: bool,
    error: Error,
}

impl From<Error> for Failed {
    fn from(error: Error) -> Self {
        Failed {
            overflow: matches!(error, Error::ContextTooLong(_)),
            unreadable: matches!(error, Error::InvalidOutput(_)),
            error,
        }
    }
}

/// One call. `schema_in_prompt`: the schema goes into the instructions as well as the request.
async fn ask(
    call: &StructuredCall<'_>,
    prompt: &str,
    schema_json: &Value,
    schema_in_prompt: bool,
) -> Result<(Value, TokenUsage), Failed> {
    let schema =
        rig_core::schemars::Schema::try_from(schema_json.clone()).map_err(|e| Error::InvalidInput(e.to_string()))?;
    let mut request = CompletionRequest::new(prompt)
        .preamble(call.instructions.clone())
        .output_schema(schema);
    if schema_in_prompt {
        insert_after_system(
            &mut request,
            Message::system(crate::prompts::build_schema_in_prompt(schema_json)),
        );
    }
    let request = call.model.settings.apply(request);
    let reply = call.model.model.call(request).await.map_err(|error| Failed {
        overflow: is_context_overflow(&error),
        unreadable: false,
        error: to_ai_error(error),
    })?;
    let usage = extract_token_usage(&reply.usage);
    let output: Value = json_in_text(&reply.text()).map_err(|e| Error::InvalidOutput(e.to_string()))?;
    if !output.is_object() {
        return Err(Error::InvalidOutput("The model replied without the fields asked for.".into()).into());
    }
    Ok((output, usage))
}

/// The call's reply read against its schema, with its usage recorded in `log` (a call that failed reports none). A
/// prompt that didn't fit gets one more try with `call.shorter`; a reply that wasn't the JSON asked for, one more try with
/// the schema in the instructions.
pub async fn generate_structured(call: &StructuredCall<'_>, log: Option<&UsageLog>) -> Result<StructuredReply> {
    let schema_json = make_json_schema(call.schema);
    let in_prompt = call.model.schema_in_prompt;
    let (output, usage) = match ask(call, &call.prompt, &schema_json, in_prompt).await {
        Ok(reply) => reply,
        Err(failed) if failed.overflow => match call.shorter.as_ref().and_then(|shorter| shorter()) {
            Some(prompt) => ask(call, &prompt, &schema_json, in_prompt).await.map_err(|f| f.error)?,
            None => return Err(failed.error),
        },
        Err(failed) if failed.unreadable => {
            tracing::warn!("Structured reply unreadable, asking again with the schema in the instructions");
            ask(call, &call.prompt, &schema_json, true).await.map_err(|f| f.error)?
        }
        Err(failed) => return Err(failed.error),
    };
    if let Some(log) = log {
        log.record(&usage).await;
    }
    Ok(StructuredReply {
        output: read_reply(call.schema, &output),
        usage,
    })
}

/// The output of the titles & follow-ups call, defined once: only the fields a call asks for.
pub fn make_chat_extras_schema(want: ChatExtrasWant) -> Field {
    let title = Field::text().describe("At most 7 words naming the conversation's specific subject, a complete phrase, not the kind of request; sentence case, in the user's language; no quotes, no emoji, no ending punctuation.");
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
    use serde_json::json;

    /// The JSON schemas zod wrote for the same definitions (`z.toJSONSchema(…, { target: 'draft-7' })`, made strict).
    const CHAT_EXTRAS_SCHEMA: &str = include_str!("structured/fixtures/chat_extras.json");
    const TITLE_SCHEMA: &str = include_str!("structured/fixtures/chat_title.json");

    /// A mock model; `schema_in_prompt` as a provider whose replies drift from a schema (Ollama) is created.
    fn mock(turns: Vec<MockTurn>, schema_in_prompt: bool) -> (MockCompletionModel, ProviderModel) {
        let model = MockCompletionModel::from_turns(turns);
        let provider_model = ProviderModel {
            model: model.clone().into(),
            settings: Default::default(),
            schema_in_prompt,
        };
        (model, provider_model)
    }

    /// The system messages a request carried.
    fn system_messages(request: &CompletionRequest) -> Vec<String> {
        request
            .chat_history
            .iter()
            .filter_map(|m| match &**m {
                Message::System { content } => Some(content.clone()),
                _ => None,
            })
            .collect()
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

    #[tokio::test]
    async fn a_reply_is_read_against_its_schema_with_its_schema_sent() {
        let (mock, model) = mock(
            vec![MockTurn::text(
                "{\"title\":\" Budget \",\"suggestions\":[\"More\", \"\"]}",
            )],
            false,
        );
        let schema = make_chat_extras_schema(ChatExtrasWant {
            title: true,
            suggestions: true,
        });
        let call = StructuredCall {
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
    async fn a_model_that_drifts_from_schemas_gets_it_in_its_instructions_and_json_is_read_out_of_prose() {
        let (mock, model) = mock(
            vec![MockTurn::text("Here it is:\n```json\n{\"title\":\"Budget\"}\n```")],
            true,
        );
        let schema = make_chat_extras_schema(ChatExtrasWant {
            title: true,
            suggestions: false,
        });
        let call = StructuredCall {
            model: &model,
            instructions: "Name it.".into(),
            prompt: "Hi".into(),
            schema: &schema,
            shorter: None,
        };
        let reply = generate_structured(&call, None).await;
        assert_eq!(reply.map(|r| r.output).ok(), Some(json!({ "title": "Budget" })));
        let system = system_messages(&mock.requests().remove(0));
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
        let (mock, model) = mock(vec![overflow, MockTurn::text("{\"title\":\"Short\"}")], false);
        let schema = make_chat_extras_schema(ChatExtrasWant {
            title: true,
            suggestions: false,
        });
        let call = StructuredCall {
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

    /// A reply that isn't the JSON asked for gets one more try with the schema in the instructions; a second such reply
    /// is invalid output.
    #[tokio::test]
    async fn an_unreadable_reply_is_asked_again_with_the_schema_in_the_instructions() {
        let schema = make_chat_extras_schema(ChatExtrasWant {
            title: true,
            suggestions: false,
        });
        let ask = |model| StructuredCall {
            model,
            instructions: "Name it.".into(),
            prompt: "x".into(),
            schema: &schema,
            shorter: None,
        };
        let (first, model) = mock(
            vec![
                MockTurn::text("Sorry, I can't."),
                MockTurn::text("{\"title\":\"Budget\"}"),
            ],
            false,
        );
        let reply = generate_structured(&ask(&model), None).await;
        assert_eq!(reply.map(|r| r.output).ok(), Some(json!({ "title": "Budget" })));
        let requests = first.requests();
        assert_eq!(system_messages(&requests[0]).len(), 1);
        assert_eq!(system_messages(&requests[1]).len(), 2);

        let (_, model) = mock(vec![MockTurn::text("Sorry."), MockTurn::text("Still no.")], false);
        let error = generate_structured(&ask(&model), None).await.err().map(|e| e.code());
        assert_eq!(error, Some("invalid_output"));
    }
}
