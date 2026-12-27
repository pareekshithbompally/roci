//! What starting a voice conversation came to.

use std::sync::Arc;

use super::{PermissionKind, PermissionState};
use crate::streams::ConversationStream;

/// What starting a conversation came to.
#[derive(uniffi::Enum)]
pub enum ConversationStart {
    Started {
        conversation: Arc<ConversationStream>,
    },
    MissingPermission {
        kind: PermissionKind,
        state: PermissionState,
    },
}

impl From<roci_api::ConversationStart> for ConversationStart {
    fn from(start: roci_api::ConversationStart) -> Self {
        match start {
            roci_api::ConversationStart::Started(stream) => Self::Started {
                conversation: Arc::new(ConversationStream::new(stream)),
            },
            roci_api::ConversationStart::MissingPermission { kind, state } => Self::MissingPermission {
                kind: kind.into(),
                state: state.into(),
            },
        }
    }
}
