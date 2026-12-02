//! A chat model on this device as a Rig model over the in-process llama.cpp engine (`core::models::engine`): the request
//! (with tool calls and results) goes to the shim as OpenAI-style JSON, its events stream back as the reply's text and
//! tool calls, and its summary gives the usage. Stopping the stream ends generation on the device.

use std::marker::PhantomData;
use std::path::PathBuf;
use std::pin::Pin;
use std::task::{Context, Poll};

use futures::Stream;
use futures::channel::mpsc;
use rig_core::completion::options::{Mapping, OptionFields, OptionMap};
use rig_core::completion::{Accepts, AssistantContent, CompletionRequest, FinishReason, Message, ReplayTarget, Usage};
use rig_core::driver::{Exchange, Model, Opened, Opening, Transport};
use rig_core::error::{EncodeError, ProviderError};
use rig_core::message::{Api, DocumentData, ToolResultContent, UserContent};
use rig_core::operation::{Block, CallFragment, Completion, Finish};
use rig_core::streaming::UnknownPayload;
use rig_core::wire::document::{Reassemble, Serves};
use rig_core::wire::{Decoder, Descriptor, Flow, Mode, Out, Wire, WireEvent};
use roci_core::models::engine::{ModelFile, cancel_chat};
use roci_core::models::llama_server::ModelOptions as ModelTuning;
use roci_core::models::registry::sources::ON_DEVICE_PROVIDER;
use roci_core::models::{LocalEngine, ModelId};
use serde_json::{Map, Value, json};

/// What the engine loads: a downloaded catalog model, or a GGUF anywhere on disk (the CLI).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModelSource {
    Catalog(ModelId),
    File(ModelFile),
}

impl ModelSource {
    fn name(&self) -> String {
        match self {
            ModelSource::Catalog(id) => id.as_str().to_string(),
            ModelSource::File(file) => file
                .path
                .file_name()
                .map_or_else(|| file.path.display().to_string(), |n| n.to_string_lossy().into_owned()),
        }
    }
}

/// The chat model `source` on `engine`, with its tuning (Personalization › Model Tuning, by llama-server's names).
pub fn create_model(engine: LocalEngine, source: ModelSource, tuning: ModelTuning) -> Model<LocalWire, LocalRuntime> {
    let wire = LocalWire {
        model: source.name(),
        tuning,
    };
    Model::new(wire, LocalRuntime { engine, source })
}

/// The chat model in the GGUF file at `path`, untuned (the CLI's on-device chat).
pub fn create_model_from_file(engine: LocalEngine, path: impl Into<PathBuf>) -> Model<LocalWire, LocalRuntime> {
    create_model(engine, ModelSource::File(ModelFile::chat(path)), ModelTuning::default())
}

/// The shim's request and the context the model loads at.
#[derive(Debug, Clone, PartialEq)]
pub struct LocalRequest {
    /// OpenAI-style `messages`, `tools`, `json_schema`, sampling and `max_tokens`; `stream_id` is added when sent.
    pub body: Value,
    pub context_tokens: Option<u32>,
}

/// One step of the engine's reply: a shim event (`{"type":"text"}`, `{"type":"tool-call"}`), or its summary
/// (`promptTokens`, `completionTokens`, `cancelled`).
#[derive(Debug, Clone, PartialEq)]
pub enum LocalFrame {
    Event(Value),
    Done(Value),
}

/// The in-process wire: the request becomes the shim's JSON, its events become the reply.
#[derive(Debug, Clone, PartialEq)]
pub struct LocalWire {
    model: String,
    tuning: ModelTuning,
}

const API: Api = Api::from_static("llama.local");

impl ReplayTarget for LocalWire {
    fn api(&self) -> Api {
        API
    }

    fn provider(&self) -> &str {
        ON_DEVICE_PROVIDER
    }

    fn model(&self) -> &str {
        &self.model
    }

    /// Images reach the encoder, which refuses them as the app always did.
    fn accepts(&self, _model: &str) -> Accepts {
        Accepts::ALL
    }

