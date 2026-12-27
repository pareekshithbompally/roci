//! `Backend`, exported as the Swift class `Backend`: every `api::Backend` method, async where the API's is.

use std::path::PathBuf;
use std::sync::Arc;

use tokio::runtime::Handle;

use crate::platform::{
    AppleOnDeviceModel, AppleOnDeviceModelAdapter, CalendarSource, CalendarSourceAdapter, DocumentReader,
    DocumentReaderAdapter, NotesStore, NotesStoreAdapter, Notifier, NotifierAdapter,
};
use crate::streams::{ChatStream, DictationLevelsStream, EventStream};
use crate::types::*;
use roci_wire::ApiError;

/// What the app hands the backend at startup.
#[derive(Debug, Clone, uniffi::Record)]
pub struct BackendConfig {
    /// The app's own folder: the database, `assets/`, models, the MCP config and socket.
    pub app_data: String,
    /// The database file.
    pub database: String,
    /// Read-only files shipped with the app.
    pub resources: String,
    /// Log files.
    pub logs: String,
    /// The user's Downloads folder.
    pub downloads: String,
    /// The `llama-server` binary, when the app ships one.
    pub llama_server: Option<String>,
    pub keychain_service: String,
    pub keychain_account: String,
    /// The app's display name (prompts name it).
    pub app_name: String,
    /// The app's version, as the MCP client and server introduce themselves.
    pub app_version: String,
    /// The user's home folder, where coding agents keep their configs.
    pub home_dir: String,
    /// The user's Application Support folder, where Hex keeps its files.
    pub hex_data_dir: String,
    /// The app binary coding agents launch with the `mcp` argument; None: registrations are unavailable.
    pub mcp_command: Option<String>,
}

/// The backend: one per app run.
#[derive(uniffi::Object)]
pub struct Backend {
    pub(crate) inner: roci_api::Backend,
    runtime: Handle,
}

#[uniffi::export(async_runtime = "tokio")]
impl Backend {
    /// Opens the database and starts everything that runs in the background.
    #[uniffi::constructor]
    #[allow(clippy::too_many_arguments)]
    pub async fn start(
        config: BackendConfig,
        apple_on_device: Option<Arc<dyn AppleOnDeviceModel>>,
        apple_speech: Option<Arc<dyn AppleSpeech>>,
        duplex_audio: Option<Arc<dyn DuplexAudio>>,
        document_reader: Option<Arc<dyn DocumentReader>>,
        calendar: Option<Arc<dyn CalendarSource>>,
        notes: Option<Arc<dyn NotesStore>>,
        notifier: Option<Arc<dyn Notifier>>,
    ) -> Result<Arc<Self>, ApiError> {
        let config = roci_api::BackendConfig {
            paths: roci_core::Paths {
                app_data: PathBuf::from(config.app_data),
                database: PathBuf::from(config.database),
                resources: PathBuf::from(config.resources),
                logs: PathBuf::from(config.logs),
                downloads: PathBuf::from(config.downloads),
                llama_server: config.llama_server.map(PathBuf::from),
            },
            keychain: roci_core::KeychainItem {
                service: config.keychain_service,
                account: config.keychain_account,
            },
            app_name: config.app_name,
            hex_data_dir: PathBuf::from(config.hex_data_dir),
            apple_on_device: apple_on_device.map(|model| Arc::new(AppleOnDeviceModelAdapter(model)) as _),
            apple_speech: apple_speech.map(|speech| Arc::new(AppleSpeechAdapter(speech)) as _),
            duplex_audio: duplex_audio.map(|audio| Arc::new(DuplexAudioAdapter(audio)) as _),
            document_reader: document_reader.map(|reader| Arc::new(DocumentReaderAdapter(reader)) as _),
            calendar: calendar.map(|calendar| Arc::new(CalendarSourceAdapter(calendar)) as _),
            notes: notes.map(|notes| Arc::new(NotesStoreAdapter(notes)) as _),
            notifier: notifier.map(|notifier| Arc::new(NotifierAdapter(notifier)) as _),
            home_dir: PathBuf::from(config.home_dir),
            mcp_command: config.mcp_command,
            app_version: config.app_version,
        };
        let inner = roci_api::Backend::start(config).await?;
        Ok(Arc::new(Self {
            inner,
            runtime: Handle::current(),
        }))
    }

    /// Before the app quits: running steps stop, child processes end, a running recording's tracks are finished.
    /// False when a model was still at work, so the process must end without its teardown.
    pub async fn shutdown(&self) -> bool {
        self.inner.shutdown().await
    }

    /// Which features run here.
    pub fn capabilities(&self) -> Capabilities {
        let _runtime = self.runtime.enter();
        self.inner.capabilities().into()
    }

    /// Every event from now on.
    pub fn subscribe_events(&self) -> Arc<EventStream> {
        let _runtime = self.runtime.enter();
        Arc::new(EventStream::new(self.inner.subscribe_events()))
    }

    // ── Proposals ──

    /// The user's answer to what call `call_id` of reply `message_id` proposed, with what they changed on its card; returns it as it now is.
    pub async fn answer_proposal(
        &self,
        message_id: String,
        call_id: String,
        approved: bool,
        edits: ProposalEdits,
    ) -> Result<ProposedWrite, ApiError> {
        let answer = self.inner.answer_proposal(message_id, call_id, approved, edits.into());
        Ok(answer.await?.into())
    }

    /// Puts back the settings that call `call_id` of reply `message_id` changed; returns it as it now is.
    pub async fn undo_proposal(&self, message_id: String, call_id: String) -> Result<ProposedWrite, ApiError> {
        Ok(self.inner.undo_proposal(message_id, call_id).await?.into())
    }

    // ── Chat ──

    /// Sends a question and streams the reply.
    pub async fn stream_chat(&self, input: ChatInput) -> Result<Arc<ChatStream>, ApiError> {
        let stream = self.inner.stream_chat(input.into()).await?;
        Ok(Arc::new(ChatStream::new(stream)))
    }

    /// The reply being written in a chat, from here on, with what it has so far; nil when there is none.
    pub fn join_reply(&self, session_id: String) -> Option<Arc<ChatStream>> {
        let stream = self.inner.join_reply(&session_id)?;
        Some(Arc::new(ChatStream::new(stream)))
    }

    /// Stops the reply being written in a chat, whoever asked for it.
    pub fn stop_reply(&self, session_id: String) {
        self.inner.stop_reply(&session_id);
    }

    /// Answers the chat's last question again in place, its failed or stopped reply replaced, and streams the reply.
    pub async fn retry_reply(
        &self,
        session_id: String,
        reasoning_effort: ReasoningEffort,
    ) -> Result<Arc<ChatStream>, ApiError> {
        let stream = self.inner.retry_reply(session_id, reasoning_effort.into()).await?;
        Ok(Arc::new(ChatStream::new(stream)))
    }

    // ── Knowledge ──

    /// Entities (of `kind`, when given) one of whose names matches `query`.
    pub async fn find_entities(
        &self,
        query: String,
        kind: Option<String>,
        limit: i64,
    ) -> Result<Vec<EntityHit>, ApiError> {
        Ok(convert_all(self.inner.find_entities(query, kind, limit).await?))
    }

    /// `find_entities`, each as its card.
    pub async fn list_entity_cards(
        &self,
        query: String,
        kind: Option<String>,
        limit: i64,
    ) -> Result<Vec<EntityCard>, ApiError> {
        Ok(convert_all(self.inner.list_entity_cards(query, kind, limit).await?))
    }

    /// Everything known about one entity; nil when it is gone.
    pub async fn get_entity(&self, id: String) -> Result<Option<EntityDetail>, ApiError> {
        Ok(self.inner.get_entity(id).await?.map(Into::into))
    }

    /// The known people `event` is with, and what is open between them and the user.
    pub async fn prepare_meeting(&self, event: CalendarEvent) -> Result<Vec<PersonBrief>, ApiError> {
        Ok(convert_all(self.inner.prepare_meeting(event.into()).await?))
    }

