//! What "@" offers in a message, and what a message carries.

use serde::{Deserialize, Serialize};

use crate::TextRange;

/// What a reference points to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum ReferenceKind {
    Skill,
    Tool,
    App,
    Meeting,
    Entity,
    File,
    Chat,
}

/// Something a question names with "@": what it is, which one, and its name when it was picked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct Reference {
    pub kind: ReferenceKind,
    /// Its id; a tool's or app's name, a file's app path.
    pub id: String,
    pub label: String,
}

/// A reference as a message carries it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct SentReference {
    pub reference: Reference,
    /// Its label's place in the message's text, in UTF-8 bytes; none for one beside the text.
    pub range: Option<TextRange>,
    /// A file goes to the model whole instead of being looked up as needed.
    pub send_whole: bool,
}

/// A message's reference as the chat shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct ShownReference {
    pub sent: SentReference,
    /// An entity's type or a file's media type; empty for the rest.
    pub sort: String,
    /// What it points to was deleted since.
    pub is_deleted: bool,
}

/// The groups "@" lists things in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum ReferenceGroup {
    Recent,
    Skills,
    Tools,
    Meetings,
    People,
    Files,
    Chats,
}

/// Whether a reference can be used in the next message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum ReferenceState {
    Ready,
    /// Off in the Tools menu: naming it uses it for this message.
    OffInTools,
    NeedsImageModel,
    /// Memory is off in Personalization.
    MemoryOff,
    /// The app is on but not connected now.
    NotConnected,
    /// The chat's model can't call tools.
    ModelTakesNoTools,
    /// The chat's model can't search the web.
    ModelHasNoWebSearch,
}

/// One thing "@" offers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct ReferenceRow {
    pub reference: Reference,
    /// A skill's description, an entity's type or a file's media type; empty for the rest.
    pub detail: String,
    /// Where the words typed are in its label.
    pub label_ranges: Vec<TextRange>,
    /// When a meeting or file was made, or a chat last written in, Unix ms.
    pub at: Option<i64>,
    /// The meeting being recorded now.
    pub is_live: bool,
    pub state: ReferenceState,
}

/// A group's rows; none while only its name is offered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct ReferenceSection {
    pub group: ReferenceGroup,
    pub rows: Vec<ReferenceRow>,
}

/// What "@" shows now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct ReferencePage {
    pub sections: Vec<ReferenceSection>,
    /// The open group has more rows after these.
    pub has_more: bool,
}
