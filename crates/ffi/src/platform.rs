//! The Apple frameworks as traits the Mac app implements in Swift.

use std::path::Path;
use std::sync::Arc;

use roci_ai::providers::apple_on_device as apple_model;
use roci_core::integrations::{apple_notes, calendar, notifications};
use roci_core::library;
use roci_core::speech::duplex;
use roci_core::transcription::apple as apple_speech;

use crate::error::{AppleModelError, AppleSpeechError, PlatformError};
use crate::types::{
    AppleAvailability, AppleChatRequest, AppleNote, AppleSpeechStatus, CalendarEvent, ComputerReach, EventDraft,
    LiveText, NoteWording, Notice, NotificationCategory, NotificationStatus, PageWord, PermissionAnswer, Playhead,
    Timed, convert_all,
};

/// Apple's on-device language model (FoundationModels).
#[uniffi::export(foreign)]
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
    ) -> Result<String, AppleModelError>;
    /// Streams a chat reply's pieces to `sink`; returns once the last piece was sent.
    fn stream(
        &self,
        request_id: u64,
        request: AppleChatRequest,
        sink: Arc<AppleTextSink>,
    ) -> Result<(), AppleModelError>;
    fn cancel(&self, request_id: u64);
}

/// Receives a streamed reply's pieces as FoundationModels writes them.
#[derive(uniffi::Object)]
pub struct AppleTextSink {
    inner: Arc<dyn apple_model::AppleTextSink>,
}

#[uniffi::export]
impl AppleTextSink {
    /// One piece of the reply; false asks the stream to stop.
    pub fn send_piece(&self, piece: String) -> bool {
        self.inner.send_piece(piece)
    }
}

/// How this computer is found by the devices paired with it.
#[uniffi::export(foreign)]
pub trait PairingNetwork: Send + Sync {
    /// The name its user gave it.
    fn computer_name(&self) -> String;
    /// Its host names and addresses now, without a port.
    fn read_reach(&self) -> ComputerReach;
}

pub(crate) struct AppleOnDeviceModelAdapter(pub(crate) Arc<dyn AppleOnDeviceModel>);

impl apple_model::AppleOnDeviceModel for AppleOnDeviceModelAdapter {
    fn availability(&self) -> apple_model::AppleAvailability {
        self.0.availability().into()
    }

    fn context_size(&self) -> u64 {
        self.0.context_size()
    }

    fn generate(
        &self,
        request_id: u64,
        instructions: String,
        prompt: String,
        schema: Option<String>,
    ) -> Result<String, apple_model::AppleFailure> {
        Ok(self.0.generate(request_id, instructions, prompt, schema)?)
    }

    fn stream(
        &self,
        request_id: u64,
        request: apple_model::AppleChatRequest,
        sink: Arc<dyn apple_model::AppleTextSink>,
    ) -> Result<(), apple_model::AppleFailure> {
        let sink = Arc::new(AppleTextSink { inner: sink });
        Ok(self.0.stream(request_id, request.into(), sink)?)
    }

    fn cancel(&self, request_id: u64) {
        self.0.cancel(request_id);
    }
}

/// On-device speech-to-text (SpeechAnalyzer). Each method blocks until Apple's frameworks answer.
#[uniffi::export(foreign)]
pub trait AppleSpeech: Send + Sync {
    /// Whether Apple speech runs here, its permission, and whether `language`'s model is downloaded.
    fn get_status(&self, language: String) -> Result<AppleSpeechStatus, AppleSpeechError>;
    /// The Speech Recognition prompt (only while undecided); whether it's granted.
    fn request_access(&self) -> Result<bool, AppleSpeechError>;
    /// Downloads `language`'s speech model when missing.
    fn prepare_language(&self, language: String) -> Result<(), AppleSpeechError>;
    /// Transcribes the audio file at `path`.
    fn transcribe_file(&self, path: String, language: String) -> Result<Timed, AppleSpeechError>;
    /// Starts live stream `stream_id` with its own analyzer; one already running under that id is abandoned.
    fn start_live(&self, stream_id: u32, language: String) -> Result<(), AppleSpeechError>;
    /// Feeds stream `stream_id` 16 kHz mono samples; the text so far.
    fn feed_live(&self, stream_id: u32, pcm: Vec<f32>) -> Result<LiveText, AppleSpeechError>;
    /// Ends stream `stream_id` once its audio is transcribed; everything it heard.
    fn finish_live(&self, stream_id: u32) -> Result<String, AppleSpeechError>;
    /// Abandons stream `stream_id`, if it's running.
    fn cancel_live(&self, stream_id: u32);
}

