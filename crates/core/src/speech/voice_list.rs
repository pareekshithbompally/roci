//! The voices of an engine: this Mac's, Roci's own list, or the company's, kept on disk and asked for again once old.

use std::collections::HashMap;
use std::sync::Arc;

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};

use super::voices::CloudVoice;
use crate::fetched::{FETCH_TIMEOUT, FetchedFile};
use crate::{Error, Paths, Result};

/// Where companies' lists are kept, under the app's own folder: they can always be fetched again.
const CACHE_FOLDER: &str = "cache";

/// A voice an engine can speak in: `id` is passed back to speak with it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct VoiceOption {
    pub id: String,
    pub name: String,
    /// A quality note (Premium, Enhanced) where the system reports one.
    pub detail: Option<String>,
    /// The languages it is made for (`en-US`, `hi`); empty when its list doesn't say.
    pub languages: Vec<String>,
    pub origin: VoiceOrigin,
}

/// How a voice came to be listed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VoiceOrigin {
    #[default]
    Listed,
    /// The user made it at the company.
    Own,
    /// The user typed its id: it isn't in Roci's list.
    Typed,
}

/// Who says which voices there are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceSource {
    /// This Mac: all there are.
    Device,
    /// Roci's own list, as the company has none to ask for: another id may work too.
    BuiltIn,
    /// The company, asked at `fetched_at`; None: not yet, so only its default is known.
    Company { fetched_at: Option<i64> },
}

/// The voices an engine speaks in, its default first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceList {
    pub voices: Vec<VoiceOption>,
    pub source: VoiceSource,
    /// The voice spoken in when none is chosen, listed or not.
    pub default: Option<String>,
    /// The chosen voice, when it is no longer offered: it is kept until the user picks another. No name: not known.
    pub gone: Option<VoiceOption>,
    /// Voices once offered, for the name of one that is gone.
    pub(super) dropped: Vec<VoiceOption>,
}

impl VoiceList {
    /// `voices` as they are all known, the first the default.
    pub(super) fn new(voices: Vec<VoiceOption>, source: VoiceSource) -> Self {
        Self {
            default: voices.first().map(|voice| voice.id.clone()),
            voices,
            source,
            gone: None,
            dropped: Vec::new(),
        }
    }

    /// Accounts for the `chosen` voice (None: the default) when it isn't listed: the user typed it, or it is gone.
    pub fn mark_chosen(&mut self, chosen: Option<&str>) {
        let Some(chosen) = chosen.or(self.default.as_deref()) else {
            return;
        };
        if self.voices.iter().any(|voice| voice.id == chosen) {
            return;
        }
        match self.source {
            VoiceSource::BuiltIn => self.voices.push(VoiceOption {
                id: chosen.into(),
                name: chosen.into(),
                origin: VoiceOrigin::Typed,
                ..VoiceOption::default()
            }),
            VoiceSource::Device | VoiceSource::Company { fetched_at: Some(_) } => {
                let known = self.dropped.iter().find(|voice| voice.id == chosen).cloned();
                self.gone = Some(known.unwrap_or_else(|| VoiceOption {
                    id: chosen.into(),
                    ..VoiceOption::default()
                }));
            }
            VoiceSource::Company { fetched_at: None } => {}
        }
    }
}

/// The companies' lists as last fetched.
#[derive(Default)]
pub(super) struct KeptVoices {
    /// One fetch at a time for each company; a second caller finds the first one's list.
    fetching: Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>,
}

/// A company's list as last fetched.
pub(super) struct KeptList {
    pub(super) fetched_at: i64,
    pub(super) offered: OfferedVoices,
    is_old: bool,
}

/// The voices a company lists, and those it listed before.
#[derive(Default, Serialize, Deserialize)]
pub(super) struct OfferedVoices {
    pub(super) voices: Vec<VoiceOption>,
    pub(super) dropped: Vec<VoiceOption>,
}

impl OfferedVoices {
    /// What is offered once the company lists `voices`.
    fn replace(self, voices: Vec<VoiceOption>) -> Self {
        let is_dropped = |old: &VoiceOption| !voices.iter().any(|voice| voice.id == old.id);
        let dropped = self.voices.into_iter().chain(self.dropped).filter(is_dropped).collect();
        Self { voices, dropped }
    }
}

fn make_file(paths: &Paths, provider: &str) -> FetchedFile {
    FetchedFile::new(
        paths
            .app_data
            .join(CACHE_FOLDER)
            .join(format!("voices-{provider}.json")),
    )
}

impl KeptVoices {
    /// `provider`'s voices as last fetched; None: never, or unreadable.
    pub(super) async fn read(&self, paths: &Paths, provider: &str) -> Option<KeptList> {
        let kept = make_file(paths, provider).read().await?;
        let is_old = kept.is_old();
        let offered = serde_json::from_value(kept.data)
            .inspect_err(|error| tracing::warn!("{provider}'s kept voices unreadable: {error}"))
            .ok()?;
        Some(KeptList {
            fetched_at: kept.at,
            offered,
            is_old,
        })
    }

    /// `provider`'s turn, held while its list is fetched or changed.
    async fn take_turn(&self, provider: &str) -> tokio::sync::OwnedMutexGuard<()> {
        let turn = Arc::clone(self.fetching.lock().entry(provider.to_owned()).or_default());
        turn.lock_owned().await
    }

    /// Makes `provider`'s kept list old, so the next refresh asks for it.
    pub(super) async fn mark_stale(&self, paths: &Paths, provider: &str) -> Result<()> {
        let _turn = self.take_turn(provider).await;
        make_file(paths, provider).mark_stale().await
    }

    /// Asks `provider` for its voices when the kept list is old. A failed or empty answer leaves that list and its date.
    pub(super) async fn refresh(&self, paths: &Paths, cloud: &dyn CloudVoice, provider: &str) -> Result<()> {
        let _turn = self.take_turn(provider).await;
        let kept = self.read(paths, provider).await;
        if kept.as_ref().is_some_and(|kept| !kept.is_old) {
            return Ok(());
        }
        let voices = tokio::time::timeout(FETCH_TIMEOUT, cloud.fetch_voices(provider))
            .await
            .map_err(|_| Error::Network(format!("{provider} didn't list its voices in time")))??;
        if voices.is_empty() {
            return Err(Error::Unavailable(format!("{provider} listed no voices")));
        }
        let offered = kept.map(|kept| kept.offered).unwrap_or_default().replace(voices);
        make_file(paths, provider).write(&serde_json::to_value(offered)?).await
    }
}
