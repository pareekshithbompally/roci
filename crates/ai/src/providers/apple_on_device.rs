//! Apple's on-device model (FoundationModels), which only Swift can call: the trait the Mac app implements (ADR 0002)
//! and a Rig model over it, text only. A unary call is one generation (guided JSON when the request has a schema); a
//! stream is the native token stream through a sink. Each call carries a request id that cancels it; the 120 s limit is
//! kept here, in Rust.

use std::marker::PhantomData;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::{Context, Poll};
use std::time::Duration;

use futures::Stream;
use futures::channel::mpsc;
use rig_core::completion::options::{Mapping, OptionFields, OptionMap};
use rig_core::completion::{Accepts, AssistantContent, CompletionRequest, FinishReason, Message, ReplayTarget, Usage};
use rig_core::driver::{Exchange, Model, Opened, Opening, Transport};
use rig_core::error::{EncodeError, ProviderError};
use rig_core::message::{Api, UserContent};
use rig_core::operation::{Block, Completion, Finish};
use rig_core::wire::document::{Reassemble, Serves};
use rig_core::wire::{Decoder, Descriptor, Flow, Mode, Out, Wire, WireEvent};
use roci_core::models::registry::sources::{APPLE_INTELLIGENCE_MODEL, APPLE_INTELLIGENCE_PROVIDER};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::Error;

/// How long one generation or stream may run before it is stopped.
pub const GENERATE_TIMEOUT: Duration = Duration::from_secs(120);

/// Why Apple Intelligence can or can't run; `unsupported_system` when no implementation was given (the CLI, Linux).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppleAvailability {
    Available,
    DeviceNotEligible,
    AppleIntelligenceOff,
    ModelNotReady,
    UnsupportedSystem,
    Unknown,
}

/// What the on-device model can do now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct AppleModelStatus {
    pub availability: AppleAvailability,
    /// Context window in tokens; 0 when unavailable.
    pub context_tokens: u64,
}

/// What failed, as FoundationModels reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppleFailureKind {
    /// The prompt didn't fit; retry once with a shorter excerpt.
    ContextWindow,
    /// Apple's guardrails declined the content.
    Refused,
    Unavailable,
    Timeout,
    Failed,
}

impl AppleFailureKind {
    fn code(self) -> &'static str {
        match self {
            AppleFailureKind::ContextWindow => "context-window",
            AppleFailureKind::Refused => "refused",
            AppleFailureKind::Unavailable => "unavailable",
            AppleFailureKind::Timeout => "timeout",
            AppleFailureKind::Failed => "failed",
        }
    }
}

/// A failure the Mac app reports, with its detail.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct AppleFailure {
    pub kind: AppleFailureKind,
    pub detail: Option<String>,
}

/// Who wrote a turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppleRole {
    User,
    Assistant,
}

/// One text turn of a chat.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct AppleTurn {
    pub role: AppleRole,
    pub text: String,
}

/// A chat for the on-device model: instructions, then turns ending with the user's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct AppleChatRequest {
    pub instructions: String,
    pub turns: Vec<AppleTurn>,
}

/// Receives a streamed reply's pieces as FoundationModels writes them; false asks the stream to stop.
pub trait AppleTextSink: Send + Sync {
    fn send_piece(&self, piece: String) -> bool;
}

/// Apple's on-device language model, implemented by the Mac app. Calls block until done (they run off the async
/// runtime); `cancel` stops the call with that request id, even one not yet started.
pub trait AppleOnDeviceModel: Send + Sync {
    fn availability(&self) -> AppleAvailability;
    /// Context window in tokens.
    fn context_size(&self) -> u64;
    /// One generation; `schema` (JSON Schema text) makes it guided JSON output, none gives plain text.
    fn generate(
        &self,
        request_id: u64,
        instructions: String,
        prompt: String,
        schema: Option<String>,
    ) -> Result<String, AppleFailure>;
    /// Streams a chat reply's pieces to `sink`; returns once the last piece was sent.
    fn stream(
        &self,
        request_id: u64,
        request: AppleChatRequest,
        sink: Arc<dyn AppleTextSink>,
    ) -> Result<(), AppleFailure>;
    fn cancel(&self, request_id: u64);
}

