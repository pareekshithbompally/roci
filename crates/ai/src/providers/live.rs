//! Live transcription over Rig's WebSocket: one session for every provider, each of which says only how its own messages read.

use std::sync::Arc;
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use futures::future::BoxFuture;
use parking_lot::Mutex;
use rig_core::error::ProviderError;
use rig_core::http_client::{NoBody, Request};
use rig_core::ws_client::{
    BoxedWebSocketConnection, CloseFrame, ConnectOptions, Frame, WebSocketClientExt, WebSocketConnection, websocket_url,
};
use rig_tungstenite::TungsteniteClient;
use roci_core::transcription::LiveText;
use roci_core::transcription::adapters::CloudSession;
use roci_core::transcription::audio::{SAMPLE_RATE, StreamResampler};
use serde::de::DeserializeOwned;
use serde_json::Value;
use tokio::sync::{Notify, mpsc};

use super::audio::to_audio_error;
use crate::{Error, Result};

/// How long a stream keeps one session: under the hour the providers allow, except where one says less.
pub(crate) const SESSION_LIMIT: Duration = Duration::from_secs(50 * 60);
/// Connecting and setting up take a moment; recording waits for it, so not longer than this.
const OPEN_TIMEOUT: Duration = Duration::from_secs(5);
/// The final words come moments after a turn ends.
const FINAL_TIMEOUT: Duration = Duration::from_secs(20);
/// How long a turn that ended without its final words waits for them.
const LATE_WORDS: Duration = Duration::from_secs(1);
/// A paused recording sends silence this often: the strictest provider hangs up after 12 s without a message.
const KEEP_ALIVE: Duration = Duration::from_secs(5);
/// Audio goes in messages of a tenth of a second, a length every provider takes.
const MESSAGES_PER_SECOND: u32 = 10;

/// What one provider's live transcription is told and says; `LiveSession` does the rest.
pub(crate) trait LiveProtocol: Send + Sync {
    /// The rate it takes 16-bit mono PCM at.
    fn pcm_rate(&self) -> u32 {
        SAMPLE_RATE
    }

    /// The first message; None: the address says it all.
    fn make_setup(&self) -> Option<Value> {
        None
    }

    /// The server speaks before it takes the setup.
    fn speaks_first(&self) -> bool {
        false
    }

    /// The server says when it is ready (`Transcript::mark_ready`); else it is once connected.
    fn greets(&self) -> bool {
        true
    }

    /// One message of audio.
    fn make_audio(&self, pcm: Vec<u8>) -> Frame {
        Frame::Binary(pcm.into())
    }

    /// Goes before a turn's first audio.
    fn make_turn_start(&self) -> Option<Value> {
        None
    }

    /// Goes after a turn's last audio: its final words are due.
    fn make_turn_end(&self) -> Value;

    /// Asks for everything still due, after which the server hangs up; None: each ended turn is answered once.
    fn make_goodbye(&self) -> Option<Value> {
        None
    }

    /// Takes what the server said into `transcript`; its refusal is the error.
    fn read_message(&self, message: &str, transcript: &mut Transcript) -> Result<()>;
}

/// A provider's session, ready to open.
pub(crate) struct LiveSetup {
    pub(crate) request: Request<NoBody>,
    pub(crate) protocol: Arc<dyn LiveProtocol>,
}

/// The request that opens a session: `path` under the provider's `base_url`, its settings as `params`, its key in `header`.
pub(crate) fn make_live_request(
    base_url: &str,
    path: &str,
    params: &[(&str, String)],
    header: (&str, &str),
) -> Result<Request<NoBody>> {
    let address = websocket_url(base_url, path).map_err(to_session_error)?;
    let address =
        reqwest::Url::parse_with_params(&address, params).map_err(|error| Error::InvalidInput(error.to_string()))?;
    Request::get(address.as_str())
        .header(header.0, header.1)
        .body(NoBody)
        .map_err(|error| to_session_error(error.into()))
}

