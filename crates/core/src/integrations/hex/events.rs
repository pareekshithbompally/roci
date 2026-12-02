//! Watches the Hex app's meeting-finished SSE stream and reports `Event::HexMeetingFinished` and
//! `Event::HexWatchChanged`. Between subscriptions it waits for Hex's folder to change (Hex writes `local-api.json` on
//! launch, removes it on quit, and saves Labs to `settings.json`; FSEvents on macOS), not a timer.

use std::path::PathBuf;

use parking_lot::Mutex;
use serde::Serialize;
use tokio::task::JoinHandle;

use crate::events::Events;
use crate::{Error, Result};

/// What the watcher is doing, for the integration row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum HexWatchState {
    /// Subscribed: new meetings arrive as they finish.
    Live,
    /// Hex runs, but Labs › "Meeting finished event" is off.
    LabsOff,
    /// Hex isn't running (or dropped the stream); waiting for it to start.
    Waiting,
}

impl HexWatchState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Live => "live",
            Self::LabsOff => "labs_off",
            Self::Waiting => "waiting",
        }
    }
}

/// The meeting-finished watcher, while the integration is on.
#[derive(Debug, Default)]
pub struct HexWatch {
    task: Mutex<Option<JoinHandle<()>>>,
}

impl HexWatch {
    /// Starts or stops the meeting-finished watcher (the integration switch); `hex_data_dir` holds Hex's `hex/` folder.
    /// Starting needs the tokio runtime.
    pub fn set_hex_watch(&self, on: bool, hex_data_dir: PathBuf, events: Events) -> Result<()> {
        let mut task = self.task.lock();
        if let Some(running) = task.take() {
            running.abort();
        }
        if on {
            let runtime = tokio::runtime::Handle::try_current()
                .map_err(|error| Error::Internal(format!("no runtime for the Hex watcher: {error}")))?;
            *task = Some(runtime.spawn(watch::watch_hex(events, hex_data_dir)?));
        }
        Ok(())
    }
}

impl Drop for HexWatch {
    fn drop(&mut self) {
        if let Some(running) = self.task.get_mut().take() {
            running.abort();
        }
    }
}

#[cfg(target_os = "macos")]
mod watch {
    use std::path::{Path, PathBuf};
    use std::time::Duration;

    use notify::{RecommendedWatcher, RecursiveMode, Watcher};
    use reqwest::StatusCode;
    use tokio::sync::mpsc;

    use super::super::client::get_client;
    use super::super::discovery;
    use super::HexWatchState;
    use crate::Result;
    use crate::events::{Event, Events};

    const PATH: &str = "/meetings/events";
    /// Hex's folder under the data dir (its discovery file and settings live there).
    const HEX_DIR: &str = "hex";
    /// After Hex's folder changes, the moment Hex takes to finish writing (and serving) before the app looks.
    const SETTLE: Duration = Duration::from_millis(500);

    #[derive(serde::Deserialize)]
    struct EventData {
        #[serde(rename = "type")]
        kind: String,
        id: String,
    }

    /// How one subscription ended.
    enum Ended {
        LabsOff,
        Dropped,
    }