    /// The Agenda's Overview: today and the week ahead.
    pub async fn get_overview(&self) -> Result<Overview, ApiError> {
        Ok(self.inner.get_overview().await?.into())
    }

    /// The new chat page's cards: what is worth doing now; none when the user hid them.
    pub async fn get_start_page(&self) -> Result<StartPage, ApiError> {
        Ok(self.inner.get_start_page().await?.into())
    }

    /// Who and what a meeting is linked to, the other names it heard, and the meetings that relate to it.
    pub async fn get_meeting_relations(&self, meeting_id: String) -> Result<MeetingRelations, ApiError> {
        Ok(self.inner.get_meeting_relations(meeting_id).await?.into())
    }

    /// Makes `other` the same entity as `keep`; it can't be undone.
    pub async fn merge_entities(&self, keep: String, other: String) -> Result<(), ApiError> {
        Ok(self.inner.merge_entities(keep, other).await?)
    }

    /// Takes an entity out of People with the memories about it; meetings keep its name.
    pub async fn remove_entity(&self, id: String) -> Result<(), ApiError> {
        Ok(self.inner.remove_entity(id).await?)
    }

    /// The names meetings heard that are in no one's card, matching `query`.
    pub async fn list_heard_names(&self, query: String, limit: u32) -> Result<Vec<HeardName>, ApiError> {
        Ok(convert_all(self.inner.list_heard_names(query, limit).await?))
    }

    /// Says who a name in one meeting is: `entity`, or a new card by that name; that card's id.
    pub async fn link_name(
        &self,
        meeting_id: String,
        heard: EntityRef,
        entity: Option<String>,
    ) -> Result<String, ApiError> {
        Ok(self.inner.link_name(meeting_id, heard.into(), entity).await?)
    }

    /// Says the names a meeting links to `entity` are no one of the user's there.
    pub async fn unlink_entity(&self, meeting_id: String, entity: String) -> Result<(), ApiError> {
        Ok(self.inner.unlink_entity(meeting_id, entity).await?)
    }

    /// Links a meeting to a calendar event, whose guests are then its people; nil unlinks it.
    pub async fn attach_event(&self, meeting_id: String, event: Option<CalendarEvent>) -> Result<(), ApiError> {
        Ok(self.inner.attach_event(meeting_id, event.map(Into::into)).await?)
    }

    /// Saves a card, or says who else goes by one of its names.
    pub async fn save_entity(&self, edit: EntityEdit) -> Result<SavedEntity, ApiError> {
        Ok(self.inner.save_entity(edit.into()).await?.into())
    }

    /// The person the user said they are; nil until they say.
    pub async fn get_self(&self) -> Result<Option<EntityHit>, ApiError> {
        Ok(self.inner.get_self().await?.map(Into::into))
    }

    /// Who the user might be, to ask them; nil once they said. `account_name`: this Mac's user.
    pub async fn get_self_question(&self, account_name: String) -> Result<Option<SelfQuestion>, ApiError> {
        Ok(self.inner.get_self_question(account_name).await?.map(Into::into))
    }

    /// Whose an open to-do is; nil when no one known goes by its owner's name.
    pub async fn get_todo_owner(&self, id: String) -> Result<Option<EntityHit>, ApiError> {
        Ok(self.inner.get_todo_owner(id).await?.map(Into::into))
    }

    /// Says which person the user is.
    pub async fn set_self(&self, person: String) -> Result<(), ApiError> {
        Ok(self.inner.set_self(person).await?)
    }

    /// The graph around `focus` (an entity id), or the whole graph's top `limit` nodes.
    pub async fn get_knowledge_graph(&self, focus: Option<String>, limit: i64) -> Result<GraphView, ApiError> {
        Ok(self.inner.get_knowledge_graph(focus, limit).await?.into())
    }

    // ── Library ──

    /// One page of a Gallery folder, newest first, `limit` after `before`; only `tag`'s when given.
    pub async fn list_gallery(
        &self,
        kind: GalleryKind,
        tag: Option<String>,
        before: Option<ItemCursor>,
        limit: u32,
    ) -> Result<Vec<GalleryItem>, ApiError> {
        Ok(convert_all(
            self.inner
                .list_gallery(kind.into(), tag, before.map(Into::into), limit)
                .await?,
        ))
    }

    /// The Gallery item at app path `path` (a file a chat shows), however old; None when it isn't one.
    pub async fn get_gallery_item(&self, path: String) -> Result<Option<GalleryItem>, ApiError> {
        Ok(self.inner.get_gallery_item(path).await?.map(Into::into))
    }

    /// How many items a Gallery folder holds; only `tag`'s when given.
    pub async fn count_gallery(&self, kind: GalleryKind, tag: Option<String>) -> Result<i64, ApiError> {
        Ok(self.inner.count_gallery(kind.into(), tag).await?)
    }

    /// One page of the files kept in Knowledge that `show` picks, newest first, after `before`.
    pub async fn list_knowledge(
        &self,
        show: KnowledgeShow,
        before: Option<ItemCursor>,
        limit: u32,
    ) -> Result<Vec<KnowledgeFile>, ApiError> {
        Ok(convert_all(
            self.inner
                .list_knowledge(show.into(), before.map(Into::into), limit)
                .await?,
        ))
    }

    /// How many files `show` picks.
    pub async fn count_knowledge(&self, show: KnowledgeShow) -> Result<i64, ApiError> {
        Ok(self.inner.count_knowledge(show.into()).await?)
    }

    /// One page of the kept files matching `query` that `show` picks, best first, with their matched words.
    pub async fn search_knowledge(
        &self,
        query: String,
        show: KnowledgeShow,
        cursor: Option<String>,
        limit: u32,
    ) -> Result<KnowledgePage, ApiError> {
        Ok(self
            .inner
            .search_knowledge(query, show.into(), cursor, limit)
            .await?
            .into())
    }

    /// The file kept in Knowledge at `path`; none when it isn't kept.
    pub async fn get_knowledge_file(&self, path: String) -> Result<Option<KnowledgeFile>, ApiError> {
        Ok(self.inner.get_knowledge_file(path).await?.map(Into::into))
    }

    /// The copy in Knowledge of the file at `source`, by its content; None when it has none.
    pub async fn find_kept_file(&self, source: String) -> Result<Option<String>, ApiError> {
        Ok(self.inner.find_kept_file(source).await?)
    }

    /// Whether a file is still kept.
    pub async fn has_asset(&self, path: String) -> Result<bool, ApiError> {
        Ok(self.inner.has_asset(path).await?)
    }

    /// Keep in Knowledge: the attached file at `path` joins the library.
    pub async fn keep_asset(&self, path: String) -> Result<(), ApiError> {
        Ok(self.inner.keep_asset(path).await?)
    }

    /// Adds a file from disk to Knowledge, its pages searched as pictures too when asked; returns its app path.
    pub async fn add_to_knowledge(
        &self,
        source: String,
        filename: String,
        media_type: String,
        pictures: bool,
    ) -> Result<String, ApiError> {
        Ok(self
            .inner
            .add_to_knowledge(source, filename, media_type, pictures)
            .await?)
    }

    /// Turns searching a kept file's pages (or the image) as pictures on or off.
    pub async fn set_file_pictures(&self, path: String, on: bool) -> Result<(), ApiError> {
        Ok(self.inner.set_file_pictures(path, on).await?)
    }

    /// Saves text (an answer) as a note in Knowledge; returns its app path.
    pub async fn save_to_knowledge(&self, title: String, text: String) -> Result<String, ApiError> {
        Ok(self.inner.save_to_knowledge(title, text).await?)
    }

    /// Saves `text` as the kept text file at `path` (edited in Knowledge); it is indexed again.
    pub async fn save_knowledge_text(&self, path: String, text: String) -> Result<(), ApiError> {
        Ok(self.inner.save_knowledge_text(path, text).await?)
    }