/// One turn's words: final once finished.
struct Turn {
    /// The provider's name for it; None where turns only come one after another.
    id: Option<String>,
    words: String,
    finished: bool,
}

/// What a session has heard, its turns in the order spoken.
#[derive(Default)]
pub(crate) struct Transcript {
    turns: Vec<Turn>,
    is_ready: bool,
    /// Turns this side ended and the server hasn't answered.
    owed: usize,
    /// Turns whose final words came before their end, and whose end came before their words (`settle_words`, `end_turn`).
    unended: usize,
    unheard: usize,
    said_goodbye: bool,
    /// The connection is gone, and why when it wasn't asked to.
    is_over: bool,
    failure: Option<Error>,
}

impl Transcript {
    pub(crate) fn mark_ready(&mut self) {
        self.is_ready = true;
    }

    /// The turn `id`, in its place: the server names each one before the next begins.
    fn get_turn(&mut self, id: Option<&str>) -> &mut Turn {
        let is_same = |turn: &Turn| turn.id.as_deref() == id && (id.is_some() || !turn.finished);
        let index = self.turns.iter().position(is_same).unwrap_or_else(|| {
            self.turns.push(Turn {
                id: id.map(str::to_owned),
                words: String::new(),
                finished: false,
            });
            self.turns.len() - 1
        });
        &mut self.turns[index]
    }

    /// The turn `id` has its place, before any of its words.
    pub(crate) fn name_turn(&mut self, id: &str) {
        self.get_turn(Some(id));
    }

    /// More words of the turn `id`, else of the open one.
    pub(crate) fn add_words(&mut self, id: Option<&str>, words: &str) {
        self.get_turn(id).words.push_str(words);
    }

    /// All the open turn's words so far.
    pub(crate) fn replace_words(&mut self, words: String) {
        self.get_turn(None).words = words;
    }

    /// A turn's final words: the turn `id`'s, else the open one's.
    pub(crate) fn settle_turn(&mut self, id: Option<&str>, words: String) {
        let turn = self.get_turn(id);
        turn.words = words;
        turn.finished = true;
        self.answer_turn();
    }

    /// The open turn's words so far are its final ones; it has none when nothing was said.
    pub(crate) fn finish_turn(&mut self) {
        if let Some(turn) = self.turns.iter_mut().find(|turn| !turn.finished) {
            turn.finished = true;
        }
        self.answer_turn();
    }

    /// The server has nothing more to say about the oldest turn it owes.
    fn answer_turn(&mut self) {
        self.owed = self.owed.saturating_sub(1);
    }

    /// The open turn's final words, where its end is a message of its own (`end_turn`): the two are one answer.
    pub(crate) fn settle_words(&mut self, words: String) {
        self.settle_turn(None, words);
        match self.unheard.checked_sub(1) {
            Some(left) => self.unheard = left,
            None => self.unended += 1,
        }
    }

    /// The open turn is over; its final words may still come.
    pub(crate) fn end_turn(&mut self) {
        match self.unended.checked_sub(1) {
            Some(left) => self.unended = left,
            None => self.unheard += 1,
        }
    }

    /// Every turn still owed has ended, so only late words can come.
    fn awaits_late_words(&self) -> bool {
        self.owed > 0 && self.owed <= self.unheard
    }

    /// The late words didn't come: what was heard of those turns is final.
    fn give_up_late_words(&mut self) {
        for _ in 0..std::mem::take(&mut self.unheard) {
            self.finish_turn();
        }
    }

    /// Settled up to the first turn still being heard, so settled text only grows.
    pub(crate) fn read_text(&self) -> LiveText {
        let settled = self.turns.iter().take_while(|turn| turn.finished).count();
        LiveText {
            committed: join_words(&self.turns[..settled]),
            tentative: join_words(&self.turns[settled..]),
        }
    }

    /// Why nothing more can be sent; None while the session is open.
    fn take_failure(&mut self) -> Option<Error> {
        self.is_over
            .then(|| self.failure.take().unwrap_or_else(|| to_closing_error(None)))
    }