    /// The engine takes its sampling from the model's tuning and the request's own temperature, top-p and cap; nothing
    /// else is sent.
    fn map_options(&self, _request: &CompletionRequest, fields: OptionFields<'_>) -> OptionMap {
        let omit = |set: bool| {
            if set {
                Mapping::Omit("the in-process engine takes no such option")
            } else {
                Mapping::Nothing
            }
        };
        OptionMap {
            reasoning: omit(fields.reasoning.is_some()),
            cache: omit(fields.cache.is_some()),
            service_tier: omit(fields.service_tier.is_some()),
            verbosity: omit(fields.verbosity.is_some()),
            parallel_tool_calls: omit(fields.parallel_tool_calls.is_some()),
            top_p: Mapping::of(fields.top_p, |_| Mapping::Omit("sent as the engine's own top_p")),
            seed: omit(fields.seed.is_some()),
            stop: Mapping::of_stop(fields.stop, |_| {
                Mapping::Omit("the engine stops at the model's own end")
            }),
            cache_key: Mapping::unrouted(fields.cache_key),
        }
    }

    fn states_finish_reason(&self) -> bool {
        false
    }

    fn catalog_priced(&self) -> bool {
        false
    }
}

impl Wire for LocalWire {
    type Op = Completion;
    type Payload = LocalRequest;
    type Frame = LocalFrame;
    type Event = LocalFrame;
    type Decoder<'id> = LocalDecoder<'id>;
    type Reassembler = LocalDocument;

    fn describe(&self) -> Descriptor<'_> {
        Descriptor::new(ON_DEVICE_PROVIDER)
            .model(self.model.as_str())
            .replay(self)
    }

    fn encode(&self, request: CompletionRequest, _mode: Mode) -> Result<LocalRequest, EncodeError> {
        Ok(LocalRequest {
            body: make_chat_body(&request, &self.tuning).map_err(EncodeError::request)?,
            context_tokens: self
                .tuning
                .get("ctx-size")
                .and_then(Value::as_u64)
                .and_then(|n| u32::try_from(n).ok()),
        })
    }

    fn decoder<'id>(&self) -> LocalDecoder<'id> {
        LocalDecoder::default()
    }
}