    /// Where the app writes the marked-up PDF at `path`, for `commit_markup`.
    pub async fn make_draft_path(&self, path: String) -> Result<String, ApiError> {
        Ok(self.inner.make_draft_path(path).await?)
    }

    /// Puts the marked-up draft of the PDF at `path` in its place, whole or not at all; its notes are indexed again.
    pub async fn commit_markup(&self, path: String) -> Result<(), ApiError> {
        Ok(self.inner.commit_markup(path).await?)
    }

    /// The style a PDF was last marked up in.
    pub async fn get_markup_style(&self) -> Result<MarkupStyle, ApiError> {
        Ok(self.inner.get_markup_style().await?.into())
    }

    pub async fn save_markup_style(&self, style: MarkupStyle) -> Result<(), ApiError> {
        Ok(self.inner.save_markup_style(style.into()).await?)
    }

    /// An app path as the file on disk.
    pub fn resolve_file(&self, path: String) -> String {
        self.inner.resolve_file(path)
    }

    /// Deletes a kept file.
    pub async fn delete_asset(&self, id: String) -> Result<(), ApiError> {
        Ok(self.inner.delete_asset(id).await?)
    }

    /// An artifact with its page and the earlier pages it keeps.
    pub async fn get_artifact(&self, id: String) -> Result<ArtifactPage, ApiError> {
        Ok(self.inner.get_artifact(id).await?.into())
    }

    /// The artifact a reply shows by its app path; none when it was deleted.
    pub async fn find_artifact(&self, path: String) -> Result<Option<Artifact>, ApiError> {
        Ok(self.inner.find_artifact(path).await?.map(Into::into))
    }

    /// A chat's artifacts, oldest first.
    pub async fn list_chat_artifacts(&self, chat_id: String) -> Result<Vec<Artifact>, ApiError> {
        Ok(convert_all(self.inner.list_chat_artifacts(chat_id).await?))
    }

    /// Every tag an artifact carries.
    pub async fn list_artifact_tags(&self) -> Result<Vec<String>, ApiError> {
        Ok(self.inner.list_artifact_tags().await?)
    }

    /// Saves the user's edit of a page, based on the version they edited.
    pub async fn save_artifact(&self, id: String, based_on: u32, content: String) -> Result<Artifact, ApiError> {
        Ok(self.inner.save_artifact(id, based_on, content).await?.into())
    }

    /// Makes an earlier page the current one; the page it replaces is kept.
    pub async fn restore_artifact(&self, id: String, based_on: u32, version: u32) -> Result<Artifact, ApiError> {
        Ok(self.inner.restore_artifact(id, based_on, version).await?.into())
    }

    pub async fn set_artifact_title(&self, id: String, title: String) -> Result<(), ApiError> {
        Ok(self.inner.set_artifact_title(id, title).await?)
    }

    pub async fn set_artifact_tags(&self, id: String, tags: Vec<String>) -> Result<(), ApiError> {
        Ok(self.inner.set_artifact_tags(id, tags).await?)
    }

    /// The page as one standalone file's text, its libraries written into it.
    pub async fn export_artifact(&self, id: String) -> Result<String, ApiError> {
        Ok(self.inner.export_artifact(id).await?)
    }

    /// A bundled library a page loads, by its name.
    pub fn get_artifact_runtime_file(&self, name: String) -> Option<Vec<u8>> {
        self.inner.get_artifact_runtime_file(name)
    }

    /// A document's text, page by page.
    pub async fn get_document_pages(&self, path: String) -> Result<DocumentPages, ApiError> {
        Ok(self.inner.get_document_pages(path).await?.into())
    }

    /// The words on a scanned page (from 1) of the PDF at `path` and where they are; none for a page with text of its own.
    pub async fn read_page_words(&self, path: String, page: u32) -> Result<Vec<PageWord>, ApiError> {
        Ok(convert_all(self.inner.read_page_words(path, page).await?))
    }

    // ── MCP ──

    /// The user's answer to an MCP tool call waiting for it.
    pub fn answer_mcp_approval(&self, call_id: String, decision: McpDecision) -> Result<(), ApiError> {
        let _runtime = self.runtime.enter();
        Ok(self.inner.answer_mcp_approval(call_id, decision.into())?)
    }

    /// Settings › Personalization.
    pub async fn get_personalization(&self) -> Result<Personalization, ApiError> {
        Ok(self.inner.get_personalization().await?.into())
    }

    /// One change; a value the rules refuse comes back as its problem, and nothing is saved.
    pub async fn update_personalization(
        &self,
        change: PersonalizationChange,
    ) -> Result<Option<PersonalizationProblem>, ApiError> {
        Ok(self.inner.update_personalization(change.into()).await?.map(Into::into))
    }

    /// Model Tuning: the downloaded on-device chat models and the choices offered.
    pub async fn get_model_tuning(&self) -> Result<ModelTuningSettings, ApiError> {
        Ok(ModelTuningSettings::from_models(self.inner.get_model_tuning().await?))
    }

    /// What the chat model is sent with every message (View System Prompt).
    pub async fn get_system_prompt_preview(&self) -> Result<String, ApiError> {
        Ok(self.inner.get_system_prompt_preview().await?)
    }

    /// Settings › MCP Servers: the limits, and every server with its status.
    pub async fn get_mcp_settings(&self) -> Result<McpSettings, ApiError> {
        Ok(self.inner.get_mcp_settings().await?.into())
    }

    /// One change; the servers it affects are reconfigured, and any that fail to start are reported (and saved off).
    pub async fn update_mcp(&self, change: McpChange) -> Result<McpUpdate, ApiError> {
        Ok(self.inner.update_mcp(change.into()).await?.into())
    }

    /// One server's JSON, for its JSON sheet.
    pub async fn get_mcp_server_json(&self, name: String) -> Result<String, ApiError> {
        Ok(self.inner.get_mcp_server_json(name).await?)
    }

    /// The whole config's JSON, for "Edit all MCP servers as JSON".
    pub async fn get_mcp_config_json(&self) -> Result<String, ApiError> {
        Ok(self.inner.get_mcp_config_json().await?)
    }

    /// Saves the servers a JSON sheet holds; `replacing` is the server being edited.
    pub async fn save_mcp_servers_json(
        &self,
        text: String,
        replacing: Option<String>,
    ) -> Result<McpJsonOutcome, ApiError> {
        Ok(self.inner.save_mcp_servers_json(text, replacing).await?.into())
    }

    /// Saves the whole config from its JSON sheet.
    pub async fn save_mcp_config_json(&self, text: String) -> Result<McpJsonOutcome, ApiError> {
        Ok(self.inner.save_mcp_config_json(text).await?.into())
    }

    /// Every configured server with its state.
    pub async fn list_mcp_servers(&self) -> Vec<McpServerInfo> {
        convert_all(self.inner.list_mcp_servers().await)
    }

    /// Every connected server's tools.
    pub async fn list_mcp_tools(&self) -> Vec<McpToolInfo> {
        convert_all(self.inner.list_mcp_tools().await)
    }

    /// The Tools menu for chat `chat_id`'s next reply (a new chat's when none).
    pub async fn get_chat_tools(&self, chat_id: Option<String>) -> Result<ChatToolsMenu, ApiError> {
        Ok(self.inner.get_chat_tools(chat_id).await?.into())
    }

    /// The + menu for chat `chat_id`'s next message (a new chat's when none).
    pub async fn get_attach_options(&self, chat_id: Option<String>) -> Result<AttachOptions, ApiError> {
        Ok(self.inner.get_attach_options(chat_id).await?.into())
    }

    /// The context ring for chat `chat_id`; none until a reply has measured the window.
    pub async fn get_chat_usage(&self, chat_id: String) -> Result<Option<ChatUsage>, ApiError> {
        Ok(self.inner.get_chat_usage(chat_id).await?.map(Into::into))
    }

