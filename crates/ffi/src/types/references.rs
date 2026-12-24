//! What "@" offers in a message, and what a message carries.

use super::{TextRange, convert_all};

/// What a reference points to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum ReferenceKind {
    Skill,
    Tool,
    App,
    Meeting,
    Entity,
    File,
    Chat,
}

impl From<roci_api::ReferenceKind> for ReferenceKind {
    fn from(kind: roci_api::ReferenceKind) -> Self {
        use roci_api::ReferenceKind as Api;
        match kind {
            Api::Skill => Self::Skill,
            Api::Tool => Self::Tool,
            Api::App => Self::App,
            Api::Meeting => Self::Meeting,
            Api::Entity => Self::Entity,
            Api::File => Self::File,
            Api::Chat => Self::Chat,
        }
    }
}

impl From<ReferenceKind> for roci_api::ReferenceKind {
    fn from(kind: ReferenceKind) -> Self {
        match kind {
            ReferenceKind::Skill => Self::Skill,
            ReferenceKind::Tool => Self::Tool,
            ReferenceKind::App => Self::App,
            ReferenceKind::Meeting => Self::Meeting,
            ReferenceKind::Entity => Self::Entity,
            ReferenceKind::File => Self::File,
            ReferenceKind::Chat => Self::Chat,
        }
    }
}

/// Something a question names with "@": what it is, which one, and its name when it was picked.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct Reference {
    pub kind: ReferenceKind,
    /// Its id; a tool's or app's name, a file's app path.
    pub id: String,
    pub label: String,
}

impl From<roci_api::Reference> for Reference {
    fn from(reference: roci_api::Reference) -> Self {
        Self {
            kind: reference.kind.into(),
            id: reference.id,
            label: reference.label,
        }
    }
}

impl From<Reference> for roci_api::Reference {
    fn from(reference: Reference) -> Self {
        Self {
            kind: reference.kind.into(),
            id: reference.id,
            label: reference.label,
        }
    }
}

/// A reference as a message carries it.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct SentReference {
    pub reference: Reference,
    /// Its label's place in the message's text, in UTF-8 bytes; none for one beside the text.
    pub range: Option<TextRange>,
    /// A file goes to the model whole instead of being looked up as needed.
    pub send_whole: bool,
}

impl From<roci_api::SentReference> for SentReference {
    fn from(sent: roci_api::SentReference) -> Self {
        Self {
            reference: sent.reference.into(),
            range: sent.range.map(Into::into),
            send_whole: sent.send_whole,
        }
    }
}

impl From<SentReference> for roci_api::SentReference {
    fn from(sent: SentReference) -> Self {
        Self {
            reference: sent.reference.into(),
            range: sent.range.map(Into::into),
            send_whole: sent.send_whole,
        }
    }
}

/// A message's reference as the chat shows it.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ShownReference {
    pub sent: SentReference,
    /// An entity's type or a file's media type; empty for the rest.
    pub sort: String,
    /// What it points to was deleted since.
    pub is_deleted: bool,
}

impl From<roci_api::ShownReference> for ShownReference {
    fn from(shown: roci_api::ShownReference) -> Self {
        Self {
            sent: shown.sent.into(),
            sort: shown.sort,
            is_deleted: shown.is_deleted,
        }
    }
}

/// The groups "@" lists things in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum ReferenceGroup {
    Recent,
    Skills,
    Tools,
    Meetings,
    People,
    Files,
    Chats,
}

impl From<roci_api::ReferenceGroup> for ReferenceGroup {
    fn from(group: roci_api::ReferenceGroup) -> Self {
        use roci_api::ReferenceGroup as Api;
        match group {
            Api::Recent => Self::Recent,
            Api::Skills => Self::Skills,
            Api::Tools => Self::Tools,
            Api::Meetings => Self::Meetings,
            Api::People => Self::People,
            Api::Files => Self::Files,
            Api::Chats => Self::Chats,
        }
    }
}

impl From<ReferenceGroup> for roci_api::ReferenceGroup {
    fn from(group: ReferenceGroup) -> Self {
        match group {
            ReferenceGroup::Recent => Self::Recent,
            ReferenceGroup::Skills => Self::Skills,
            ReferenceGroup::Tools => Self::Tools,
            ReferenceGroup::Meetings => Self::Meetings,
            ReferenceGroup::People => Self::People,
            ReferenceGroup::Files => Self::Files,
            ReferenceGroup::Chats => Self::Chats,
        }
    }
}

/// Whether a reference can be used in the next message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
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

impl From<roci_api::ReferenceState> for ReferenceState {
    fn from(state: roci_api::ReferenceState) -> Self {
        use roci_api::ReferenceState as Api;
        match state {
            Api::Ready => Self::Ready,
            Api::OffInTools => Self::OffInTools,
            Api::NeedsImageModel => Self::NeedsImageModel,
            Api::MemoryOff => Self::MemoryOff,
            Api::NotConnected => Self::NotConnected,
            Api::ModelTakesNoTools => Self::ModelTakesNoTools,
            Api::ModelHasNoWebSearch => Self::ModelHasNoWebSearch,
        }
    }
}

/// One thing "@" offers.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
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

impl From<roci_api::ReferenceRow> for ReferenceRow {
    fn from(row: roci_api::ReferenceRow) -> Self {
        Self {
            reference: row.reference.into(),
            detail: row.detail,
            label_ranges: convert_all(row.label_ranges),
            at: row.at,
            is_live: row.is_live,
            state: row.state.into(),
        }
    }
}

/// A group's rows; none while only its name is offered.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ReferenceSection {
    pub group: ReferenceGroup,
    pub rows: Vec<ReferenceRow>,
}

impl From<roci_api::ReferenceSection> for ReferenceSection {
    fn from(section: roci_api::ReferenceSection) -> Self {
        Self {
            group: section.group.into(),
            rows: convert_all(section.rows),
        }
    }
}

/// What "@" shows now.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ReferencePage {
    pub sections: Vec<ReferenceSection>,
    /// The open group has more rows after these.
    pub has_more: bool,
}

impl From<roci_api::ReferencePage> for ReferencePage {
    fn from(page: roci_api::ReferencePage) -> Self {
        Self {
            sections: convert_all(page.sections),
            has_more: page.has_more,
        }
    }
}