pub(crate) struct AppleSpeechAdapter(pub(crate) Arc<dyn AppleSpeech>);

impl apple_speech::AppleSpeech for AppleSpeechAdapter {
    fn get_status(&self, language: String) -> Result<apple_speech::AppleSpeechStatus, apple_speech::AppleSpeechError> {
        Ok(self.0.get_status(language)?.into())
    }

    fn request_access(&self) -> Result<bool, apple_speech::AppleSpeechError> {
        Ok(self.0.request_access()?)
    }

    fn prepare_language(&self, language: String) -> Result<(), apple_speech::AppleSpeechError> {
        Ok(self.0.prepare_language(language)?)
    }

    fn transcribe_file(
        &self,
        path: String,
        language: String,
    ) -> Result<roci_core::transcription::Timed, apple_speech::AppleSpeechError> {
        Ok(self.0.transcribe_file(path, language)?.into())
    }

    fn start_live(&self, stream_id: u32, language: String) -> Result<(), apple_speech::AppleSpeechError> {
        Ok(self.0.start_live(stream_id, language)?)
    }

    fn feed_live(
        &self,
        stream_id: u32,
        pcm: Vec<f32>,
    ) -> Result<roci_core::transcription::LiveText, apple_speech::AppleSpeechError> {
        Ok(self.0.feed_live(stream_id, pcm)?.into())
    }

    fn finish_live(&self, stream_id: u32) -> Result<String, apple_speech::AppleSpeechError> {
        Ok(self.0.finish_live(stream_id)?)
    }

    fn cancel_live(&self, stream_id: u32) {
        self.0.cancel_live(stream_id);
    }
}

/// Sound both ways in one engine, the speakers taken out of the microphone (AVAudioEngine's voice processing).
#[uniffi::export(foreign)]
pub trait DuplexAudio: Send + Sync {
    /// Opens the speakers and the microphone; `listener` hears from them until `close`.
    fn open_engine(&self, listener: Arc<AudioListener>) -> Result<(), PlatformError>;
    /// Plays mono `samples` after what is already queued, as `clip`.
    fn play(&self, clip: u64, samples: Vec<f32>, rate: u32) -> Result<(), PlatformError>;
    fn pause(&self);
    fn resume(&self);
    /// Drops what is playing and queued; the engine stays open.
    fn clear(&self);
    /// Where playback is; none while nothing plays.
    fn get_playhead(&self) -> Option<Playhead>;
    /// While muted, the microphone gives silence, still in time.
    fn set_muted(&self, muted: bool);
    fn close(&self);
}

/// What the audio engine tells, from its own threads: each call returns at once.
#[derive(uniffi::Object)]
pub struct AudioListener {
    inner: Arc<dyn duplex::DuplexListener>,
}

#[uniffi::export]
impl AudioListener {
    /// 16 kHz mono samples from the microphone, echo removed, from open to close.
    pub fn hear(&self, pcm: Vec<f32>) {
        self.inner.hear(pcm);
    }

    /// `clip` has been played to its end.
    pub fn end_clip(&self, clip: u64) {
        self.inner.end_clip(clip);
    }

    /// The engine stopped and can't go on.
    pub fn fail(&self, message: String) {
        self.inner.fail(message);
    }
}

pub(crate) struct DuplexAudioAdapter(pub(crate) Arc<dyn DuplexAudio>);

impl duplex::DuplexAudio for DuplexAudioAdapter {
    fn open(&self, listener: Arc<dyn duplex::DuplexListener>) -> roci_core::Result<()> {
        Ok(self.0.open_engine(Arc::new(AudioListener { inner: listener }))?)
    }

    fn play(&self, clip: u64, samples: Vec<f32>, rate: u32) -> roci_core::Result<()> {
        Ok(self.0.play(clip, samples, rate)?)
    }

    fn pause(&self) {
        self.0.pause();
    }

    fn resume(&self) {
        self.0.resume();
    }

    fn clear(&self) {
        self.0.clear();
    }

    fn get_playhead(&self) -> Option<duplex::Playhead> {
        self.0.get_playhead().map(Into::into)
    }

    fn set_muted(&self, muted: bool) {
        self.0.set_muted(muted);
    }

    fn close(&self) {
        self.0.close();
    }
}