    /// Stops a running MCP tool call.
    pub fn cancel_mcp_tool_call(&self, cancellation_token: String) {
        let _runtime = self.runtime.enter();
        self.inner.cancel_mcp_tool_call(cancellation_token);
    }

    /// The network came back: servers that dropped with it reconnect.
    pub async fn note_network_restored(&self) {
        self.inner.note_network_restored().await;
    }

    /// The app's own MCP server: listening, and which agents are connected.
    pub fn get_mcp_host_status(&self) -> HostStatus {
        let _runtime = self.runtime.enter();
        self.inner.get_mcp_host_status().into()
    }

    /// Each coding agent: installed, and whether the app is registered with it.
    pub async fn list_coding_agents(&self) -> Result<Vec<AgentStatus>, ApiError> {
        Ok(convert_all(self.inner.list_coding_agents().await?))
    }

    /// Registers the app as an MCP server in `agent`'s config.
    pub async fn register_coding_agent(
        &self,
        agent: AgentId,
        replace_existing: bool,
    ) -> Result<RegistrationReport, ApiError> {
        Ok(self
            .inner
            .register_coding_agent(agent.into(), replace_existing)
            .await?
            .into())
    }

    /// Removes exactly the entry `register_coding_agent` added.
    pub async fn unregister_coding_agent(&self, agent: AgentId) -> Result<RegistrationReport, ApiError> {
        Ok(self.inner.unregister_coding_agent(agent.into()).await?.into())
    }

    // ── Meetings ──

    /// A meeting with its transcript, summary, recordings, notes and to-dos.
    pub async fn get_meeting(&self, id: String) -> Result<MeetingDetail, ApiError> {
        Ok(self.inner.get_meeting(id).await?.into())
    }

    /// Turns `from..from + limit` of a meeting's transcript, with how many it has.
    pub async fn get_meeting_turns(&self, id: String, from: u32, limit: u32) -> Result<MeetingTurns, ApiError> {
        Ok(self.inner.get_meeting_turns(id, from, limit).await?.into())
    }

    /// Where `query` matches in a meeting's chapters and transcript turns (⌘F on its page).
    pub async fn find_in_meeting(&self, id: String, query: String) -> Result<MeetingMatches, ApiError> {
        Ok(self.inner.find_in_meeting(id, query).await?.into())
    }

    /// `part` of a meeting written in `format` (Copy and Export), under the user's `headings`.
    pub async fn export_meeting(
        &self,
        id: String,
        headings: NoteHeadings,
        format: ExportFormat,
        part: ExportPart,
    ) -> Result<String, ApiError> {
        Ok(self
            .inner
            .export_meeting(id, headings.into(), format.into(), part.into())
            .await?)
    }

    /// The ids among `ids` that are meetings still kept.
    pub async fn list_existing_meetings(&self, ids: Vec<String>) -> Result<Vec<String>, ApiError> {
        Ok(self.inner.list_existing_meetings(ids).await?)
    }

    pub async fn rename_meeting(&self, id: String, title: String) -> Result<(), ApiError> {
        Ok(self.inner.rename_meeting(id, title).await?)
    }

    pub async fn delete_meeting(&self, id: String) -> Result<(), ApiError> {
        Ok(self.inner.delete_meeting(id).await?)
    }

    pub async fn list_categories(&self) -> Result<Vec<CategoryRow>, ApiError> {
        Ok(convert_all(self.inner.list_categories().await?))
    }

    /// Saves a meeting's notes, one Markdown document.
    pub async fn save_meeting_notes(&self, meeting_id: String, text: String) -> Result<(), ApiError> {
        Ok(self.inner.save_meeting_notes(meeting_id, text).await?)
    }

    /// The To-dos list today: what `query` matches, by section, a page at a time, with the open and done counts.
    pub async fn list_todos(&self, query: TodoQuery, limit: u32, offset: u32) -> Result<TodoSearchResult, ApiError> {
        Ok(self.inner.list_todos(query.into(), limit, offset).await?.into())
    }

    pub async fn list_meeting_todos(&self, meeting_id: String) -> Result<Vec<TodoWithReminder>, ApiError> {
        Ok(convert_all(self.inner.list_meeting_todos(meeting_id).await?))
    }

    pub async fn save_todo(&self, input: TodoUpsertInput) -> Result<(), ApiError> {
        Ok(self.inner.save_todo(input.into()).await?)
    }

    pub async fn set_todo_completed(&self, id: String, completed: bool) -> Result<(), ApiError> {
        Ok(self.inner.set_todo_completed(id, completed).await?)
    }

    pub async fn delete_todo(&self, id: String) -> Result<(), ApiError> {
        Ok(self.inner.delete_todo(id).await?)
    }

    /// Reminds of a to-do at `at_ms`: a To-do reminders notice handed to the system, recorded on the to-do.
    pub async fn schedule_todo_reminder(&self, todo_id: String, at_ms: i64) -> Result<(), ApiError> {
        Ok(self.inner.schedule_todo_reminder(todo_id, at_ms).await?)
    }

    /// Takes a to-do's reminder away: its notification and its row.
    pub async fn remove_todo_reminder(&self, todo_id: String) -> Result<(), ApiError> {
        Ok(self.inner.remove_todo_reminder(todo_id).await?)
    }

    /// Creates a meeting from a WAV file or a transcript and starts its pipeline; returns its id.
    pub async fn import_meeting(&self, input: ImportInput) -> Result<String, ApiError> {
        Ok(self.inner.import_meeting(input.into()).await?)
    }

    /// Runs a meeting on from Rust's next step (Transcribe, Summarize, Retry); the last step's outcome.
    pub async fn run_meeting(&self, id: String) -> Result<StepOutcome, ApiError> {
        Ok(self.inner.run_meeting(id).await?.into())
    }

    /// Runs a meeting again from `first`, told `names` from now on; its text stays until the new one is saved.
    pub async fn redo_meeting(
        &self,
        id: String,
        first: MeetingStep,
        names: Vec<String>,
        choices: RunChoices,
    ) -> Result<StepOutcome, ApiError> {
        Ok(self
            .inner
            .redo_meeting(id, first.into(), names, choices.into())
            .await?
            .into())
    }

    /// Swaps a meeting with the version its last redo replaced; again brings this one back.
    pub async fn restore_meeting_version(&self, id: String) -> Result<(), ApiError> {
        Ok(self.inner.restore_meeting_version(id).await?)
    }

    /// How many times a meeting says `heard` where it should say `name`.
    pub async fn count_name(&self, id: String, heard: String, name: String) -> Result<u32, ApiError> {
        let count = self.inner.count_name(id, heard, name).await?;
        Ok(u32::try_from(count).unwrap_or(u32::MAX))
    }

    /// Writes `heard` as `name` everywhere a meeting says it; `remember` adds it to the vocabulary, or says why it can't.
    pub async fn correct_name(
        &self,
        id: String,
        heard: String,
        name: String,
        remember: bool,
    ) -> Result<Option<PersonalizationProblem>, ApiError> {
        Ok(self
            .inner
            .correct_name(id, heard, name, remember)
            .await?
            .map(Into::into))
    }

    /// Stops a meeting's running step; what was saved stays, and the meeting waits for that step again.
    pub fn cancel_meeting(&self, id: String) {
        let _runtime = self.runtime.enter();
        self.inner.cancel_meeting(id);
    }

    // ── Memories ──

    /// Every memory and the entities they are about.
    pub async fn get_memory_graph(&self) -> Result<MemoryGraph, ApiError> {
        Ok(self.inner.get_memory_graph().await?.into())
    }

    /// Saves a new memory or a memory's changes.
    pub async fn save_memory(&self, input: MemoryInput) -> Result<MemoryRow, ApiError> {
        Ok(self.inner.save_memory(input.into()).await?.into())
    }

