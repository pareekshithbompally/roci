//! The calls a paired device can make. Both ends are made from this one table, so they can't disagree.

use std::net::Ipv4Addr;

/// Hands the table to `$make`. `asks` waits for its answer, `tells` can fail at once, `reads` never fails; all as in ffi's
/// `Backend`, whose method of the same name answers.
#[macro_export]
macro_rules! with_calls {
    ($make:ident) => {
        $make! {
            /// Which features run on the computer.
            reads capabilities() -> Capabilities;

            // Chats
            /// Chats and other items, newest first.
            asks list_items(before: Option<ItemCursor>, limit: u32, filter: ItemFilter) -> Vec<SessionItem>;
            asks get_items(kind: ItemKind, ids: Vec<String>) -> Vec<SessionItem>;
            asks count_items() -> ItemCounts;
            asks get_chat(id: String) -> ChatThread;
            asks get_chat_messages(id: String, before_seq: Option<i64>, limit: u32) -> ChatMessagePage;
            asks rename_chat(id: String, title: String) -> ();
            asks delete_chat(id: String) -> ();
            /// Stops the reply being written in a chat, whoever asked for it.
            reads stop_reply(session_id: String) -> ();
            asks set_chat_model(id: String, model: String) -> ();
            asks get_chat_usage(chat_id: String) -> Option<ChatUsage>;
            /// The source a reply's link points to.
            asks find_passage(chat_id: String, key: String) -> Option<ReplySource>;

            // The composer
            asks find_references(words: String, group: Option<ReferenceGroup>, chat_id: Option<String>, skip: u32) -> ReferencePage;
            asks get_chat_tools(chat_id: Option<String>) -> ChatToolsMenu;
            asks get_attach_options(chat_id: Option<String>) -> AttachOptions;
            asks list_model_choices(job: ModelJob) -> GroupedChoices;
            asks get_default_models() -> DefaultModels;
            asks update_default_models(change: DefaultModelsChange) -> ();

            // Custom Vocabulary
            asks get_personalization() -> Personalization;
            asks update_personalization(change: PersonalizationChange) -> Option<PersonalizationProblem>;

            // What a reply asks
            asks answer_proposal(message_id: String, call_id: String, approved: bool, edits: ProposalEdits) -> ProposedWrite;
            asks undo_proposal(message_id: String, call_id: String) -> ProposedWrite;
            tells answer_mcp_approval(call_id: String, decision: McpDecision) -> ();

            // Files and artifacts
            asks find_kept_file(source: String) -> Option<String>;
            asks get_knowledge_file(path: String) -> Option<KnowledgeFile>;
            asks get_artifact(id: String) -> ArtifactPage;
            asks find_artifact(path: String) -> Option<Artifact>;
            asks list_chat_artifacts(chat_id: String) -> Vec<Artifact>;

            // The Gallery
            asks list_gallery(kind: GalleryKind, tag: Option<String>, before: Option<ItemCursor>, limit: u32) -> Vec<GalleryItem>;
            asks count_gallery(kind: GalleryKind, tag: Option<String>) -> i64;
            asks get_gallery_item(path: String) -> Option<GalleryItem>;
            asks list_artifact_tags() -> Vec<String>;
            asks delete_asset(id: String) -> ();

            // Dictations and search
            asks list_dictations(cursor: Option<String>, limit: u32) -> DictationPage;
            asks delete_dictation(id: String) -> ();
            /// Keeps a dictation made on the device; one sent again changes nothing.
            asks save_dictation(dictation: SpokenDictation) -> ();
            asks search(query: String, kinds: Vec<SearchKind>, cursor: Option<String>, limit: u32) -> SearchPage;
        }
    };
}

/// The calls that aren't in the table: each has its own shape on both ends, or isn't the backend's to answer.
pub mod stream_calls {
    /// `ChatInput` in; `ReplyStart`, then every `ChatEvent`, out.
    pub const STREAM_CHAT: &str = "stream_chat";
    /// `RetryInput` in; the same out.
    pub const RETRY_REPLY: &str = "retry_reply";
    /// A chat's id in; the `ReplyStart` of the reply being written there, or null for none, then every `ChatEvent`, out.
    pub const JOIN_REPLY: &str = "join_reply";
    /// Nothing in; an empty event once it is listening, then every `ApiEvent`, out.
    pub const SUBSCRIBE_EVENTS: &str = "subscribe_events";
    /// `FileRequest` in; the file's bytes out, a piece at a time.
    pub const FETCH_FILE: &str = "fetch_file";
    /// The name of a file every artifact's page may load in; its bytes out, a piece at a time.
    pub const FETCH_RUNTIME_FILE: &str = "fetch_runtime_file";
    /// `FilePiece` and its bytes in; where the computer keeps the file out.
    pub const SEND_FILE_PIECE: &str = "send_file_piece";
    /// Nothing in; `ComputerReach` out.
    pub const GET_REACH: &str = "get_reach";
    /// `ConversationInput` in, then a `DeviceMessage` for each piece of sound; every `ConversationMessage` out.
    pub const CONVERSE: &str = "converse";
    /// Nothing in, then `DeviceMessage`s up to `Finished`; every `WritingMessage` out.
    pub const TRANSCRIBE_SPEECH: &str = "transcribe_speech";
}

/// How much of a file crosses at a time: small enough that a reply's words never wait behind one.
pub const FILE_PIECE: usize = 256 * 1024;

/// Where a computer can be reached.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, uniffi::Record)]
pub struct ComputerReach {
    /// The closest network first.
    pub addresses: Vec<String>,
    /// One of them works from any network.
    pub works_away: bool,
}

/// Whether `address`, with or without a port, is one Tailscale gives (100.64.0.0/10), which works from any network.
#[uniffi::export]
pub fn is_tailscale_address(address: String) -> bool {
    let host = address.rsplit_once(':').map_or(address.as_str(), |(host, _)| host);
    let octets = host.parse().map(|host: Ipv4Addr| host.octets());
    matches!(octets, Ok([100, 64..=127, ..]))
}

/// The first thing a reply's stream says.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ReplyStart {
    pub session_id: String,
    pub question_id: String,
    pub reply_id: String,
    /// What a reply that was joined had written, as events.
    #[serde(default)]
    pub written: Vec<crate::ChatEvent>,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RetryInput {
    pub session_id: String,
    pub reasoning_effort: crate::ReasoningEffort,
}

/// A kept file, by its app path.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FileRequest {
    pub path: String,
}

/// Part of a file a device sends with a question.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FilePiece {
    /// The device's own id for this file.
    pub upload: String,
    pub filename: String,
    pub offset: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_tailscales_own_range_works_from_any_network() {
        let is_away = |address: &str| is_tailscale_address(address.to_owned());
        assert!(
            ["100.64.0.1", "100.127.255.254:47600", "100.101.102.103"]
                .into_iter()
                .all(is_away)
        );
        assert!(
            !["100.63.0.1", "100.128.0.1", "192.168.1.4:47600", "studio.local:47600"]
                .into_iter()
                .any(is_away)
        );
    }
}
