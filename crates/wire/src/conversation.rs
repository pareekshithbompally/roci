//! Voice conversations: where one happens, and what the app hears of it.

use serde::{Deserialize, Serialize};

use crate::{ApiError, McpApprovalRequest};

/// Where a conversation happens.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct ConversationInput {
    /// The chat it goes on in; None starts a new one with the first question.
    pub session_id: Option<String>,
    /// A new chat's meeting.
    pub meeting_id: Option<String>,
}

/// What a conversation is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum ConversationState {
    Starting,
    Listening,
    Thinking,
    Speaking,
    /// A tool waits for an answer on screen.
    NeedsApproval,
    Ended,
}

/// What the app hears of a conversation, in order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Enum)]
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
