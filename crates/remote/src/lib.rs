//! A paired device's side of the backend, for the phone apps: the calls the computer answers, over `link`, and its own dictating.

mod apple_model;
mod calls;
mod computer_speech;
mod conversation;
mod delivery;
mod error;
mod files;
mod pairing;
mod remote;
mod saved;
mod speech;
mod streams;

pub use conversation::{RemoteConversation, RemoteConversationStart};
pub use pairing::{Invite, make_device_key, pair_device, read_invite};
pub use remote::{Remote, RemoteConfig, RemoteState, RemoteStateStream};
pub use speech::{
    DeviceEventStream, DeviceLanguage, DeviceLevelsStream, DeviceSpeech, DeviceSpeechConfig, DeviceSpeechModel,
    MicMinutes, MicSessionState, MicSessionStream, SpeechModelState, WaitingDictation,
};
pub use streams::{RemoteChatStream, RemoteEventStream};

uniffi::setup_scaffolding!("remote");