/// Reads documents that aren't plain text (PDFKit, Vision, AppKit); without one, they are not indexed.
#[uniffi::export(foreign)]
pub trait DocumentReader: Send + Sync {
    /// A PDF's text, one string per page in order; a scanned page is read by OCR, a page with no text is empty.
    fn read_pdf_pages(&self, path: String) -> Result<Vec<String>, PlatformError>;
    /// What is written on each of a PDF's pages in notes and text boxes, in order; empty for a page with none.
    fn read_pdf_notes(&self, path: String) -> Result<Vec<String>, PlatformError>;
    /// The words OCR reads on a scanned PDF page (from 1), as `read_pdf_pages` has them; none for a page with text.
    fn read_page_words(&self, path: String, page: u32) -> Result<Vec<PageWord>, PlatformError>;
    /// Any other document's text whole: Word, RTF, HTML or OpenDocument converted, an image read by OCR.
    fn read_text(&self, path: String) -> Result<String, PlatformError>;
    /// A PDF page (from 1) or an image (`page` none) as a PNG whose longer side is at most `max_side` pixels.
    fn read_picture(&self, path: String, page: Option<u32>, max_side: u32) -> Result<Vec<u8>, PlatformError>;
}

pub(crate) struct DocumentReaderAdapter(pub(crate) Arc<dyn DocumentReader>);

impl library::DocumentReader for DocumentReaderAdapter {
    fn read_pdf_pages(&self, path: &Path) -> roci_core::Result<Vec<String>> {
        Ok(self.0.read_pdf_pages(path.to_string_lossy().into_owned())?)
    }

    fn read_pdf_notes(&self, path: &Path) -> roci_core::Result<Vec<String>> {
        Ok(self.0.read_pdf_notes(path.to_string_lossy().into_owned())?)
    }

    fn read_page_words(&self, path: &Path, page: u32) -> roci_core::Result<Vec<library::PageWord>> {
        Ok(convert_all(
            self.0.read_page_words(path.to_string_lossy().into_owned(), page)?,
        ))
    }

    fn read_text(&self, path: &Path) -> roci_core::Result<String> {
        Ok(self.0.read_text(path.to_string_lossy().into_owned())?)
    }

    fn read_picture(&self, path: &Path, page: Option<u32>, max_side: u32) -> roci_core::Result<Vec<u8>> {
        Ok(self
            .0
            .read_picture(path.to_string_lossy().into_owned(), page, max_side)?)
    }
}

/// Reads and writes calendar events (EventKit); without one, there are no calendar events.
#[uniffi::export(foreign)]
pub trait CalendarSource: Send + Sync {
    /// Whether the calendar may be used; asks the user while undecided and blocks until they answer.
    fn request_access(&self) -> Result<bool, PlatformError>;
    /// Events between two Unix-ms times, across every calendar.
    fn list_events(&self, start_at: i64, end_at: i64) -> Result<Vec<CalendarEvent>, PlatformError>;
    /// Adds an event, or changes the one occurrence `draft.original` names.
    fn save_event(&self, draft: EventDraft) -> Result<(), PlatformError>;
}

pub(crate) struct CalendarSourceAdapter(pub(crate) Arc<dyn CalendarSource>);

impl calendar::CalendarSource for CalendarSourceAdapter {
    fn list_events(&self, start_at: i64, end_at: i64) -> roci_core::Result<Vec<calendar::CalendarEvent>> {
        Ok(convert_all(self.0.list_events(start_at, end_at)?))
    }

    fn request_access(&self) -> roci_core::Result<bool> {
        Ok(self.0.request_access()?)
    }

    fn save_event(&self, draft: &calendar::EventDraft) -> roci_core::Result<()> {
        Ok(self.0.save_event(draft.clone().into())?)
    }
}

/// Reads and writes Apple Notes (Automation). Calls block until Notes answers.
#[uniffi::export(foreign)]
pub trait NotesStore: Send + Sync {
    /// Whether Notes may be used; asks the user while undecided and blocks until they answer.
    fn request_access(&self) -> Result<bool, PlatformError>;
    /// Every note but locked and deleted ones.
    fn list_notes(&self) -> Result<Vec<AppleNote>, PlatformError>;
    /// The note; None when it is gone or locked.
    fn read_note(&self, id: String) -> Result<Option<AppleNote>, PlatformError>;
    /// The note's content as Notes returns it; None when it is gone or locked.
    fn read_body(&self, id: String) -> Result<Option<String>, PlatformError>;
    /// A new note in `folder`, made when missing; its id.
    fn create_note(&self, folder: String, html: String) -> Result<String, PlatformError>;
    /// Replaces a note's content.
    fn replace_note(&self, id: String, html: String) -> Result<(), PlatformError>;
    /// Shows the note in Notes.
    fn show_note(&self, id: String) -> Result<(), PlatformError>;
    /// How a meeting's note is worded, in the user's language and locale.
    fn word_note(&self, meeting_id: String, created_at: i64) -> NoteWording;
}

