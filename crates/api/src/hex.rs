//! Settings › Integrations › Hex: the meeting importer. The Hex switch starts or stops the finished-meeting watcher;
//! each finished meeting is imported and summarized; a catch-up imports what the app doesn't have yet (when the switch
//! goes on, when the app comes forward at most once a minute, and on Sync now), one run at a time.

use std::sync::Weak;

use parking_lot::Mutex;
use tokio::sync::broadcast::error::RecvError;

use roci_core::events::Event;
use roci_core::integrations::hex::import::{import_hex_meeting, is_importable, keep_hex_notes, make_hex_meeting_id};
use roci_core::integrations::hex::{self, HexWatchState};
use roci_core::models::registry::read_setting_values;
use roci_core::now_ms;
use roci_core::settings::SettingKey;
use roci_core::settings::integrations::{IntegrationKind, is_integration_on};

use crate::events::ApiEvent;
use crate::notices::make_hex_imported_notice;
use crate::{ApiError, ApiResult, Backend, Inner};

/// How often the app coming forward catches up, at most.
const FOCUS_SYNC_INTERVAL_MS: i64 = 60_000;

/// The Hex row's state: the watcher, and the last catch-up.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HexSyncState {
    /// None until the watcher reports (the switch is off, or it is starting).
    pub watch: Option<HexWatchState>,
    pub syncing: bool,
    pub last_synced_at: Option<i64>,
    /// Meetings the last catch-up couldn't import; the next one tries them again.
    pub failed: u32,
    /// Why the last catch-up didn't run (Hex not installed, its CLI failed).
    pub error: Option<String>,
}

/// What one catch-up did.
#[derive(Default)]
struct CatchUp {
    imported: u32,
    to_summarize: Vec<String>,
    failed: u32,
}

/// A running catch-up: dropping it marks the run over and tells the row.
struct SyncClaim<'a>(&'a Backend);

impl Drop for SyncClaim<'_> {
    fn drop(&mut self) {
        self.0.inner.hex_sync.state.lock().syncing = false;
        self.0.announce_sync();
    }
}

/// The importer's state, held by the backend.
#[derive(Debug, Default)]
pub(crate) struct HexSync {
    state: Mutex<HexSyncState>,
}

impl Backend {
    /// The Hex row's state.
    pub fn get_hex_sync(&self) -> HexSyncState {
        self.inner.hex_sync.state.lock().clone()
    }

    /// Sync now: imports every finished Hex meeting the app doesn't have yet; one run at a time (a second call while
    /// one runs returns at once). Returns the state after.
    pub async fn sync_hex(&self) -> ApiResult<HexSyncState> {
        if !self.claim_sync() {
            return Ok(self.get_hex_sync());
        }
        // Releases the run however it ends (an error, a panic, the caller dropping it).
        let _claim = SyncClaim(self);
        let result = self.catch_up().await;
        let mut state = self.inner.hex_sync.state.lock();
        match result {
            Ok(catch_up) => {
                state.last_synced_at = Some(now_ms());
                state.failed = catch_up.failed;
                state.error = None;
                drop(state);
                self.post_imported(catch_up.imported);
                self.summarize_in_turn(catch_up.to_summarize);
            }
            Err(error) => {
                state.error = Some(error.message);
                drop(state);
            }
        }
        Ok(self.get_hex_sync())
    }

    /// The app came forward: catches up when the Hex switch is on and the last catch-up is over a minute old.
    pub async fn note_app_active(&self) -> ApiResult<()> {
        let due = self
            .get_hex_sync()
            .last_synced_at
            .is_none_or(|last| now_ms() - last > FOCUS_SYNC_INTERVAL_MS);
        if due && self.is_hex_on().await? {
            self.sync_hex().await?;
        }
        Ok(())
    }

    /// Marks a catch-up as running; false when one already is.
    fn claim_sync(&self) -> bool {
        let mut state = self.inner.hex_sync.state.lock();
        if state.syncing {
            return false;
        }
        state.syncing = true;
        drop(state);
        self.announce_sync();
        true
    }

    /// Every finished Hex meeting the app doesn't have: imported with its transcript, given Hex's notes or left for
    /// the pipeline. One that fails is counted and the rest still import.
    async fn catch_up(&self) -> ApiResult<CatchUp> {
        let finished: Vec<_> = hex::list_hex_meetings()
            .await?
            .into_iter()
            .filter(is_importable)
            .collect();
        let kept = self
            .list_existing_meetings(finished.iter().map(|m| make_hex_meeting_id(&m.id).0).collect())
            .await?;
        let mut result = CatchUp::default();
        for meeting in finished {
            let id = make_hex_meeting_id(&meeting.id).0;
            if kept.contains(&id) {
                continue;
            }
            match self.import_one(&meeting.id).await {
                Ok(Some(kept_notes)) => {
                    result.imported += 1;
                    if !kept_notes {
                        result.to_summarize.push(id);
                    }
                }
                Ok(None) => {}
                Err(error) => {
                    tracing::warn!("Hex meeting {} not imported: {}", meeting.id, error.message);
                    result.failed += 1;
                }
            }
        }
        Ok(result)
    }