    /// The final words once the server has said them all; None until then.
    fn take_final(&mut self) -> Option<Result<String>> {
        let has_all = if self.said_goodbye {
            self.is_over && self.failure.is_none()
        } else {
            self.owed == 0
        };
        if has_all {
            return Some(Ok(self.read_text().committed));
        }
        self.take_failure().map(Err)
    }
}

/// The turns' words, each turn's after a space.
fn join_words(turns: &[Turn]) -> String {
    let words = turns.iter().map(|turn| turn.words.trim());
    words
        .filter(|words| !words.is_empty())
        .flat_map(|words| [" ", words])
        .collect()
}

#[derive(Default)]
struct Shared {
    transcript: Mutex<Transcript>,
    /// Something was heard, or the session is over.
    changed: Notify,
}

/// Audio on its way out: resampled, then cut into messages.
struct Feeder {
    rate: u32,
    /// None: the provider takes the app's own rate.
    resampler: Option<StreamResampler>,
    waiting: Vec<f32>,
    in_turn: bool,
}

impl Feeder {
    fn new(rate: u32) -> Result<Self> {
        Ok(Self {
            rate,
            resampler: make_resampler(rate)?,
            waiting: Vec::new(),
            in_turn: false,
        })
    }

    /// The next audio → the whole messages ready to go.
    fn push(&mut self, pcm: &[f32]) -> Result<Vec<Vec<u8>>> {
        match &mut self.resampler {
            Some(resampler) => self.waiting.extend(resampler.push(pcm)?),
            None => self.waiting.extend_from_slice(pcm),
        }
        Ok(self.take_messages())
    }

    /// The turn's audio is over → its last messages, the end filled with silence.
    fn flush(&mut self) -> Result<Vec<Vec<u8>>> {
        if let Some(resampler) = std::mem::replace(&mut self.resampler, make_resampler(self.rate)?) {
            self.waiting.extend(resampler.finish()?);
        }
        let whole = self.waiting.len().next_multiple_of(count_message_samples(self.rate));
        self.waiting.resize(whole, 0.0);
        Ok(self.take_messages())
    }

    fn take_messages(&mut self) -> Vec<Vec<u8>> {
        let size = count_message_samples(self.rate);
        let whole = self.waiting.len() / size * size;
        let ready: Vec<f32> = self.waiting.drain(..whole).collect();
        ready.chunks(size).map(encode_pcm).collect()
    }
}

fn make_resampler(rate: u32) -> Result<Option<StreamResampler>> {
    let resampler = (rate != SAMPLE_RATE).then(|| StreamResampler::new(SAMPLE_RATE, rate));
    Ok(resampler.transpose()?)
}

const fn count_message_samples(rate: u32) -> usize {
    (rate / MESSAGES_PER_SECOND) as usize
}