pub(crate) struct NotesStoreAdapter(pub(crate) Arc<dyn NotesStore>);

impl apple_notes::NotesStore for NotesStoreAdapter {
    fn request_access(&self) -> roci_core::Result<bool> {
        Ok(self.0.request_access()?)
    }

    fn list_notes(&self) -> roci_core::Result<Vec<apple_notes::Note>> {
        Ok(convert_all(self.0.list_notes()?))
    }

    fn read_note(&self, id: &str) -> roci_core::Result<Option<apple_notes::Note>> {
        Ok(self.0.read_note(id.to_owned())?.map(Into::into))
    }

    fn read_body(&self, id: &str) -> roci_core::Result<Option<String>> {
        Ok(self.0.read_body(id.to_owned())?)
    }

    fn create_note(&self, folder: &str, html: &str) -> roci_core::Result<String> {
        Ok(self.0.create_note(folder.to_owned(), html.to_owned())?)
    }

    fn replace_note(&self, id: &str, html: &str) -> roci_core::Result<()> {
        Ok(self.0.replace_note(id.to_owned(), html.to_owned())?)
    }

    fn show_note(&self, id: &str) -> roci_core::Result<()> {
        Ok(self.0.show_note(id.to_owned())?)
    }

    fn word_note(&self, meeting_id: &str, created_at: i64) -> apple_notes::NoteWording {
        self.0.word_note(meeting_id.to_owned(), created_at).into()
    }
}

/// Delivers notifications (UserNotifications); without one nothing posts.
#[uniffi::export(foreign)]
pub trait Notifier: Send + Sync {
    /// Whether the app may post notifications.
    fn get_status(&self) -> Result<NotificationStatus, PlatformError>;
    /// Raises the system prompt when undecided and blocks until it's answered.
    fn request_permission(&self) -> Result<PermissionAnswer, PlatformError>;
    /// Registers every button set (the system keeps one set per app).
    fn set_categories(&self, categories: Vec<NotificationCategory>) -> Result<(), PlatformError>;
    /// Shows `notice` at `at_ms` (wall clock; None = now; a past time shows now), replacing one with the same id.
    fn show_notice(&self, notice: Notice, at_ms: Option<i64>) -> Result<(), PlatformError>;
    /// Withdraws notices by id: ones still waiting for their time, and shown ones.
    fn remove_notices(&self, ids: Vec<String>) -> Result<(), PlatformError>;
    /// Withdraws notices queued by an earlier run whose ids start with `prefix`.
    fn remove_pending_with_prefix(&self, prefix: String) -> Result<(), PlatformError>;
}

pub(crate) struct NotifierAdapter(pub(crate) Arc<dyn Notifier>);

impl notifications::Notifier for NotifierAdapter {
    fn get_status(&self) -> roci_core::Result<notifications::NotificationStatus> {
        Ok(self.0.get_status()?.into())
    }

    fn request_permission(&self) -> roci_core::Result<notifications::PermissionAnswer> {
        Ok(self.0.request_permission()?.into())
    }

    fn set_categories(&self, categories: Vec<notifications::Category>) -> roci_core::Result<()> {
        Ok(self.0.set_categories(convert_all(categories))?)
    }

    fn show_notice(&self, notice: notifications::Notice, at_ms: Option<i64>) -> roci_core::Result<()> {
        Ok(self.0.show_notice(notice.into(), at_ms)?)
    }

    fn remove_notices(&self, ids: Vec<String>) -> roci_core::Result<()> {
        Ok(self.0.remove_notices(ids)?)
    }

    fn remove_pending_with_prefix(&self, prefix: String) -> roci_core::Result<()> {
        Ok(self.0.remove_pending_with_prefix(prefix)?)
    }
}

/// Opens the app (hidden), for the MCP relay when the app's socket isn't up.
#[uniffi::export(foreign)]
pub trait AppLauncher: Send + Sync {
    fn launch_app(&self) -> Result<(), PlatformError>;
}