/// The model's status; unsupported without an implementation.
pub fn read_status(model: Option<&dyn AppleOnDeviceModel>) -> AppleModelStatus {
    let Some(model) = model else {
        return AppleModelStatus {
            availability: AppleAvailability::UnsupportedSystem,
            context_tokens: 0,
        };
    };
    let availability = model.availability();
    let context_tokens = if availability == AppleAvailability::Available {
        model.context_size()
    } else {
        0
    };
    AppleModelStatus {
        availability,
        context_tokens,
    }
}

/// The model reads text only; a message of attachments alone has nothing to answer.
pub const TEXT_ONLY_ERROR: &str =
    "Apple Intelligence reads text only. Ask your question in words, or choose another Chat model.";

/// How an Apple failure travels through Rig: `apple-intelligence <code>: <detail>`.
const FAILURE_PREFIX: &str = "apple-intelligence ";

fn to_provider_error(failure: &AppleFailure) -> ProviderError {
    ProviderError::Provider(format!(
        "{FAILURE_PREFIX}{}: {}",
        failure.kind.code(),
        failure.detail.as_deref().unwrap_or_default()
    ))
}

/// The Apple failure a Rig error carries, by code.
fn find_failure_code(error: &ProviderError) -> Option<&str> {
    let ProviderError::Provider(message) = error else {
        return None;
    };
    message.strip_prefix(FAILURE_PREFIX)?.split(':').next()
}

/// Whether a call failed because the prompt didn't fit Apple's context window.
pub fn is_context_window_failure(error: &ProviderError) -> bool {
    find_failure_code(error) == Some(AppleFailureKind::ContextWindow.code())
}

/// An Apple failure as the crate's error; None for any other error.
pub(crate) fn to_apple_error(error: &ProviderError) -> Option<Error> {
    let code = find_failure_code(error)?;
    let message = error.to_string();
    Some(match code {
        "context-window" => Error::ContextTooLong(message),
        "unavailable" => Error::Core(roci_core::Error::Unavailable(message)),
        _ => super::unexplained(&message),
    })
}

/// Apple Intelligence as a Rig model over `apple`.
pub fn create_model(apple: Arc<dyn AppleOnDeviceModel>) -> Model<AppleWire, AppleRuntime> {
    Model::new(
        AppleWire,
        AppleRuntime {
            apple,
            limit: GENERATE_TIMEOUT,
        },
    )
}

/// What one call asks: a generation (unary) or a chat stream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppleCall {
    Generate {
        instructions: String,
        prompt: String,
        schema: Option<String>,
    },
    Stream(AppleChatRequest),
}

/// One step of the reply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppleFrame {
    Piece(String),
    Done,
}

/// The wire for Apple's model: text in, text out, no usage (Apple's session reports no token counts).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AppleWire;

const API: Api = Api::from_static("apple.foundation_models");

impl ReplayTarget for AppleWire {
    fn api(&self) -> Api {
        API
    }

    fn provider(&self) -> &str {
        APPLE_INTELLIGENCE_PROVIDER
    }

    fn model(&self) -> &str {
        APPLE_INTELLIGENCE_MODEL
    }

    fn accepts(&self, _model: &str) -> Accepts {
        Accepts::TEXT
    }