/// Samples as 16-bit little-endian PCM.
fn encode_pcm(samples: &[f32]) -> Vec<u8> {
    let scaled = samples
        .iter()
        .map(|s| (s.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16);
    scaled.flat_map(i16::to_le_bytes).collect()
}

/// PCM as the providers with JSON audio messages take it.
pub(crate) fn encode_base64(pcm: &[u8]) -> String {
    STANDARD.encode(pcm)
}

pub(crate) fn make_message(message: &Value) -> Frame {
    Frame::Text(message.to_string())
}

/// A server's message as `T`.
pub(crate) fn parse_message<T: DeserializeOwned>(message: &str) -> Result<T> {
    serde_json::from_str(message).map_err(|error| Error::InvalidOutput(error.to_string()))
}

/// One open session. Its task owns the socket, and closes it once this is dropped.
pub(crate) struct LiveSession {
    protocol: Arc<dyn LiveProtocol>,
    outbox: mpsc::UnboundedSender<Frame>,
    feeder: Mutex<Feeder>,
    shared: Arc<Shared>,
}

impl LiveSession {
    pub(crate) async fn open(setup: LiveSetup) -> Result<Self> {
        let LiveSetup { request, protocol } = setup;
        let mut transcript = Transcript::default();
        let opening = connect(request, protocol.as_ref(), &mut transcript);
        let socket = tokio::time::timeout(OPEN_TIMEOUT, opening)
            .await
            .map_err(|_| Error::Network("The live session didn't open in time.".into()))??;
        let feeder = Mutex::new(Feeder::new(protocol.pcm_rate())?);
        let (outbox, messages) = mpsc::unbounded_channel();
        let shared = Arc::new(Shared {
            transcript: Mutex::new(transcript),
            changed: Notify::new(),
        });
        tokio::spawn(run_session(
            socket,
            messages,
            Arc::clone(&protocol),
            Arc::clone(&shared),
        ));
        Ok(Self {
            protocol,
            outbox,
            feeder,
            shared,
        })
    }

    /// Queues a message; why the session ended, once it has.
    fn send(&self, message: Frame) -> Result<()> {
        if let Some(error) = self.shared.transcript.lock().take_failure() {
            return Err(error);
        }
        self.outbox.send(message).map_err(|_| to_closing_error(None))
    }

    fn send_audio(&self, feeder: &mut Feeder, messages: Vec<Vec<u8>>) -> Result<()> {
        for pcm in messages {
            if !std::mem::replace(&mut feeder.in_turn, true)
                && let Some(start) = self.protocol.make_turn_start()
            {
                self.send(make_message(&start))?;
            }
            self.send(self.protocol.make_audio(pcm))?;
        }
        Ok(())
    }

    fn feed_audio(&self, pcm: &[f32]) -> Result<()> {
        let mut feeder = self.feeder.lock();
        let messages = feeder.push(pcm)?;
        self.send_audio(&mut feeder, messages)
    }

    fn commit_turn(&self) -> Result<()> {
        let mut feeder = self.feeder.lock();
        let messages = feeder.flush()?;
        self.send_audio(&mut feeder, messages)?;
        feeder.in_turn = false;
        self.shared.transcript.lock().owed += 1;
        self.send(make_message(&self.protocol.make_turn_end()))
    }

    async fn finish_words(&self) -> Result<String> {
        if let Some(goodbye) = self.protocol.make_goodbye() {
            self.shared.transcript.lock().said_goodbye = true;
            self.send(make_message(&goodbye))?;
        }
        let waiting = async {
            loop {
                let changed = self.shared.changed.notified();
                let is_late = {
                    let mut transcript = self.shared.transcript.lock();
                    if let Some(text) = transcript.take_final() {
                        return text;
                    }
                    transcript.awaits_late_words()
                };
                if !is_late {
                    changed.await;
                } else if tokio::time::timeout(LATE_WORDS, changed).await.is_err() {
                    self.shared.transcript.lock().give_up_late_words();
                }
            }
        };
        tokio::time::timeout(FINAL_TIMEOUT, waiting)
            .await
            .map_err(|_| Error::Network("The final words didn't come in time.".into()))?
    }
}

impl CloudSession for LiveSession {
    fn feed(&self, pcm: &[f32]) -> roci_core::Result<()> {
        Ok(self.feed_audio(pcm)?)
    }

    fn read_text(&self) -> LiveText {
        self.shared.transcript.lock().read_text()
    }

    fn end_turn(&self) -> roci_core::Result<()> {
        Ok(self.commit_turn()?)
    }

    fn finish(&self) -> BoxFuture<'_, roci_core::Result<String>> {
        Box::pin(async move { Ok(self.finish_words().await?) })
    }
}

fn to_session_error(error: rig_core::http_client::Error) -> Error {
    to_audio_error(ProviderError::from_transport_error(error))
}

/// Why the server hung up: its own words when it gave any.
fn to_closing_error(frame: Option<CloseFrame>) -> Error {
    match frame.filter(|frame| !frame.reason.is_empty()) {
        Some(frame) => Error::Provider(frame.reason),
        None => Error::Network("The live session was closed.".into()),
    }
}