    pub async fn delete_memory(&self, id: String) -> Result<(), ApiError> {
        Ok(self.inner.delete_memory(id).await?)
    }

    pub async fn delete_all_memories(&self) -> Result<(), ApiError> {
        Ok(self.inner.delete_all_memories().await?)
    }

    // ── Skills ──

    /// Every skill, the user's own first; `SkillsChanged` says when to read them again.
    pub async fn list_skills(&self) -> Result<Vec<Skill>, ApiError> {
        Ok(convert_all(self.inner.list_skills().await?))
    }

    /// Saves a new skill or a skill's changes; one the rules refuse comes back as its problem, and nothing is saved.
    pub async fn save_skill(&self, draft: SkillDraft) -> Result<Option<SkillProblem>, ApiError> {
        Ok(self.inner.save_skill(draft.into()).await?.map(Into::into))
    }

    pub async fn set_skill_enabled(&self, id: String, enabled: bool) -> Result<(), ApiError> {
        Ok(self.inner.set_skill_enabled(id, enabled).await?)
    }

    pub async fn delete_skill(&self, id: String) -> Result<(), ApiError> {
        Ok(self.inner.delete_skill(id).await?)
    }

    /// Copies a skill as one of the user's own.
    pub async fn duplicate_skill(&self, id: String) -> Result<Option<SkillProblem>, ApiError> {
        Ok(self.inner.duplicate_skill(id).await?.map(Into::into))
    }

    /// Reads a skill's file or folder to show before it is saved; nil: it isn't a skill.
    pub async fn read_skill_file(&self, path: String) -> Result<Option<SkillFile>, ApiError> {
        Ok(self.inner.read_skill_file(path).await?.map(Into::into))
    }

    pub async fn export_skill(&self, id: String) -> Result<SkillExport, ApiError> {
        Ok(self.inner.export_skill(id).await?.into())
    }

    // ── Routines ──

    /// One page of the routines `show` picks by section, in each the one that ran last first, after the id `after`.
    pub async fn list_routines(
        &self,
        show: RoutinesShow,
        after: Option<String>,
        limit: u32,
    ) -> Result<RoutinePage, ApiError> {
        Ok(self.inner.list_routines(show.into(), after, limit).await?.into())
    }

    /// `list_routines`, only those that hold every word of `query`.
    pub async fn search_routines(
        &self,
        query: String,
        show: RoutinesShow,
        after: Option<String>,
        limit: u32,
    ) -> Result<RoutinePage, ApiError> {
        Ok(self
            .inner
            .search_routines(query, show.into(), after, limit)
            .await?
            .into())
    }

    pub async fn count_routines(&self, show: RoutinesShow) -> Result<u32, ApiError> {
        Ok(self.inner.count_routines(show.into()).await?)
    }

    /// The next routine due, by its schedule or before a coming meeting; nil while all are paused.
    pub async fn get_next_routine_run(&self) -> Result<Option<NextRoutineRun>, ApiError> {
        Ok(self.inner.get_next_routine_run().await?.map(Into::into))
    }

    pub async fn get_routine(&self, id: String) -> Result<RoutineRow, ApiError> {
        Ok(self.inner.get_routine(id).await?.into())
    }

    /// Saves a new routine or a routine's changes; returns its id.
    pub async fn save_routine(&self, draft: RoutineDraft) -> Result<String, ApiError> {
        Ok(self.inner.save_routine(draft.into()).await?)
    }

    pub async fn set_routine_enabled(&self, id: String, enabled: bool) -> Result<(), ApiError> {
        Ok(self.inner.set_routine_enabled(id, enabled).await?)
    }

    /// What goes with a routine, for its confirmation.
    pub async fn count_routine_contents(&self, id: String) -> Result<RoutineContents, ApiError> {
        Ok(self.inner.count_routine_contents(id).await?.into())
    }

    /// Deletes a routine with its runs and results.
    pub async fn delete_routine(&self, id: String) -> Result<(), ApiError> {
        Ok(self.inner.delete_routine(id).await?)
    }

    /// Runs a routine now, even one that is off; returns its run.
    pub async fn run_routine(&self, id: String) -> Result<String, ApiError> {
        Ok(self.inner.run_routine(id).await?)
    }

    /// Try It on a drafted routine's card: saves it turned off and runs it once; returns its run.
    pub async fn try_routine(&self, message_id: String, call_id: String) -> Result<String, ApiError> {
        Ok(self.inner.try_routine(message_id, call_id).await?)
    }

    pub async fn list_runs(
        &self,
        routine: String,
        cursor: Option<ItemCursor>,
        limit: u32,
    ) -> Result<RunPage, ApiError> {
        Ok(self
            .inner
            .list_runs(routine, cursor.map(Into::into), limit)
            .await?
            .into())
    }

    pub async fn get_run(&self, id: String) -> Result<RoutineRun, ApiError> {
        Ok(self.inner.get_run(id).await?.into())
    }

    pub async fn stop_run(&self, id: String) -> Result<(), ApiError> {
        Ok(self.inner.stop_run(id).await?)
    }

    /// Runs a failed or stopped run again.
    pub async fn retry_run(&self, id: String) -> Result<(), ApiError> {
        Ok(self.inner.retry_run(id).await?)
    }

    /// The user opened a run's result.
    pub async fn mark_run_seen(&self, id: String) -> Result<(), ApiError> {
        Ok(self.inner.mark_run_seen(id).await?)
    }

    /// The tools a routine can use now.
    pub async fn list_routine_tools(&self) -> Result<RoutineTools, ApiError> {
        Ok(self.inner.list_routine_tools().await?.into())
    }

    pub async fn get_routine_settings(&self) -> Result<RoutineSettings, ApiError> {
        Ok(self.inner.get_routine_settings().await?.into())
    }

    pub async fn update_routine_settings(&self, change: RoutineSettingsChange) -> Result<(), ApiError> {
        Ok(self.inner.update_routine_settings(change.into()).await?)
    }

    // ── Activity and the menu bar ──

    /// The live work in the order the app shows it, with its summary; `ActivityChanged` says when to read it again.
    pub fn get_activity(&self) -> ActivityView {
        self.inner.get_activity().into()
    }

    /// Clear Finished: done, failed and cancelled rows go.
    pub fn clear_finished_activity(&self) {
        let _runtime = self.runtime.enter();
        self.inner.clear_finished_activity();
    }

    /// The menu bar item's menu as it is now (read as it opens).
    pub async fn get_menu_model(&self) -> Result<MenuModel, ApiError> {
        Ok(self.inner.get_menu_model().await?.into())
    }

    /// The menu bar's Record or Join & Record for the next meeting, as its reminder's buttons do.
    pub fn record_next_meeting(&self, occurrence: String, join: bool) {
        let _runtime = self.runtime.enter();
        self.inner.record_next_meeting(occurrence, join);
    }

    // ── Models ──

    /// Every curated local model and its state.
    pub async fn list_local_models(&self) -> Result<Vec<LocalModelInfo>, ApiError> {
        Ok(convert_all(self.inner.list_local_models().await?))
    }

    /// Starts a download; progress arrives as `ModelDownloadProgressed` and `ModelDownloadFinished`.
    pub fn start_model_download(&self, id: String) -> Result<(), ApiError> {
        let _runtime = self.runtime.enter();
        Ok(self.inner.start_model_download(id)?)
    }

    pub fn cancel_model_download(&self, id: String) -> Result<(), ApiError> {
        let _runtime = self.runtime.enter();
        Ok(self.inner.cancel_model_download(id)?)
    }

    pub async fn delete_model(&self, id: String) -> Result<(), ApiError> {
        Ok(self.inner.delete_model(id).await?)
    }

    /// The memory llama.cpp projects for a downloaded chat model at a context size and KV cache type, bytes.
    pub async fn get_model_memory(&self, id: String, context_tokens: u32, kv_type: KvType) -> Result<u64, ApiError> {
        Ok(self.inner.get_model_memory(id, context_tokens, kv_type.into()).await?)
    }