    /// Imports one Hex meeting and keeps its notes: Some(whether the notes became its summary) when it was new.
    async fn import_one(&self, hex_id: &str) -> ApiResult<Option<bool>> {
        let detail = hex::get_hex_meeting(hex_id).await?;
        if !import_hex_meeting(self.store(), &detail).await? {
            return Ok(None);
        }
        let kept = keep_hex_notes(self.store(), &detail).await.unwrap_or_else(|error| {
            tracing::warn!("Hex notes not kept for {hex_id}; the meeting is summarized instead: {error}");
            false
        });
        Ok(Some(kept))
    }

    /// A meeting Hex just finished: imported and summarized.
    async fn import_finished(&self, hex_id: &str) -> ApiResult<()> {
        let id = make_hex_meeting_id(hex_id).0;
        if !self.list_existing_meetings(vec![id.clone()]).await?.is_empty() {
            return Ok(());
        }
        let detail = hex::get_hex_meeting(hex_id).await?;
        if import_hex_meeting(self.store(), &detail).await? {
            self.post_imported(1);
            self.summarize_in_turn(vec![id]);
        }
        Ok(())
    }

    /// Runs each meeting's pipeline as the import queue gives it a turn.
    fn summarize_in_turn(&self, ids: Vec<String>) {
        for id in ids {
            let backend = self.clone();
            tokio::spawn(async move {
                let _turn = backend.inner.imports.acquire_slot().await;
                if let Err(error) = backend.run_meeting(id).await {
                    tracing::warn!("an imported Hex meeting's pipeline failed: {}", error.message);
                }
            });
        }
    }

    fn post_imported(&self, count: u32) {
        if count > 0 {
            self.inner
                .notifications
                .post_notice(&make_hex_imported_notice(count, &self.inner.app_name));
        }
    }

    fn announce_sync(&self) {
        self.inner.own_events.send_event(ApiEvent::HexSyncChanged);
    }

    async fn is_hex_on(&self) -> ApiResult<bool> {
        let settings = self.store().run_blocking(|conn| read_setting_values(conn)).await?;
        Ok(is_integration_on(&settings, IntegrationKind::Hex))
    }

    /// The switch, applied: the watcher runs while it is on, and turning it on catches up.
    async fn apply_hex_switch(&self) -> ApiResult<()> {
        let on = self.is_hex_on().await?;
        self.inner
            .hex_watch
            .set_hex_watch(on, self.inner.hex_data_dir.clone(), self.inner.events.clone())?;
        if on {
            self.sync_hex().await?;
        } else {
            self.inner.hex_sync.state.lock().watch = None;
            self.announce_sync();
        }
        Ok(())
    }
}

/// Follows the Hex switch, the watcher and finished meetings for the backend's life.
pub(crate) fn follow_hex(backend: &Backend) {
    let mut events = backend.store().events().subscribe_events();
    let weak: Weak<Inner> = std::sync::Arc::downgrade(&backend.inner);
    tokio::spawn(async move {
        if let Some(backend) = Backend::upgrade(&weak) {
            report(backend.apply_hex_switch().await);
        }
        loop {
            let event = match events.recv().await {
                Ok(event) => event,
                Err(RecvError::Lagged(_)) => Event::SettingChanged {
                    key: SettingKey::HexIntegration,
                },
                Err(RecvError::Closed) => return,
            };
            let Some(backend) = Backend::upgrade(&weak) else {
                return;
            };
            match event {
                Event::SettingChanged {
                    key: SettingKey::HexIntegration,
                } => report(backend.apply_hex_switch().await),
                Event::HexWatchChanged { state } => {
                    backend.inner.hex_sync.state.lock().watch = Some(state);
                    backend.announce_sync();
                }
                Event::HexMeetingFinished { hex_meeting_id } => {
                    report(backend.import_finished(&hex_meeting_id).await);
                }
                _ => {}
            }
        }
    });
}

fn report(result: ApiResult<()>) {
    if let Err(ApiError { message, .. }) = result {
        tracing::warn!("Hex: {message}");
    }
}