/// Connects, sends the setup and waits until the server is ready.
async fn connect(
    request: Request<NoBody>,
    protocol: &dyn LiveProtocol,
    transcript: &mut Transcript,
) -> Result<BoxedWebSocketConnection> {
    let client = TungsteniteClient::new();
    let mut socket = client
        .connect(request, ConnectOptions::new())
        .await
        .map_err(to_session_error)?;
    if protocol.speaks_first() {
        hear_message(&mut socket, protocol, transcript).await?;
    }
    if let Some(setup) = protocol.make_setup() {
        socket.send(make_message(&setup)).await.map_err(to_session_error)?;
    }
    while protocol.greets() && !transcript.is_ready {
        hear_message(&mut socket, protocol, transcript).await?;
    }
    Ok(socket)
}

/// Takes in the server's next message while the session opens.
async fn hear_message(
    socket: &mut BoxedWebSocketConnection,
    protocol: &dyn LiveProtocol,
    transcript: &mut Transcript,
) -> Result<()> {
    match read_socket(socket).await? {
        Heard::Message(message) => protocol.read_message(&message, transcript),
        Heard::Closing(frame) => Err(to_closing_error(frame)),
    }
}

enum Heard {
    Message(String),
    Closing(Option<CloseFrame>),
}

/// The next thing the server says; some send their JSON as binary.
async fn read_socket(socket: &mut BoxedWebSocketConnection) -> Result<Heard> {
    loop {
        match socket.recv().await.map_err(to_session_error)? {
            Some(Frame::Text(text)) => return Ok(Heard::Message(text)),
            Some(Frame::Binary(bytes)) => return Ok(Heard::Message(String::from_utf8_lossy(&bytes).into_owned())),
            Some(Frame::Close(frame)) => return Ok(Heard::Closing(frame)),
            None => return Ok(Heard::Closing(None)),
            Some(Frame::Ping(_) | Frame::Pong(_)) => {}
        }
    }
}

/// Sends what is queued and takes in what is heard, until the session is dropped or the server hangs up.
async fn run_session(
    mut socket: BoxedWebSocketConnection,
    mut messages: mpsc::UnboundedReceiver<Frame>,
    protocol: Arc<dyn LiveProtocol>,
    shared: Arc<Shared>,
) {
    let silence = encode_pcm(&vec![0.0; count_message_samples(protocol.pcm_rate())]);
    let failure = loop {
        let said_goodbye = shared.transcript.lock().said_goodbye;
        // A read given up for a send leaves its frame in the socket.
        let outcome = tokio::select! {
            message = messages.recv() => match message {
                Some(message) => socket.send(message).await.map_err(to_session_error),
                None => break None,
            },
            heard = read_socket(&mut socket) => match heard {
                Ok(Heard::Message(message)) => protocol.read_message(&message, &mut shared.transcript.lock()),
                Ok(Heard::Closing(frame)) => break (!said_goodbye).then(|| to_closing_error(frame)),
                Err(error) => Err(error),
            },
            () = tokio::time::sleep(KEEP_ALIVE), if !said_goodbye => {
                socket.send(protocol.make_audio(silence.clone())).await.map_err(to_session_error)
            }
        };
        if let Err(error) = outcome {
            break Some(error);
        }
        shared.changed.notify_one();
    };
    {
        let mut transcript = shared.transcript.lock();
        transcript.is_over = true;
        transcript.failure = failure;
    }
    shared.changed.notify_one();
    if let Err(error) = socket.close(None).await {
        tracing::debug!("the live session was already closed: {error}");
    }
}

#[cfg(test)]
mod tests {
    use futures::{SinkExt, StreamExt};
    use rig_tungstenite::tokio_tungstenite::accept_async;
    use rig_tungstenite::tokio_tungstenite::tungstenite::Message;
    use roci_core::models::registry::sources::ResolvedModel;
    use roci_core::models::registry::{ModelProvider, SavedModel};
    use roci_core::transcription::adapters::SessionRequest;
    use serde_json::json;
    use tokio::net::TcpListener;
    use tokio::task::JoinHandle;

    use super::*;
    use crate::providers::transcriber::get_transcriber;

