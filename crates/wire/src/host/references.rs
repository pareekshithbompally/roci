//! From the backend's references types to the wire's, and back.

use super::*;
use crate::*;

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

impl From<roci_api::ShownReference> for ShownReference {
    fn from(shown: roci_api::ShownReference) -> Self {
        Self {
            sent: shown.sent.into(),
            sort: shown.sort,
            is_deleted: shown.is_deleted,
        }
    }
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

impl From<roci_api::ReferenceSection> for ReferenceSection {
    fn from(section: roci_api::ReferenceSection) -> Self {
        Self {
            group: section.group.into(),
            rows: convert_all(section.rows),
        }
    }
}

impl From<roci_api::ReferencePage> for ReferencePage {
    fn from(page: roci_api::ReferencePage) -> Self {
        Self {
            sections: convert_all(page.sections),
            has_more: page.has_more,
        }
    }
}