    /// Bytes free for downloads.
    pub async fn get_free_space(&self) -> Result<u64, ApiError> {
        Ok(self.inner.get_free_space().await?)
    }

    /// The on-device engine runs with settings that have changed since it started: Restart applies them.
    pub async fn is_engine_restart_pending(&self) -> bool {
        self.inner.is_engine_restart_pending().await
    }

    /// Restarts the on-device engine with the current settings.
    pub async fn restart_engine(&self) -> Result<(), ApiError> {
        Ok(self.inner.restart_engine().await?)
    }

    /// Moves where models live (nil: the app's own folder) and saves the choice; true when it changed.
    pub async fn set_model_directory(&self, dir: Option<String>) -> Result<bool, ApiError> {
        Ok(self.inner.set_model_directory(dir).await?)
    }

    /// The model directory Settings saved; nil: the app's own folder.
    pub async fn get_model_directory(&self) -> Result<Option<String>, ApiError> {
        Ok(self.inner.get_model_directory().await?)
    }

    /// Settings › Analytics: `period` stepped back `offset` times, split by model or use case.
    pub async fn get_usage_report(
        &self,
        period: UsagePeriod,
        offset: u32,
        split: UsageSplit,
        first_weekday: u8,
    ) -> Result<UsageReport, ApiError> {
        Ok(self
            .inner
            .get_usage_report(period.into(), offset, split.into(), first_weekday)
            .await?
            .into())
    }

    /// Settings › Analytics › a model or use case (`key`, as the report gives it) in the period.
    pub async fn get_usage_part(
        &self,
        period: UsagePeriod,
        offset: u32,
        split: UsageSplit,
        key: String,
        first_weekday: u8,
    ) -> Result<UsagePartPage, ApiError> {
        Ok(self
            .inner
            .get_usage_part(period.into(), offset, split.into(), key, first_weekday)
            .await?
            .into())
    }

    /// Settings › Analytics › Tools: the tools the AI used in the period, most used first.
    pub async fn list_usage_tools(
        &self,
        period: UsagePeriod,
        offset: u32,
        first_weekday: u8,
    ) -> Result<Vec<ToolBreakdown>, ApiError> {
        Ok(convert_all(
            self.inner
                .list_usage_tools(period.into(), offset, first_weekday)
                .await?,
        ))
    }

    /// Settings › Analytics › Prices: every used or saved model with its price and where it comes from.
    pub async fn list_model_prices(&self) -> Result<Vec<PriceRow>, ApiError> {
        Ok(convert_all(self.inner.list_model_prices().await?))
    }

    pub async fn summarize_usage(&self, query: UsageQuery) -> Result<UsageSummary, ApiError> {
        Ok(self.inner.summarize_usage(query.into()).await?.into())
    }

    pub async fn list_session_usage(&self, session_id: String) -> Result<Vec<SessionUsageRow>, ApiError> {
        Ok(convert_all(self.inner.list_session_usage(session_id).await?))
    }

    // ── Speech ──

    /// The voices `engine` speaks in, as known now. Nothing is fetched.
    pub async fn list_voices(&self, engine: ReadAloudEngine) -> Result<VoiceList, ApiError> {
        Ok(self.inner.list_voices(engine.into()).await?.into())
    }

    /// Asks the company behind `engine` for its voices when the kept list is over a day old; a failure leaves that list.
    pub async fn refresh_voices(&self, engine: ReadAloudEngine) -> Result<(), ApiError> {
        Ok(self.inner.refresh_voices(engine.into()).await?)
    }

    /// Speaks a reply in the Read Aloud engine and voice; its chunk, mark and finish events carry `request_id`.
    pub async fn speak_reply(&self, request_id: u64, text: String) -> Result<(), ApiError> {
        Ok(self.inner.speak_reply(request_id, text).await?)
    }

    /// Plays the voice sample in `engine` and `voice`; returns once spoken or stopped.
    pub async fn speak_sample(&self, engine: ReadAloudEngine, voice: Option<String>) -> Result<(), ApiError> {
        Ok(self.inner.speak_sample(engine.into(), voice).await?)
    }

    /// Save audio: a reply spoken in the read-aloud voice, kept in Gallery › Audio; returns its app path.
    pub async fn save_speech(&self, text: String) -> Result<String, ApiError> {
        Ok(self.inner.save_speech(text).await?)
    }

    pub fn stop_speech(&self) {
        let _runtime = self.runtime.enter();
        self.inner.stop_speech();
    }

    // ── Providers ──

    /// Settings › Providers. `scan_this_device` also probes the known apps' ports (Rescan).
    pub async fn list_provider_settings(&self, scan: ProviderScan) -> Result<ProviderSettings, ApiError> {
        Ok(self.inner.list_provider_settings(scan.into()).await?.into())
    }

    /// Makes one change to a provider, keeping the rest of its row.
    pub async fn update_providers(&self, change: ProviderChange) -> Result<(), ApiError> {
        Ok(self.inner.update_providers(change.into()).await?)
    }

    /// Test Connection: lists the provider's models and saves the outcome.
    pub async fn test_provider(&self, provider: String) -> Result<ConnectionCheck, ApiError> {
        Ok(self.inner.test_provider(provider).await?.into())
    }

    pub async fn delete_provider(&self, provider: String) -> Result<(), ApiError> {
        Ok(self.inner.delete_provider(provider).await?)
    }

    /// A saved provider's models, from its own list (Add Model).
    pub async fn list_provider_models(&self, provider: String) -> Result<Vec<ProviderModel>, ApiError> {
        Ok(convert_all(self.inner.list_provider_models(provider).await?))
    }

    /// Adds the server answering at an address, switched on.
    pub async fn add_local_server(&self, address: String) -> Result<AddServerOutcome, ApiError> {
        Ok(self.inner.add_local_server(address).await?.into())
    }

    /// Settings › Providers › On this device › Memory.
    pub async fn get_engine_settings(&self) -> Result<EngineSettings, ApiError> {
        Ok(self.inner.get_engine_settings().await?.into())
    }

    pub async fn update_engine(&self, change: EngineChange) -> Result<(), ApiError> {
        Ok(self.inner.update_engine(change.into()).await?)
    }

    /// Whether Apple Intelligence can run here, and why not.
    pub fn get_apple_intelligence_status(&self) -> AppleAvailability {
        self.inner.get_apple_intelligence_status().into()
    }

    /// The picker for one job: usable models by provider, then the ones that need setup.
    pub async fn list_model_choices(&self, job: ModelJob) -> Result<GroupedChoices, ApiError> {
        Ok(self.inner.list_model_choices(job.into()).await?.into())
    }

    // ── Recording ──

    /// Starts recording a new meeting. A missing permission is an outcome, not an error.
    pub async fn start_recording(&self, input: RecordInput) -> Result<RecordingStart, ApiError> {
        Ok(self.inner.start_recording(input.into()).await?.into())
    }

    /// Stops the recording; returns its meeting's id (nil when none was running).
    pub async fn stop_recording(&self, save_for_later: bool) -> Result<Option<String>, ApiError> {
        Ok(self.inner.stop_recording(save_for_later).await?)
    }

    pub async fn pause_recording(&self) {
        self.inner.pause_recording().await;
    }

    pub async fn resume_recording(&self) -> Result<(), ApiError> {
        Ok(self.inner.resume_recording().await?)
    }

    pub async fn get_recorder_state(&self) -> Result<RecorderState, ApiError> {
        Ok(self.inner.get_recorder_state().await?.into())
    }

    /// The recording's notices now (its dropped sources, the in-app question), for a page opened at any time.
    pub fn get_recording_notices(&self, meeting_id: String) -> RecordingNotices {
        self.inner.get_recording_notices(&meeting_id).into()
    }