    fn map_options(&self, _request: &CompletionRequest, fields: OptionFields<'_>) -> OptionMap {
        let omit = |set: bool| {
            if set {
                Mapping::Omit("Apple's model takes no such option")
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
            top_p: omit(fields.top_p.is_some()),
            seed: omit(fields.seed.is_some()),
            stop: Mapping::of_stop(fields.stop, |_| Mapping::Omit("Apple's model takes no stop words")),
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

/// A message's text parts, joined.
fn read_text(message: &Message) -> String {
    let parts: Vec<String> = match message {
        Message::System { content } => vec![content.clone()],
        Message::User { content } => content
            .iter()
            .filter_map(|part| match part {
                UserContent::Text(text) => Some(text.text.clone()),
                _ => None,
            })
            .collect(),
        Message::Assistant(turn) => turn
            .content
            .iter()
            .filter_map(|block| match block {
                AssistantContent::Text(text) => Some(text.text.clone()),
                _ => None,
            })
            .collect(),
    };
    parts.join("\n\n")
}

/// The request as Apple's session takes it: instructions (system) + the conversation's text turns.
pub fn make_chat_request(request: &CompletionRequest) -> AppleChatRequest {
    let instructions = request
        .chat_history
        .iter()
        .filter(|m| matches!(***m, Message::System { .. }))
        .map(|m| read_text(m))
        .collect::<Vec<_>>()
        .join("\n\n");
    let turns = request
        .chat_history
        .iter()
        .filter_map(|m| {
            let role = match **m {
                Message::User { .. } => AppleRole::User,
                Message::Assistant(_) => AppleRole::Assistant,
                Message::System { .. } => return None,
            };
            Some(AppleTurn {
                role,
                text: read_text(m),
            })
        })
        .filter(|turn| !turn.text.is_empty())
        .collect();
    AppleChatRequest { instructions, turns }
}

impl Wire for AppleWire {
    type Op = Completion;
    type Payload = AppleCall;
    type Frame = AppleFrame;
    type Event = AppleFrame;
    type Decoder<'id> = AppleDecoder<'id>;
    type Reassembler = AppleDocument;

    fn describe(&self) -> Descriptor<'_> {
        Descriptor::new(APPLE_INTELLIGENCE_PROVIDER)
            .model(APPLE_INTELLIGENCE_MODEL)
            .replay(self)
    }

    fn encode(&self, request: CompletionRequest, mode: Mode) -> Result<AppleCall, EncodeError> {
        let chat = make_chat_request(&request);
        match mode {
            Mode::Unary => Ok(AppleCall::Generate {
                prompt: chat
                    .turns
                    .iter()
                    .map(|t| t.text.as_str())
                    .collect::<Vec<_>>()
                    .join("\n\n"),
                instructions: chat.instructions,
                schema: request.output_schema.map(|schema| schema.to_value().to_string()),
            }),
            Mode::Streaming => {
                if chat.turns.last().map(|t| t.role) != Some(AppleRole::User) {
                    return Err(EncodeError::request(TEXT_ONLY_ERROR));
                }
                Ok(AppleCall::Stream(chat))
            }
        }
    }

    fn decoder<'id>(&self) -> AppleDecoder<'id> {
        AppleDecoder::default()
    }
}

/// The decoder of an Apple reply: one text run, then the end.
#[derive(Default)]
pub struct AppleDecoder<'id> {
    brand: PhantomData<fn(&'id ()) -> &'id ()>,
}

impl<'id> Decoder<'id, Completion, AppleFrame> for AppleDecoder<'id> {
    type Event = AppleFrame;

    fn classify(&self, frame: AppleFrame) -> WireEvent<AppleFrame> {
        WireEvent::Known(frame)
    }

    fn decode(&mut self, frame: AppleFrame, mut out: Out<'id, Completion>) -> Result<Flow, ProviderError> {
        match frame {
            AppleFrame::Piece(piece) => {
                out.run(Block::Text, &piece)?;
                Ok(Flow::More)
            }
            AppleFrame::Done => {
                out.end_run()?;
                Ok(out.end(Finish {
                    usage: Usage::new(),
                    reason: Some(FinishReason::Stop),
                    ..Finish::default()
                }))
            }
        }
    }
}

/// The reply document: Apple's reply carries none of its own, so the text it ended with.
#[derive(Debug, Default)]
pub struct AppleDocument {
    text: String,
}

impl Serves<Completion> for AppleDocument {}

impl Reassemble<AppleFrame> for AppleDocument {
    fn absorb(&mut self, frame: &AppleFrame) {
        if let AppleFrame::Piece(piece) = frame {
            self.text.push_str(piece);
        }
    }

    fn finish(self) -> Value {
        serde_json::json!({ "text": self.text })
    }
}

/// The Mac app's model as the wire's transport.
#[derive(Clone)]
pub struct AppleRuntime {
    apple: Arc<dyn AppleOnDeviceModel>,
    /// How long a call may run (`GENERATE_TIMEOUT`).
    limit: Duration,
}

type FrameSender = mpsc::UnboundedSender<Result<AppleFrame, ProviderError>>;

/// Sends each piece on as a frame; once the reply is dropped it asks the stream to stop.
struct ChannelSink {
    frames: FrameSender,
}

impl AppleTextSink for ChannelSink {
    fn send_piece(&self, piece: String) -> bool {
        self.frames.unbounded_send(Ok(AppleFrame::Piece(piece))).is_ok()
    }
}

/// A random request id, so a cancel reaches only this call.
fn make_request_id() -> u64 {
    uuid::Uuid::new_v4().as_u64_pair().0
}

/// Runs `call` off the async runtime within the time limit; past it, the call is cancelled and fails as a timeout.
async fn run_within_limit<T: Send + 'static>(
    apple: Arc<dyn AppleOnDeviceModel>,
    request_id: u64,
    limit: Duration,
    call: impl FnOnce(&dyn AppleOnDeviceModel) -> Result<T, AppleFailure> + Send + 'static,
) -> Result<T, AppleFailure> {
    let running = Arc::clone(&apple);
    let work = tokio::task::spawn_blocking(move || call(running.as_ref()));
    match tokio::time::timeout(limit, work).await {
        Ok(Ok(result)) => result,
        Ok(Err(error)) => Err(AppleFailure {
            kind: AppleFailureKind::Failed,
            detail: Some(error.to_string()),
        }),
        Err(_) => {
            apple.cancel(request_id);
            Err(AppleFailure {
                kind: AppleFailureKind::Timeout,
                detail: None,
            })
        }
    }
}

impl AppleRuntime {
    fn open(&self, call: AppleCall) -> Opened<AppleFrame> {
        let limit = self.limit;
        let request_id = make_request_id();
        let (sender, receiver) = mpsc::unbounded();
        let apple = Arc::clone(&self.apple);
        tokio::spawn(async move {
            let result = match call {
                AppleCall::Generate {
                    instructions,
                    prompt,
                    schema,
                } => run_within_limit(apple, request_id, limit, move |model| {
                    model.generate(request_id, instructions, prompt, schema)
                })
                .await
                .map(|text| {
                    let _ = sender.unbounded_send(Ok(AppleFrame::Piece(text)));
                }),
                AppleCall::Stream(chat) => {
                    let sink: Arc<dyn AppleTextSink> = Arc::new(ChannelSink { frames: sender.clone() });
                    run_within_limit(apple, request_id, limit, move |model| {
                        model.stream(request_id, chat, sink)
                    })
                    .await
                }
            };
            let last = result.map(|()| AppleFrame::Done).map_err(|f| to_provider_error(&f));
            let _ = sender.unbounded_send(last);
        });
        Opened::new(CancelOnDrop {
            frames: receiver,
            apple: Arc::clone(&self.apple),
            request_id,
            ended: AtomicBool::new(false),
        })
    }
}

impl Transport<AppleWire> for AppleRuntime {
    fn send(&self, call: AppleCall, _exchange: Exchange) -> Opening<AppleFrame> {
        Opening::ready(self.open(call))
    }
}

/// The reply's frames; dropped before the reply ended (Stop), it stops generation on the device.
struct CancelOnDrop {
    frames: mpsc::UnboundedReceiver<Result<AppleFrame, ProviderError>>,
    apple: Arc<dyn AppleOnDeviceModel>,
    request_id: u64,
    ended: AtomicBool,
}

impl Stream for CancelOnDrop {
    type Item = Result<AppleFrame, ProviderError>;