/// A message's text parts, joined.
fn read_user_text(content: &[UserContent]) -> String {
    content
        .iter()
        .filter_map(|part| match part {
            UserContent::Text(text) => Some(text.text.clone()),
            UserContent::Document(document) => match &document.data {
                DocumentData::Text(text) => Some(text.clone()),
                _ => None,
            },
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// A tool result's payload as text: its text, or its JSON written out.
fn read_tool_result_text(content: &[ToolResultContent]) -> String {
    content
        .iter()
        .filter_map(|part| match part {
            ToolResultContent::Text(text) => Some(text.text.clone()),
            ToolResultContent::Json { value } => Some(match value {
                Value::String(text) => text.clone(),
                value => value.to_string(),
            }),
            ToolResultContent::Image(_) => None,
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// One Rig message as OpenAI-style turns (a message of tool results carries one turn per result).
/// A request the shim can't take, with the reason.
type Refused = String;

fn make_turns(message: &Message) -> Result<Vec<Value>, Refused> {
    match message {
        Message::System { content } => Ok(vec![json!({ "role": "system", "content": content })]),
        Message::User { content } => {
            if content.iter().any(|part| matches!(part, UserContent::Image(_))) {
                return Err("This on-device model can't see images yet.".into());
            }
            let mut turns: Vec<Value> = content
                .iter()
                .filter_map(|part| match part {
                    UserContent::ToolResult(result) => Some(json!({
                        "role": "tool",
                        "content": read_tool_result_text(&result.content),
                        "tool_call_id": result.call.wire(),
                        "name": result.name.as_str(),
                    })),
                    _ => None,
                })
                .collect();
            let only_results =
                !turns.is_empty() && content.iter().all(|part| matches!(part, UserContent::ToolResult(_)));
            if !only_results {
                turns.push(json!({ "role": "user", "content": read_user_text(content) }));
            }
            Ok(turns)
        }
        Message::Assistant(turn) => {
            let text = turn
                .content
                .iter()
                .filter_map(|block| match block {
                    AssistantContent::Text(text) => Some(text.text.clone()),
                    _ => None,
                })
                .collect::<Vec<_>>()
                .join("\n\n");
            let calls: Vec<Value> = turn
                .content
                .iter()
                .filter_map(|block| match block {
                    AssistantContent::ToolCall(call) => Some(json!({
                        "id": call.id.wire(),
                        "type": "function",
                        "function": {
                            "name": call.function.name.as_str(),
                            "arguments": Value::Object(call.function.arguments.clone()).to_string(),
                        },
                    })),
                    _ => None,
                })
                .collect();
            let mut message = json!({ "role": "assistant", "content": text });
            if !calls.is_empty() {
                message["tool_calls"] = Value::Array(calls);
            }
            Ok(vec![message])
        }
    }
}

/// The request as the shim takes it: OpenAI-style messages and tools, the schema, the model's tuned sampling under the
/// request's own, and the reply's cap (the request's own, else the tuned length for a free reply; a reply in a fixed
/// format runs until it's complete).
pub fn make_chat_body(request: &CompletionRequest, tuning: &ModelTuning) -> Result<Value, Refused> {
    let mut messages = Vec::new();
    for message in &request.chat_history {
        messages.extend(make_turns(message)?);
    }
    let mut body = Map::new();
    body.insert("messages".into(), Value::Array(messages));
    if !request.tools.is_empty() {
        let tools: Vec<Value> = request
            .tools
            .iter()
            .map(|tool| {
                json!({ "type": "function", "function": {
                    "name": tool.name.as_str(), "description": tool.description, "parameters": tool.parameters,
                } })
            })
            .collect();
        body.insert("tools".into(), Value::Array(tools));
    }
    let fixed_format = request.output_schema.is_some();
    let tuned = |key: &str| tuning.get(key).filter(|v| !v.is_null()).cloned();
    let max_tokens = request
        .max_tokens
        .map(Value::from)
        .or_else(|| tuned("n-predict").filter(|n| !fixed_format && n.as_f64().is_some_and(|n| n >= 0.0)));
    let fields = [
        ("max_tokens", max_tokens),
        (
            "temperature",
            request.temperature.map(Value::from).or_else(|| tuned("temp")),
        ),
        (
            "top_p",
            request.options.top_p.map(Value::from).or_else(|| tuned("top-p")),
        ),
        ("top_k", tuned("top-k")),
        ("min_p", tuned("min-p")),
        ("repetition_penalty", tuned("repeat-penalty")),
        ("presence_penalty", tuned("presence-penalty")),
        ("frequency_penalty", tuned("frequency-penalty")),
        ("penalty_last_n", tuned("repeat-last-n")),
    ];
    for (name, value) in fields {
        if let Some(value) = value {
            body.insert(name.into(), value);
        }
    }
    // The schema holds from the first token: llama.cpp allows only tokens that keep the reply valid.
    if let Some(schema) = &request.output_schema {
        body.insert("json_schema".into(), schema.clone().to_value());
    }
    Ok(Value::Object(body))
}

/// The decoder of a local reply: text runs, each tool call whole, the summary as its end.
#[derive(Default)]
pub struct LocalDecoder<'id> {
    called_tools: bool,
    brand: PhantomData<fn(&'id ()) -> &'id ()>,
}

impl<'id> Decoder<'id, Completion, LocalFrame> for LocalDecoder<'id> {
    type Event = LocalFrame;

    fn classify(&self, frame: LocalFrame) -> WireEvent<LocalFrame> {
        WireEvent::Known(frame)
    }

    fn decode(&mut self, frame: LocalFrame, mut out: Out<'id, Completion>) -> Result<Flow, ProviderError> {
        match frame {
            LocalFrame::Event(event) => {
                match event["type"].as_str() {
                    Some("text") => {
                        out.run(Block::Text, event["text"].as_str().unwrap_or_default())?;
                    }
                    Some("tool-call") => {
                        out.end_run()?;
                        self.called_tools = true;
                        let index = out.fresh_index();
                        let arguments = match &event["arguments"] {
                            Value::String(text) => text.clone(),
                            other => other.to_string(),
                        };
                        out.fragment(
                            Some(index),
                            CallFragment {
                                id: event["id"].as_str(),
                                name: event["name"].as_str(),
                                arguments: Some(&arguments),
                            },
                        )?;
                        out.finish(index)?;
                    }
                    _ => out.unknown(UnknownPayload::new(event)),
                }
                Ok(Flow::More)
            }
            LocalFrame::Done(summary) => {
                out.end_run()?;
                let usage = Usage::new()
                    .input_tokens(summary["promptTokens"].as_u64())
                    .output_tokens(summary["completionTokens"].as_u64());
                let reason = if self.called_tools {
                    FinishReason::ToolCalls
                } else {
                    FinishReason::Stop
                };
                Ok(out.end(Finish {
                    usage,
                    reason: Some(reason),
                    ..Finish::default()
                }))
            }
        }
    }
}

/// The reply document: the engine's summary.
#[derive(Debug, Default)]
pub struct LocalDocument {
    summary: Option<Value>,
}

impl Serves<Completion> for LocalDocument {}

impl Reassemble<LocalFrame> for LocalDocument {
    fn absorb(&mut self, frame: &LocalFrame) {
        if let LocalFrame::Done(summary) = frame {
            self.summary = Some(summary.clone());
        }
    }

    fn finish(self) -> Value {
        self.summary.unwrap_or(Value::Null)
    }
}

/// The engine as the wire's transport.
#[derive(Clone)]
pub struct LocalRuntime {
    engine: LocalEngine,
    source: ModelSource,
}

/// A random stream id, so a stop reaches only this reply.
fn make_stream_id() -> u64 {
    uuid::Uuid::new_v4().as_u64_pair().0
}

impl Transport<LocalWire> for LocalRuntime {
    fn send(&self, payload: LocalRequest, _exchange: Exchange) -> Opening<LocalFrame> {
        let runtime = self.clone();
        Opening::new(async move {
            let stream_id = make_stream_id();
            let mut body = payload.body;
            body["stream_id"] = json!(stream_id);
            let (sender, receiver) = mpsc::unbounded();
            let events = sender.clone();
            let on_event = move |event: Value| {
                let _ = events.unbounded_send(Ok(LocalFrame::Event(event)));
            };
            let request = body.to_string();
            let context = payload.context_tokens;
            tokio::spawn(async move {
                let LocalRuntime { engine, source } = runtime;
                let result = match source {
                    ModelSource::Catalog(id) => engine.stream_chat(&id, context, request, on_event).await,
                    ModelSource::File(file) => engine.stream_chat_from_file(file, context, request, on_event).await,
                };
                let frame = result
                    .map(LocalFrame::Done)
                    .map_err(|error| ProviderError::Provider(error.to_string()));
                let _ = sender.unbounded_send(frame);
            });
            Ok(Opened::new(StopOnDrop {
                frames: receiver,
                stream_id,
                ended: false,
            }))
        })
    }
}

/// The reply's frames; dropped before the reply ended (Stop, a cancelled stream), it stops generation on the device.
struct StopOnDrop {
    frames: mpsc::UnboundedReceiver<Result<LocalFrame, ProviderError>>,
    stream_id: u64,
    ended: bool,
}

impl Stream for StopOnDrop {
    type Item = Result<LocalFrame, ProviderError>;

    fn poll_next(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        let this = self.get_mut();
        let next = Pin::new(&mut this.frames).poll_next(cx);
        if let Poll::Ready(item) = &next {
            this.ended = matches!(item, None | Some(Ok(LocalFrame::Done(_)) | Err(_)));
        }
        next
    }
}

impl Drop for StopOnDrop {
    fn drop(&mut self) {
        if !self.ended {
            cancel_chat(self.stream_id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rig_core::completion::ToolDefinition;
    use rig_core::message::{ToolCall, ToolFunction, ToolName};
    use rig_core::wire::decode_reply;

    fn wire(tuning: ModelTuning) -> LocalWire {
        LocalWire {
            model: "gemma".into(),
            tuning,
        }
    }

    #[test]
    fn the_request_becomes_the_shims_openai_style_body() {
        let name = ToolName::new("find").unwrap_or_else(|_| unreachable!());
        let call = ToolCall::from_wire("call_0", ToolFunction::new(name.clone(), json!({ "query": "budget" })));
        let request = CompletionRequest::new("And the date?")
            .preamble("Be brief.")
            .messages([
                Message::user("Find the budget"),
                Message::Assistant(rig_core::completion::AssistantMessage::new(vec![
                    AssistantContent::text("Looking."),
                    AssistantContent::ToolCall(call),
                ])),
            ])
            .tool(ToolDefinition::new(name, "Finds things", json!({ "type": "object" })));
        let tuning = ModelTuning::from([
            ("temp".to_string(), json!(0.7)),
            ("n-predict".to_string(), json!(512)),
            ("repeat-last-n".to_string(), json!(64)),
        ]);
        let body = make_chat_body(&request, &tuning).unwrap_or_default();
        let roles: Vec<&str> = body["messages"]
            .as_array()
            .map(|m| m.iter().filter_map(|m| m["role"].as_str()).collect())
            .unwrap_or_default();
        assert_eq!(roles.first(), Some(&"system"));
        assert!(roles.contains(&"assistant"));
        let assistant = body["messages"]
            .as_array()
            .and_then(|m| m.iter().find(|m| m["role"] == "assistant"))
            .cloned()
            .unwrap_or_default();
        assert_eq!(assistant["content"], "Looking.");
        assert_eq!(
            assistant["tool_calls"][0]["function"]["arguments"],
            "{\"query\":\"budget\"}"
        );
        assert_eq!(body["tools"][0]["function"]["name"], "find");
        assert_eq!(body["temperature"], 0.7);
        assert_eq!(body["max_tokens"], 512);
        assert_eq!(body["penalty_last_n"], 64);
    }

    #[test]
    fn a_fixed_format_runs_until_complete_and_images_are_refused() {
        let tuning = ModelTuning::from([("n-predict".to_string(), json!(512))]);
        let schema: rig_core::schemars::Schema = json!({ "type": "object" }).try_into().unwrap_or_default();
        let request = CompletionRequest::new("hi").output_schema(schema);
        let body = make_chat_body(&request, &tuning).unwrap_or_default();
        assert!(body.get("max_tokens").is_none());
        assert_eq!(body["json_schema"]["type"], "object");
        let image = Message::User {
            content: vec![UserContent::Image(rig_core::message::Image {
                data: rig_core::message::DocumentSourceKind::Raw(vec![1]),
                ..Default::default()
            })],
        };
        assert!(make_chat_body(&CompletionRequest::new(image), &tuning).is_err());
    }

    #[test]
    fn shim_events_become_text_tool_calls_and_usage() {
        let wire = wire(ModelTuning::default());
        let request = CompletionRequest::new("hi");
        let reply = decode_reply(
            &wire,
            &request,
            Mode::Streaming,
            [
                LocalFrame::Event(json!({ "type": "text", "text": "Let me " })),
                LocalFrame::Event(json!({ "type": "text", "text": "look." })),
                LocalFrame::Event(
                    json!({ "type": "tool-call", "id": "call_0", "name": "find", "arguments": "{\"query\":\"x\"}" }),
                ),
                LocalFrame::Done(json!({ "ok": true, "promptTokens": 40, "completionTokens": 9, "cancelled": false })),
            ],
        );
        let Ok(reply) = reply else {
            panic!("{reply:?}");
        };
        assert_eq!(reply.text(), "Let me look.");
        let calls: Vec<_> = reply.tool_calls().collect();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].function.name.as_str(), "find");
        assert_eq!(calls[0].function.arguments.get("query"), Some(&json!("x")));
        assert_eq!(reply.usage.input_tokens, Some(40));
        assert_eq!(reply.usage.output_tokens, Some(9));
        assert_eq!(reply.finish_reason(), Some(FinishReason::ToolCalls));
    }
}