    /// Keep or Stop on the page's recording check: the same answer as the notification's buttons.
    pub fn answer_recording_check(&self, keep: bool) {
        self.inner.answer_recording_check(keep);
    }

    /// The in-call transcript as the screen shows it.
    pub fn get_live_draft(&self) -> LiveDraft {
        let _runtime = self.runtime.enter();
        self.inner.get_live_draft().into()
    }

    /// At launch: recordings a quit or crash cut off are mixed, and the meetings left mid-step run that step again.
    pub async fn recover_meetings(&self) -> Result<Vec<String>, ApiError> {
        Ok(self.inner.recover_meetings().await?)
    }

    pub fn get_permission_state(&self, kind: PermissionKind) -> PermissionState {
        let _runtime = self.runtime.enter();
        self.inner.get_permission_state(kind.into()).into()
    }

    /// Asks for `kind` if it was never decided (macOS's own prompt) and waits for the answer; how it stands then.
    pub async fn request_permission(&self, kind: PermissionKind) -> PermissionState {
        self.inner.request_permission(kind.into()).await.into()
    }

    // ── Search ──

    pub async fn get_index_stats(&self) -> Result<IndexStats, ApiError> {
        Ok(self.inner.get_index_stats().await?.into())
    }

    /// Each source of `kind` with its index state.
    pub async fn list_index_states(&self, kind: ItemKind) -> Result<Vec<SourceStatus>, ApiError> {
        Ok(convert_all(self.inner.list_index_states(kind.into()).await?))
    }

    /// Clears `scope`'s index and indexes it all again.
    pub async fn rebuild_index(&self, scope: Scope) -> Result<(), ApiError> {
        Ok(self.inner.rebuild_index(scope.into()).await?)
    }

    // ── Sessions ──

    /// Meetings and chats, newest first, `limit` at a time after `before`.
    pub async fn list_items(
        &self,
        before: Option<ItemCursor>,
        limit: u32,
        filter: ItemFilter,
    ) -> Result<Vec<SessionItem>, ApiError> {
        let items = self
            .inner
            .list_items(before.map(Into::into), limit, filter.into())
            .await?;
        Ok(items
            .into_iter()
            .map(|item| SessionItem {
                kind: item.kind.into(),
                meeting: item.meeting.map(Into::into),
                chat: item.chat.map(Into::into),
            })
            .collect())
    }

    /// The rows of these ids, of one kind.
    pub async fn get_items(&self, kind: ItemKind, ids: Vec<String>) -> Result<Vec<SessionItem>, ApiError> {
        let items = self.inner.get_items(kind.into(), ids).await?;
        Ok(items
            .into_iter()
            .map(|item| SessionItem {
                kind: item.kind.into(),
                meeting: item.meeting.map(Into::into),
                chat: item.chat.map(Into::into),
            })
            .collect())
    }

    pub async fn count_items(&self) -> Result<ItemCounts, ApiError> {
        Ok(self.inner.count_items().await?.into())
    }

    /// A page of meetings, chats and dictations of `kinds` (or all) matching every word of `query`, newest first.
    pub async fn search(
        &self,
        query: String,
        kinds: Vec<SearchKind>,
        cursor: Option<String>,
        limit: u32,
    ) -> Result<SearchPage, ApiError> {
        Ok(self
            .inner
            .search(query, convert_all(kinds), cursor, limit)
            .await?
            .into())
    }

    /// What "@" offers for `words` in `group`, or in every group; `skip` rows of an open group were read before.
    pub async fn find_references(
        &self,
        words: String,
        group: Option<ReferenceGroup>,
        chat_id: Option<String>,
        skip: u32,
    ) -> Result<ReferencePage, ApiError> {
        Ok(self
            .inner
            .find_references(words, group.map(Into::into), chat_id, skip)
            .await?
            .into())
    }

    /// A chat's header (its row, its model), without its messages.
    pub async fn get_chat(&self, id: String) -> Result<ChatThread, ApiError> {
        Ok(self.inner.get_chat(id).await?.into())
    }

    /// Picks the model chat `id` goes on with: any of its provider's (`provider::model`).
    pub async fn set_chat_model(&self, id: String, model: String) -> Result<(), ApiError> {
        Ok(self.inner.set_chat_model(id, model).await?)
    }

    /// Up to `limit` of a chat's messages before `before_seq` (the latest when None), oldest first.
    pub async fn get_chat_messages(
        &self,
        id: String,
        before_seq: Option<i64>,
        limit: u32,
    ) -> Result<ChatMessagePage, ApiError> {
        Ok(self.inner.get_chat_messages(id, before_seq, limit).await?.into())
    }

    /// The place in a document a link in chat `chat_id` opens, by its key; None when nothing there cited it.
    pub async fn find_passage(&self, chat_id: String, key: String) -> Result<Option<ReplySource>, ApiError> {
        Ok(self.inner.find_passage(chat_id, key).await?.map(Into::into))
    }

    /// Saves a chat whole (its messages replace the stored ones).
    pub async fn save_chat(&self, input: ChatsUpsertInput) -> Result<(), ApiError> {
        Ok(self.inner.save_chat(input.into()).await?)
    }

    pub async fn rename_chat(&self, id: String, title: String) -> Result<(), ApiError> {
        Ok(self.inner.rename_chat(id, title).await?)
    }

    /// Deletes a chat and everything it owns.
    pub async fn delete_chat(&self, id: String) -> Result<(), ApiError> {
        Ok(self.inner.delete_chat(id).await?)
    }

    // ── Settings ──

    /// Settings › General.
    pub async fn get_general(&self) -> Result<GeneralSettings, ApiError> {
        Ok(self.inner.get_general().await?.into())
    }

    pub async fn update_general(&self, change: GeneralChange) -> Result<(), ApiError> {
        Ok(self.inner.update_general(change.into()).await?)
    }

    /// Settings › Default Models.
    pub async fn get_default_models(&self) -> Result<DefaultModels, ApiError> {
        Ok(self.inner.get_default_models().await?.into())
    }

    pub async fn update_default_models(&self, change: DefaultModelsChange) -> Result<(), ApiError> {
        Ok(self.inner.update_default_models(change.into()).await?)
    }

    /// Default Models › Provider defaults: each set the user can apply, in order.
    pub async fn list_default_sets(&self) -> Result<Vec<DefaultSetRow>, ApiError> {
        Ok(convert_all(self.inner.list_default_sets().await?))
    }

    /// A set's page: each job's model, a default gone from the provider, and the provider's own models for the job.
    pub async fn review_default_set(
        &self,
        provider: String,
        set: Option<OnDeviceSet>,
    ) -> Result<DefaultSetReview, ApiError> {
        Ok(self
            .inner
            .review_default_set(provider, set.map(Into::into))
            .await?
            .into())
    }

    /// Makes `provider`'s set the default for every job, `choices` in place of its defaults.
    pub async fn apply_default_set(
        &self,
        provider: String,
        set: Option<OnDeviceSet>,
        choices: Vec<JobChoice>,
    ) -> Result<(), ApiError> {
        Ok(self
            .inner
            .apply_default_set(provider, set.map(Into::into), convert_all(choices))
            .await?)
    }

    /// Settings › Notifications.
    pub async fn get_notifications(&self) -> Result<NotificationSettings, ApiError> {
        Ok(self.inner.get_notifications().await?.into())
    }

    pub async fn update_notifications(&self, change: NotificationsChange) -> Result<(), ApiError> {
        Ok(self.inner.update_notifications(change.into()).await?)
    }

    /// An integration's switch and the fields it carries.
    pub async fn get_integration(&self, kind: IntegrationKind) -> Result<IntegrationSetting, ApiError> {
        Ok(self.inner.get_integration(kind.into()).await?.into())
    }

    pub async fn update_integration(&self, kind: IntegrationKind, change: IntegrationChange) -> Result<(), ApiError> {
        Ok(self.inner.update_integration(kind.into(), change.into()).await?)
    }

