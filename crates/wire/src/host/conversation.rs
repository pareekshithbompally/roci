//! From the backend's conversation types to the wire's, and back.

use roci_core::conversation as core_conversation;

use crate::*;

impl From<ConversationInput> for roci_api::ConversationInput {
    fn from(input: ConversationInput) -> Self {
        Self {
            session_id: input.session_id,
            meeting_id: input.meeting_id,
        }
    }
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

/// How many samples of a clip cross at a time, so nothing else waits long behind one.
const CLIP_PIECE: usize = FILE_PIECE / size_of::<i16>();

/// What a device is told, as the messages that say it and the sound beside each.
pub fn write_told(told: roci_api::DeviceTold) -> Vec<(ConversationMessage, Vec<u8>)> {
    use roci_api::{DeviceTold, SoundOrder};
    let message = match told {
        DeviceTold::Event(event) => ConversationMessage::Event { event: event.into() },
        DeviceTold::Levels(levels) => ConversationMessage::Levels { levels: levels.into() },
        DeviceTold::Order(SoundOrder::Play { clip, samples, rate }) => return split_clip(clip, &samples, rate),
        DeviceTold::Order(SoundOrder::Pause) => ConversationMessage::Pause,
        DeviceTold::Order(SoundOrder::Resume) => ConversationMessage::Resume,
        DeviceTold::Order(SoundOrder::Clear) => ConversationMessage::Clear,
    };
    vec![(message, Vec::new())]
}

fn split_clip(clip: u64, samples: &[f32], rate: u32) -> Vec<(ConversationMessage, Vec<u8>)> {
    let mut rest = samples;
    let mut messages = Vec::new();
    // A clip of nothing still crosses: the conversation waits for its end.
    loop {
        let (piece, after) = rest.split_at(rest.len().min(CLIP_PIECE));
        let is_last = after.is_empty();
        messages.push((ConversationMessage::Play { clip, rate, is_last }, encode_pcm(piece)));
        if is_last {
            return messages;
        }
        rest = after;
    }
}

/// What a device's message and the sound beside it say of its audio; None once its user has finished.
pub fn read_piece(message: DeviceMessage, sound: &[u8]) -> Option<roci_api::DevicePiece> {
    use roci_api::DevicePiece;
    Some(match message {
        DeviceMessage::Heard { playhead } => DevicePiece::Heard {
            pcm: decode_pcm(sound),
            playhead: playhead.map(Into::into),
        },
        DeviceMessage::ClipEnded { clip } => DevicePiece::ClipEnded(clip),
        DeviceMessage::Finished => return None,
    })
}

impl From<roci_api::DeviceWords> for WritingMessage {
    fn from(words: roci_api::DeviceWords) -> Self {
        use roci_api::DeviceWords;
        match words {
            DeviceWords::Taken { model } => Self::Taken { model },
            DeviceWords::Heard(text) => Self::Heard { text: text.into() },
            DeviceWords::Written { text } => Self::Written { text },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // S2: a long clip crosses in pieces that fit a frame, and only its last says it is whole.
    #[test]
    fn a_long_clip_crosses_in_pieces() {
        let samples = vec![0.5; CLIP_PIECE * 2 + 7];
        let pieces = split_clip(3, &samples, 24_000);
        let is_last = |(message, _): &(ConversationMessage, Vec<u8>)| {
            matches!(
                message,
                ConversationMessage::Play {
                    clip: 3,
                    is_last: true,
                    ..
                }
            )
        };
        assert_eq!(pieces.iter().map(is_last).collect::<Vec<_>>(), [false, false, true]);
        let sound: usize = pieces.iter().map(|(_, sound)| decode_pcm(sound).len()).sum();
        assert_eq!(sound, samples.len());
        assert!(pieces.iter().all(|(_, sound)| sound.len() <= FILE_PIECE));
    }
}