    fn poll_next(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        let this = self.get_mut();
        let next = Pin::new(&mut this.frames).poll_next(cx);
        if let Poll::Ready(None | Some(Ok(AppleFrame::Done) | Err(_))) = &next {
            this.ended.store(true, Ordering::Relaxed);
        }
        next
    }
}

impl Drop for CancelOnDrop {
    fn drop(&mut self) {
        if !self.ended.load(Ordering::Relaxed) {
            self.apple.cancel(self.request_id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use parking_lot::Mutex;

    /// A fake on-device model: answers with fixed text, or streams pieces, or hangs until cancelled.
    #[derive(Default)]
    struct FakeApple {
        hang: bool,
        cancelled: Mutex<Vec<u64>>,
        generated: Mutex<Vec<(String, String, Option<String>)>>,
    }

    impl AppleOnDeviceModel for FakeApple {
        fn availability(&self) -> AppleAvailability {
            AppleAvailability::Available
        }

        fn context_size(&self) -> u64 {
            4096
        }

        fn generate(
            &self,
            request_id: u64,
            instructions: String,
            prompt: String,
            schema: Option<String>,
        ) -> Result<String, AppleFailure> {
            self.generated.lock().push((instructions, prompt, schema));
            if self.hang {
                while !self.cancelled.lock().contains(&request_id) {
                    std::thread::sleep(Duration::from_millis(5));
                }
                return Err(AppleFailure {
                    kind: AppleFailureKind::Failed,
                    detail: Some("cancelled".into()),
                });
            }
            Ok("{\"title\":\"Budget\"}".into())
        }

        fn stream(
            &self,
            _request_id: u64,
            request: AppleChatRequest,
            sink: Arc<dyn AppleTextSink>,
        ) -> Result<(), AppleFailure> {
            if request.instructions.contains("too long") {
                return Err(AppleFailure {
                    kind: AppleFailureKind::ContextWindow,
                    detail: None,
                });
            }
            for piece in ["Hel", "lo"] {
                if !sink.send_piece(piece.into()) {
                    break;
                }
            }
            Ok(())
        }

        fn cancel(&self, request_id: u64) {
            self.cancelled.lock().push(request_id);
        }
    }

    #[tokio::test]
    async fn a_unary_call_is_one_guided_generation() {
        let apple = Arc::new(FakeApple::default());
        let model = create_model(apple.clone());
        let schema: rig_core::schemars::Schema = serde_json::json!({ "type": "object" }).try_into().unwrap_or_default();
        let request = CompletionRequest::new("Summarize")
            .preamble("You summarize.")
            .output_schema(schema);
        let reply = model.call(request).await;
        assert_eq!(reply.map(|r| r.text()).ok().as_deref(), Some("{\"title\":\"Budget\"}"));
        let generated = apple.generated.lock().clone();
        assert_eq!(generated[0].0, "You summarize.");
        assert_eq!(generated[0].1, "Summarize");
        assert_eq!(generated[0].2.as_deref(), Some("{\"type\":\"object\"}"));
    }

    #[tokio::test]
    async fn a_stream_is_the_native_pieces() {
        let model = create_model(Arc::new(FakeApple::default()));
        let streamed = model.stream(CompletionRequest::new("Hi"));
        let Ok(streamed) = streamed else {
            panic!("no stream");
        };
        let reply = streamed.finish().await;
        assert_eq!(reply.map(|r| r.text()).ok().as_deref(), Some("Hello"));
    }

    #[tokio::test]
    async fn a_context_window_failure_is_context_too_long() {
        let model = create_model(Arc::new(FakeApple::default()));
        let Ok(streamed) = model.stream(CompletionRequest::new("Hi").preamble("too long")) else {
            panic!("no stream");
        };
        let error = streamed.finish().await.err();
        assert!(error.as_ref().is_some_and(is_context_window_failure));
        assert_eq!(
            error.map(|e| crate::providers::to_ai_error(e).code()),
            Some("context_too_long")
        );
    }

    #[tokio::test]
    async fn a_stream_needs_a_users_words_last() {
        let model = create_model(Arc::new(FakeApple::default()));
        let request = CompletionRequest::new(Message::Assistant(rig_core::completion::AssistantMessage::new(vec![
            AssistantContent::text("Earlier answer"),
        ])));
        assert!(model.stream(request).is_err());
    }

    #[tokio::test]
    async fn a_generation_past_the_limit_is_cancelled_and_times_out() {
        let apple = Arc::new(FakeApple {
            hang: true,
            ..FakeApple::default()
        });
        let runtime = AppleRuntime {
            apple: apple.clone(),
            limit: Duration::from_millis(50),
        };
        let reply = Model::new(AppleWire, runtime).call(CompletionRequest::new("x")).await;
        let error = reply.err().map(|e| e.to_string()).unwrap_or_default();
        assert!(error.contains("apple-intelligence timeout"), "{error}");
        assert_eq!(apple.cancelled.lock().len(), 1);
    }

    #[test]
    fn status_is_unsupported_without_an_implementation() {
        assert_eq!(read_status(None).availability, AppleAvailability::UnsupportedSystem);
        let fake = FakeApple::default();
        assert_eq!(read_status(Some(&fake)).context_tokens, 4096);
    }
}