    fn make_setup(provider: &str, model_id: &str, base_url: &str) -> LiveSetup {
        let resolved = ResolvedModel {
            model_id: model_id.into(),
            provider: provider.into(),
            api_key: "key".into(),
            base_url: base_url.into(),
            model: SavedModel::new(model_id),
            provider_config: ModelProvider::default(),
        };
        let request = SessionRequest {
            languages: vec!["hi".into()],
            terms: vec!["Roci".into()],
        };
        get_transcriber(provider).make_live_setup(&resolved, request).unwrap()
    }

    /// What a provider's server says at each point of a session.
    struct Script {
        greeting: Vec<Value>,
        /// What marks a message as a turn's end, and what each one is answered with.
        turn_end: &'static str,
        answers: Vec<Vec<Value>>,
        /// What marks the goodbye, and the last words before hanging up.
        goodbye: Option<(&'static str, Vec<Value>)>,
    }

    /// Serves one session by `script` → its address and the bytes of raw audio it was sent.
    async fn serve_session(script: Script) -> (String, JoinHandle<usize>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let serving = tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            let mut socket = accept_async(stream).await.unwrap();
            let (mut audio, mut answers) = (0, script.answers.into_iter());
            for message in script.greeting {
                socket.send(Message::text(message.to_string())).await.unwrap();
            }
            while let Some(Ok(message)) = socket.next().await {
                let text = match message {
                    Message::Text(text) => text.to_string(),
                    Message::Binary(bytes) => {
                        audio += bytes.len();
                        continue;
                    }
                    _ => break,
                };
                let last = script.goodbye.as_ref().filter(|(mark, _)| text.contains(mark));
                let replies = match last {
                    Some((_, words)) => words.clone(),
                    None if text.contains(script.turn_end) => answers.next().unwrap_or_default(),
                    None => Vec::new(),
                };
                for reply in replies {
                    socket.send(Message::text(reply.to_string())).await.unwrap();
                }
                if last.is_some() {
                    socket.close(None).await.unwrap();
                    break;
                }
            }
            audio
        });
        (address, serving)
    }

    /// Opens `provider`'s session on `script`'s server, speaks two turns and finishes → the words and the audio sent.
    async fn speak_two_turns(provider: &str, model_id: &str, script: Script) -> (Result<String>, usize) {
        let (address, serving) = serve_session(script).await;
        let mut setup = make_setup(provider, model_id, "https://example.com/v1");
        setup.request = make_live_request(&address, "live", &[], ("x-key", "k")).unwrap();
        let session = LiveSession::open(setup).await.unwrap();
        for _ in 0..2 {
            session.feed_audio(&[0.1; 8_000]).unwrap();
            session.commit_turn().unwrap();
        }
        let words = session.finish_words().await;
        drop(session);
        (words, serving.await.unwrap())
    }

    // T1: turns that finish out of order swap a meeting's sentences, or the last one is lost at Stop.
    #[tokio::test]
    async fn turns_read_in_the_order_spoken_however_they_finish() {
        let named = |id: &str| json!({ "type": "input_audio_buffer.committed", "item_id": id });
        let finished = |id: &str, words: &str| {
            json!({
                "type": "conversation.item.input_audio_transcription.completed",
                "item_id": id,
                "transcript": words,
            })
        };
        let script = Script {
            greeting: vec![json!({ "type": "session.updated" })],
            turn_end: "input_audio_buffer.commit",
            answers: vec![
                vec![named("a")],
                vec![named("b"), finished("b", "How are you?"), finished("a", "Hello.")],
            ],
            goodbye: None,
        };
        let (words, _) = speak_two_turns("openai", "gpt-live-transcribe", script).await;
        assert_eq!(words.unwrap(), " Hello. How are you?");
    }

    // T2: words that come after the goodbye are lost, or a server's own extra turn ends the wait early.
    #[tokio::test]
    async fn a_goodbye_waits_for_the_last_words() {
        let turn = |words: &str, end: bool| json!({ "type": "Turn", "transcript": words, "end_of_turn": end });
        let script = Script {
            greeting: vec![json!({ "type": "Begin" })],
            turn_end: "ForceEndpoint",
            answers: vec![vec![turn("Hel", false), turn("Hello.", true), turn("", true)], vec![]],
            goodbye: Some(("Terminate", vec![turn("Bye.", true), json!({ "type": "Termination" })])),
        };
        let (words, audio) = speak_two_turns("assemblyai", "assemblyai-stt-3-7-realtime", script).await;
        assert_eq!(words.unwrap(), " Hello. Bye.");
        // Two half seconds at 16 kHz, 16-bit.
        assert_eq!(audio, 32_000);
    }

    // One turn's words and its end count as two answers, so the next turn's words are lost at Stop.
    #[test]
    fn a_turn_is_answered_once_by_its_words_and_its_end() {
        let protocol = make_setup("gemini", "gemini-transcribe-live-1", "").protocol;
        let words = |text: &str| json!({ "serverContent": { "inputTranscription": { "text": text } } });
        let ends = [
            json!({ "serverContent": { "generationComplete": true } }),
            json!({ "serverContent": { "turnComplete": true } }),
        ];
        for words_first in [true, false] {
            let mut transcript = Transcript {
                owed: 2,
                ..Transcript::default()
            };
            let mut hear = |message: &Value| protocol.read_message(&message.to_string(), &mut transcript).unwrap();
            if words_first {
                hear(&words("One."));
            }
            ends.iter().for_each(&mut hear);
            if !words_first {
                hear(&words("One."));
            }
            assert!(transcript.take_final().is_none(), "words first: {words_first}");
            protocol
                .read_message(&words("Two.").to_string(), &mut transcript)
                .unwrap();
            assert_eq!(transcript.take_final().unwrap().unwrap(), " One. Two.");
        }
    }

    // A turn ends before its final words, which never come: what was heard of it is kept.
    #[tokio::test]
    async fn a_turn_that_ends_without_its_final_words_keeps_what_was_heard() {
        let content = |field: &str, value: Value| json!({ "serverContent": { field: value } });
        let script = Script {
            greeting: vec![json!({ "setupComplete": {} })],
            turn_end: "activityEnd",
            answers: vec![
                vec![
                    content("inputTranscription", json!({ "text": "Hello." })),
                    content("turnComplete", json!(true)),
                ],
                vec![
                    content("interimInputTranscription", json!({ "text": "Bye" })),
                    content("turnComplete", json!(true)),
                ],
            ],
            goodbye: None,
        };
        let (words, _) = speak_two_turns("gemini", "gemini-transcribe-live-1", script).await;
        assert_eq!(words.unwrap(), " Hello. Bye");
    }

    // T3: a refused session reads as a lost connection, so its reason never reaches the user.
    #[tokio::test]
    async fn a_refusal_keeps_the_providers_words() {
        let script = Script {
            greeting: vec![json!({ "message_type": "auth_error", "error": "Invalid key." })],
            turn_end: "commit",
            answers: vec![],
            goodbye: None,
        };
        let (address, _serving) = serve_session(script).await;
        let mut setup = make_setup("elevenlabs", "scribe_v3_live", "https://example.com/v1");
        setup.request = make_live_request(&address, "live", &[], ("x-key", "k")).unwrap();
        let error = LiveSession::open(setup).await.err().unwrap();
        assert_eq!(error.to_string(), "provider: Invalid key.");
    }

    // A server that speaks first never gets the setup, or the wait for its answer never ends.
    #[tokio::test]
    async fn a_server_that_speaks_first_gets_the_setup_next() {
        let script = Script {
            greeting: vec![json!({ "type": "session.created" })],
            turn_end: "session.update",
            answers: vec![vec![json!({ "type": "session.updated" })]],
            goodbye: None,
        };
        let (address, _serving) = serve_session(script).await;
        let mut setup = make_setup("mistral", "voxtral-mini-transcribe-realtime-3-1", "");
        setup.request = make_live_request(&address, "live", &[], ("x-key", "k")).unwrap();
        assert!(LiveSession::open(setup).await.is_ok());
    }

    // T4: a provider's documented messages aren't read: no words show, or tentative ones settle.
    #[test]
    fn each_provider_reads_its_own_messages() {
        let said = |words: &str| json!({ "text": words });
        let results = |words: &str, is_final: bool| {
            json!({
                "type": "Results",
                "is_final": is_final,
                "channel": { "alternatives": [{ "transcript": words, "confidence": 1.0, "words": [] }] },
            })
        };
        let scribe = |kind: &str, words: &str| json!({ "message_type": kind, "text": words });
        let cases = [
            (
                ("gemini", "gemini-transcribe-live-1"),
                vec![
                    json!({ "setupComplete": {} }),
                    json!({ "serverContent": { "inputTranscription": said("One.") } }),
                    json!({ "serverContent": { "turnComplete": true } }),
                    json!({ "serverContent": { "interimInputTranscription": said("Two") } }),
                ],
            ),
            (
                ("deepgram", "nova-3-general"),
                vec![results("On", false), results("One.", true), results("Two", false)],
            ),
            (
                ("mistral", "voxtral-mini-transcribe-realtime-3-1"),
                vec![
                    json!({ "type": "session.updated" }),
                    json!({ "type": "transcription.text.delta", "text": "On" }),
                    json!({ "type": "transcription.text.delta", "text": "e." }),
                    json!({ "type": "transcription.flush_done" }),
                    json!({ "type": "transcription.text.delta", "text": " Two" }),
                ],
            ),
            (
                ("elevenlabs", "scribe_v3_live"),
                vec![
                    scribe("session_started", ""),
                    scribe("partial_transcript", "On"),
                    scribe("committed_transcript", "One."),
                    scribe("partial_transcript", "Two"),
                ],
            ),
        ];
        for ((provider, model_id), messages) in cases {
            let protocol = make_setup(provider, model_id, "https://example.com/v1").protocol;
            let mut transcript = Transcript::default();
            for message in messages {
                protocol.read_message(&message.to_string(), &mut transcript).unwrap();
            }
            let text = transcript.read_text();
            assert_eq!(
                (text.committed.as_str(), text.tentative.as_str()),
                (" One.", " Two"),
                "{provider}"
            );
            assert_eq!(transcript.is_ready, protocol.greets(), "{provider}");
        }
    }

    // T5: a session opens at the wrong address, or without the model, language or terms.
    #[test]
    fn each_session_opens_at_its_providers_address() {
        let address = |provider, model, base| make_setup(provider, model, base).request.uri().to_string();
        assert_eq!(
            address("openai", "gpt-live-transcribe", ""),
            "wss://api.openai.com/v1/realtime?intent=transcription"
        );
        assert_eq!(
            address("deepgram", "nova-3-general", "https://api.deepgram.com/v1"),
            "wss://api.deepgram.com/v1/listen?model=nova-3-general&smart_format=true&language=multi&language_hint=hi\
             &keyterm=Roci&encoding=linear16&sample_rate=16000&interim_results=true"
        );
        assert_eq!(
            address("assemblyai", "universal-3-6-pro", ""),
            "wss://streaming.assemblyai.com/v3/ws?speech_model=universal-3-6-pro&encoding=pcm_s16le&sample_rate=16000\
             &language_codes=%5B%22hi%22%5D&keyterms_prompt=%5B%22Roci%22%5D"
        );
        assert_eq!(
            address("mistral", "voxtral-mini-transcribe-realtime-3-1", ""),
            "wss://api.mistral.ai/v1/audio/transcriptions/realtime?model=voxtral-mini-transcribe-realtime-3-1"
        );
        assert_eq!(
            address("elevenlabs", "scribe_v3_live", "https://api.elevenlabs.io/v1"),
            "wss://api.elevenlabs.io/v1/speech-to-text/realtime?model_id=scribe_v3_live&audio_format=pcm_16000\
             &commit_strategy=manual&language_code=hi&keyterms=Roci"
        );
    }
}