    /// One Reminders sync: what changed in `found` comes back to the to-dos.
    pub async fn sync_reminders(
        &self,
        found: Vec<FoundReminder>,
        scheme: String,
        pull_only: bool,
    ) -> Result<Option<RemindersPlan>, ApiError> {
        let found = found.into_iter().map(Into::into).collect();
        Ok(self
            .inner
            .sync_reminders(found, scheme, pull_only)
            .await?
            .map(Into::into))
    }

    /// The reminder writes the app saved: their to-dos count as synced, as written.
    pub async fn confirm_reminders_written(&self, written: Vec<ReminderWrite>) -> Result<(), ApiError> {
        let written = written.into_iter().map(Into::into).collect();
        Ok(self.inner.confirm_reminders_written(written).await?)
    }

    /// The to-dos the app had marked as sent to Reminders (its old state), handed over once.
    pub async fn import_reminders_sent(&self, todo_ids: Vec<String>) -> Result<(), ApiError> {
        Ok(self.inner.import_reminders_sent(todo_ids).await?)
    }

    /// Opens a note in Apple Notes.
    pub async fn show_apple_note(&self, id: String) -> Result<(), ApiError> {
        Ok(self.inner.show_apple_note(id).await?)
    }

    /// Settings › Storage.
    pub async fn get_storage_settings(&self) -> Result<StorageSettings, ApiError> {
        Ok(self.inner.get_storage_settings().await?.into())
    }

    /// Sets a class's keeping period; what is now too old is removed.
    pub async fn update_storage(&self, change: StorageChange) -> Result<(), ApiError> {
        Ok(self.inner.update_storage(change.into()).await?)
    }

    /// Deletes everything of one class now.
    pub async fn delete_all(&self, class: RetentionClass) -> Result<(), ApiError> {
        Ok(self.inner.delete_all(class.into()).await?)
    }

    /// Removes the cache's files; they are fetched again when needed.
    pub async fn clear_cache(&self) -> Result<(), ApiError> {
        Ok(self.inner.clear_cache().await?)
    }

    /// Fetches models.dev's catalog again; false when it couldn't be reached.
    pub async fn refresh_model_catalog(&self) -> bool {
        self.inner.refresh_model_catalog().await
    }

    // ── Notifications ──

    pub fn get_notification_status(&self) -> NotificationStatus {
        let _runtime = self.runtime.enter();
        self.inner.get_notification_status().into()
    }

    /// Raises the system prompt when undecided; finishes once it's answered.
    pub async fn request_notification_permission(&self) -> Result<NotificationStatus, ApiError> {
        Ok(self.inner.request_notification_permission().await?.into())
    }

    /// The user answered a notification: it reaches its handlers and goes out as `NotificationAnswered`.
    pub fn answer_notification(&self, response: NotificationResponse) {
        let _runtime = self.runtime.enter();
        self.inner.answer_notification(response.into());
    }

    // ── Calendar and call detection ──

    /// Upcoming's events between two Unix-ms times, with what each offers now and the meeting recorded from it.
    pub async fn list_upcoming(&self, start_at: i64, end_at: i64) -> Result<UpcomingWeek, ApiError> {
        Ok(self.inner.list_upcoming(start_at, end_at).await?.into())
    }

    /// The calendar's events changed: `CalendarChanged` goes out.
    pub fn report_calendar_changed(&self) {
        let _runtime = self.runtime.enter();
        self.inner.report_calendar_changed();
    }

    /// A calendar reminder was answered: its call (one of `keys`) isn't offered again before `until_ms`.
    pub fn snooze_calendar_call(&self, keys: Vec<String>, until_ms: i64) {
        let _runtime = self.runtime.enter();
        self.inner.snooze_calendar_call(keys, until_ms);
    }

    // ── Hex ──

    /// Whether Hex is running, and its models.
    pub async fn get_hex_status(&self) -> Result<HexStatus, ApiError> {
        Ok(self.inner.get_hex_status().await?.into())
    }

    /// The Hex row's state: the meeting watcher and the last catch-up.
    pub fn get_hex_sync(&self) -> HexSyncState {
        self.inner.get_hex_sync().into()
    }

    /// Sync now: imports every finished Hex meeting not yet in the app (one run at a time); the state after.
    pub async fn sync_hex(&self) -> Result<HexSyncState, ApiError> {
        Ok(self.inner.sync_hex().await?.into())
    }

    /// The app came forward: reminders macOS refused go out if it allows them now, and Hex catches up when due.
    pub async fn note_app_active(&self) -> Result<(), ApiError> {
        Ok(self.inner.note_app_active().await?)
    }

    // ── Voice conversations ──

    /// Opens a voice conversation: it listens at once, and answers once its models are loaded.
    pub async fn start_conversation(&self, input: ConversationInput) -> Result<ConversationStart, ApiError> {
        Ok(self.inner.start_conversation(input.into()).await?.into())
    }

    /// Ends the open conversation, a paired device's too, and returns once the microphone is free.
    pub async fn end_conversation(&self) {
        self.inner.end_conversation().await;
    }

    // ── Transcription ──

    /// Starts a dictation with the chosen speech model; its id, once it is `Starting` and before the model loads.
    pub async fn start_dictation(&self) -> Result<DictationStart, ApiError> {
        Ok(self.inner.start_dictation().await?.into())
    }

    /// Stops dictation `id`'s recording: its words are finished, kept, and end it with `intent`. Nothing for another id.
    pub fn stop_dictation(&self, id: String, intent: DictationIntent) {
        self.inner.stop_dictation(id, intent.into());
    }

    /// Ends dictation `id` at once; nothing is kept. Nothing for another id.
    pub fn cancel_dictation(&self, id: String) {
        self.inner.cancel_dictation(id);
    }

    /// The dictation running now and where it is: what a lagged event stream missed. Nil when none runs.
    pub fn get_dictation_state(&self) -> Option<DictationSnapshot> {
        self.inner.get_dictation_state().map(Into::into)
    }

    /// The running dictation's band levels from now on, newest only.
    pub fn subscribe_dictation_levels(&self) -> Arc<DictationLevelsStream> {
        Arc::new(DictationLevelsStream::new(self.inner.subscribe_dictation_levels()))
    }

    /// A dictation made outside the app couldn't be pasted where it was spoken: says so, and where its words are kept.
    pub async fn note_dictation_unpasted(&self, id: String, text: String) {
        self.inner.note_dictation_unpasted(id, text).await;
    }

    /// A page of `limit` dictations after `cursor` (a page's `next`), newest first.
    pub async fn list_dictations(&self, cursor: Option<String>, limit: u32) -> Result<DictationPage, ApiError> {
        Ok(self.inner.list_dictations(cursor, limit).await?.into())
    }

    pub async fn save_dictation(&self, dictation: SpokenDictation) -> Result<(), ApiError> {
        Ok(self.inner.save_dictation(dictation.into()).await?)
    }

    pub async fn delete_dictation(&self, id: String) -> Result<(), ApiError> {
        Ok(self.inner.delete_dictation(id).await?)
    }

    /// The speech models the picker offers, each ready or with its next step.
    pub async fn list_speech_models(&self) -> Result<Vec<SpeechModelOption>, ApiError> {
        Ok(convert_all(self.inner.list_speech_models().await?))
    }

    pub async fn get_apple_speech_status(&self) -> Result<AppleSpeechStatus, ApiError> {
        Ok(self.inner.get_apple_speech_status().await?.into())
    }

    /// The Speech Recognition prompt (only while undecided); whether it's granted.
    pub async fn request_apple_speech_access(&self) -> Result<bool, ApiError> {
        Ok(self.inner.request_apple_speech_access().await?)
    }

    /// Downloads Apple's speech model for the user's language when it is missing.
    pub async fn prepare_apple_speech(&self) -> Result<(), ApiError> {
        Ok(self.inner.prepare_apple_speech().await?)
    }
}
