//! Voice conversations: what the app hears of one, and what starting it came to.

use std::sync::Arc;

use roci_core::conversation as core_conversation;
use roci_core::speech::duplex;

use super::{McpApprovalRequest, PermissionKind, PermissionState};
use crate::streams::ConversationStream;
use roci_wire::ApiError;

/// Where a conversation happens.
#[derive(Debug, Clone, uniffi::Record)]
pub struct ConversationInput {
    /// The chat it goes on in; None starts a new one with the first question.
    pub session_id: Option<String>,
    /// A new chat's meeting.
    pub meeting_id: Option<String>,
}

impl From<ConversationInput> for roci_api::ConversationInput {
    fn from(input: ConversationInput) -> Self {
        Self {
            session_id: input.session_id,
            meeting_id: input.meeting_id,
        }
    }
}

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

/// What a conversation is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum ConversationState {
    Starting,
    Listening,
    Thinking,
    Speaking,
    /// A tool waits for an answer on screen.
    NeedsApproval,
    Ended,
}

impl From<core_conversation::ConversationState> for ConversationState {
    fn from(state: core_conversation::ConversationState) -> Self {
        use core_conversation::ConversationState as Core;
        match state {
            Core::Starting => Self::Starting,
            Core::Listening => Self::Listening,
            Core::Thinking => Self::Thinking,
            Core::Speaking => Self::Speaking,
            Core::NeedsApproval => Self::NeedsApproval,
            Core::Ended => Self::Ended,
        }
    }
}

/// What the app hears of a conversation, in order.
#[derive(Debug, Clone, PartialEq, uniffi::Enum)]
pub enum ConversationEvent {
    StateChanged {
        state: ConversationState,
    },
    /// The user's words not answered yet, as they are heard; empty once they are asked.
    WordsHeard {
        text: String,
    },
    /// The question is in the chat, and its reply has begun.
    Asked {
        session_id: String,
        question_id: String,
        reply_id: String,
        text: String,
    },
    /// Reply `reply_id` has words, and waits for the voice to say its first.
    VoiceAwaited {
        reply_id: String,
    },
    /// Reply `reply_id` as far as it has been heard.
    ReplyHeard {
        reply_id: String,
        text: String,
    },
    /// A connected app's tool asks to run: answer with `Backend::answer_mcp_approval`.
    ApprovalNeeded {
        request: McpApprovalRequest,
    },
    ApprovalWithdrawn {
        call_id: String,
    },
    /// Reply `reply_id` is over, heard to its end or stopped: nothing more of it is said.
    ReplyEnded {
        reply_id: String,
    },
    /// The chosen voice failed: a system voice speaks from here on.
    VoiceChanged,
    /// It is over and saved; nothing follows. `error`: why, when nobody ended it.
    Ended {
        error: Option<ApiError>,
    },
}

impl From<roci_api::ConversationEvent> for ConversationEvent {
    fn from(event: roci_api::ConversationEvent) -> Self {
        use roci_api::ConversationEvent as Api;
        match event {
            Api::StateChanged { state } => Self::StateChanged { state: state.into() },
            Api::WordsHeard { text } => Self::WordsHeard { text },
            Api::Asked {
                session_id,
                question_id,
                reply_id,
                text,
            } => Self::Asked {
                session_id,
                question_id,
                reply_id,
                text,
            },
            Api::VoiceAwaited { reply_id } => Self::VoiceAwaited { reply_id },
            Api::ReplyHeard { reply_id, text } => Self::ReplyHeard { reply_id, text },
            Api::ApprovalNeeded { request } => Self::ApprovalNeeded {
                request: request.into(),
            },
            Api::ApprovalWithdrawn { call_id } => Self::ApprovalWithdrawn { call_id },
            Api::ReplyEnded { reply_id } => Self::ReplyEnded { reply_id },
            Api::VoiceChanged => Self::VoiceChanged,
            Api::Ended { error } => Self::Ended {
                error: error.map(Into::into),
            },
        }
    }
}

/// How far playback has come: into which clip, and where in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct Playhead {
    pub clip: u64,
    pub at_ms: u64,
}

impl From<Playhead> for duplex::Playhead {
    fn from(playhead: Playhead) -> Self {
        Self {
            clip: playhead.clip,
            at_ms: playhead.at_ms,
        }
    }
}