    /// The watcher's future: runs until the task is aborted (integration turned off or app exit).
    pub(super) fn watch_hex(events: Events, data_dir: PathBuf) -> Result<impl Future<Output = ()> + Send + 'static> {
        Ok(async move {
            let (changed, mut changes) = mpsc::unbounded_channel();
            // Held for the task's life: dropping it stops the folder events.
            let Some(mut folder) = watch_folder(&data_dir, changed.clone()) else {
                return report_state(&events, HexWatchState::Waiting);
            };
            loop {
                // Changes before this attempt are covered by it; one during it means look again at once.
                while changes.try_recv().is_ok() {}
                let state = match subscribe_events(&events, &data_dir).await {
                    Ended::LabsOff => HexWatchState::LabsOff,
                    Ended::Dropped => HexWatchState::Waiting,
                };
                report_state(&events, state);
                if changes.recv().await.is_none() {
                    return;
                }
                // Hex's folder appeared (Hex's first launch): watch inside it from now on.
                if !folder.inside && data_dir.join(HEX_DIR).is_dir() {
                    let Some(inside) = watch_folder(&data_dir, changed.clone()) else {
                        return report_state(&events, HexWatchState::Waiting);
                    };
                    folder = inside;
                }
                tokio::time::sleep(SETTLE).await;
            }
        })
    }

    /// The folder watch; `inside`: on Hex's folder itself, rather than its parent while it doesn't exist yet.
    struct FolderWatch {
        _watcher: RecommendedWatcher,
        inside: bool,
    }

    /// Watches Hex's folder, or the data dir until it exists; any change in Hex's folder is sent on `changed`.
    fn watch_folder(data_dir: &Path, changed: mpsc::UnboundedSender<()>) -> Option<FolderWatch> {
        start_folder_watch(data_dir, changed)
            .inspect_err(|error| tracing::warn!("can't watch Hex's folder: {error}"))
            .ok()
    }

    fn start_folder_watch(data_dir: &Path, changed: mpsc::UnboundedSender<()>) -> notify::Result<FolderWatch> {
        let hex_dir = data_dir.join(HEX_DIR);
        let target = hex_dir.clone();
        let mut watcher = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
            if event.is_ok_and(|event| event.paths.iter().any(|path| path.starts_with(&target))) {
                let _ = changed.send(());
            }
        })?;
        // Recursive from the data dir would wake on every app's files; the folder itself, or its parent until it exists.
        let inside = hex_dir.is_dir();
        watcher.watch(if inside { &hex_dir } else { data_dir }, RecursiveMode::NonRecursive)?;
        Ok(FolderWatch {
            _watcher: watcher,
            inside,
        })
    }

    /// One subscription: forwards `meeting.finished` ids until the stream ends.
    async fn subscribe_events(events: &Events, data_dir: &Path) -> Ended {
        let Ok(endpoint) = discovery::read_endpoint(data_dir) else {
            return Ended::Dropped;
        };
        let response = get_client()
            .get(format!("{}{PATH}", endpoint.base_url))
            .bearer_auth(&endpoint.token)
            .send()
            .await;
        let mut response = match response {
            Ok(response) if response.status() == StatusCode::NOT_FOUND => return Ended::LabsOff,
            Ok(response) if response.status().is_success() => response,
            _ => return Ended::Dropped,
        };
        report_state(events, HexWatchState::Live);

        let mut buffer = String::new();
        while let Ok(Some(chunk)) = response.chunk().await {
            buffer.push_str(&String::from_utf8_lossy(&chunk));
            while let Some(end) = buffer.find('\n') {
                let line: String = buffer.drain(..=end).collect();
                forward_line(events, line.trim_end());
            }
        }
        Ended::Dropped
    }

    /// `data: {"type":"meeting.finished","id":"…"}` → `Event::HexMeetingFinished`. Keepalive comments are ignored.
    fn forward_line(events: &Events, line: &str) {
        let Some(json) = line.strip_prefix("data:") else {
            return;
        };
        let Ok(event) = serde_json::from_str::<EventData>(json.trim()) else {
            return;
        };
        if event.kind == "meeting.finished" {
            events.send_event(Event::HexMeetingFinished {
                hex_meeting_id: event.id,
            });
        }
    }

    fn report_state(events: &Events, state: HexWatchState) {
        events.send_event(Event::HexWatchChanged {
            state: state.as_str().to_string(),
        });
    }
}

#[cfg(not(target_os = "macos"))]
mod watch {
    use std::path::PathBuf;

    use crate::events::Events;
    use crate::{Error, Result};

    pub(super) fn watch_hex(_events: Events, _data_dir: PathBuf) -> Result<impl Future<Output = ()> + Send + 'static> {
        Err::<std::future::Ready<()>, _>(Error::Unavailable("Hex needs macOS".into()))
    }
}
