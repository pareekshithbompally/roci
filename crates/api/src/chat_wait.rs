//! What a reply waits on before and between its words: a local model loading, and the provider itself. A load is watched
//! and reported as `Progress`; silence from the provider ends the reply after `SILENCE_LIMIT`, so no reply spins forever.

use std::time::Duration;

use roci_ai::agent::AgentEvent;
use roci_ai::providers::llama_server::{ModelLoadFollower, follow_model_load};
use roci_ai::providers::{ProgressStage, StreamProgress};
use roci_core::events::{Event, Events};
use tokio::sync::{broadcast, mpsc};
use tokio::time::{Instant, sleep_until};

/// How long a reply waits on a silent provider before it fails (`roci_ai::Error::Silent`).
pub(crate) const SILENCE_LIMIT: Duration = Duration::from_secs(60);

/// Which local load a reply can follow: llama-server's own load feed, the in-process engine's events, or none (a cloud
/// or remote model has no load to show).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum LoadWatch {
    None,
    Server { base_url: String, model: String },
    InProcess { model_id: String },
}

/// One thing heard about the load.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum LoadSignal {
    Progress(StreamProgress),
    /// The in-process engine finished loading (or failed to): the wait on the provider resumes.
    Settled,
}

/// A load being followed; dropping it stops the follow.
pub(crate) enum Following {
    Nothing,
    Server(ModelLoadFollower),
    Engine(tokio::task::JoinHandle<()>),
}

impl Drop for Following {
    fn drop(&mut self) {
        match self {
            Following::Nothing => {}
            Following::Server(follower) => follower.stop(),
            Following::Engine(task) => task.abort(),
        }
    }
}

impl LoadWatch {
    /// Starts following the load, sending what it hears to `signals`.
    pub(crate) fn follow(&self, events: &Events, signals: mpsc::UnboundedSender<LoadSignal>) -> Following {
        match self {
            LoadWatch::None => Following::Nothing,
            LoadWatch::Server { base_url, model } => Following::Server(follow_model_load(base_url, model, move |p| {
                let _ = signals.send(LoadSignal::Progress(p));
            })),
            LoadWatch::InProcess { model_id } => {
                let mut heard = events.subscribe_events();
                let model_id = model_id.clone();
                Following::Engine(tokio::spawn(async move {
                    loop {
                        let signal = match heard.recv().await {
                            Ok(Event::ModelLoadStarted { model_id: id }) if id == model_id => {
                                LoadSignal::Progress(StreamProgress {
                                    stage: ProgressStage::LoadingWeights,
                                    percent: None,
                                })
                            }
                            Ok(Event::ModelLoadChanged { model_id: id, .. }) if id == model_id => LoadSignal::Settled,
                            Ok(_) | Err(broadcast::error::RecvError::Lagged(_)) => continue,
                            Err(broadcast::error::RecvError::Closed) => return,
                        };
                        if signals.send(signal).is_err() {
                            return;
                        }
                    }
                }))
            }
        }
    }
}

/// The silence a reply allows its provider: any sign of life restarts it; it is paused while a tool runs (a tool's own
/// limits apply) and while the in-process engine loads without reporting a fraction.
#[derive(Debug)]
pub(crate) struct SilenceLimit {
    limit: Duration,
    deadline: Instant,
    tools_running: usize,
    loading: bool,
}

impl SilenceLimit {
    pub(crate) fn new(limit: Duration) -> Self {
        Self {
            limit,
            deadline: Instant::now() + limit,
            tools_running: 0,
            loading: false,
        }
    }

    pub(crate) fn seconds(&self) -> u64 {
        self.limit.as_secs()
    }

    /// The provider sent something.
    pub(crate) fn hear(&mut self, event: &AgentEvent) {
        match event {
            AgentEvent::ToolCallStarted { .. } => self.tools_running += 1,
            AgentEvent::ToolCallFinished { .. } => self.tools_running = self.tools_running.saturating_sub(1),
            _ => {}
        }
        self.restart();
    }

    /// The load reported something.
    pub(crate) fn hear_load(&mut self, signal: LoadSignal) {
        self.loading = matches!(signal, LoadSignal::Progress(StreamProgress { percent: None, .. }));
        self.restart();
    }

    fn restart(&mut self) {
        self.deadline = Instant::now() + self.limit;
    }

    /// Resolves once the provider has been silent past the limit; never while the limit is paused.
    pub(crate) async fn expired(&self) {
        if self.tools_running > 0 || self.loading {
            return std::future::pending().await;
        }
        sleep_until(self.deadline).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use roci_ai::tools::ToolResult;

    fn tool_started() -> AgentEvent {
        AgentEvent::ToolCallStarted {
            call_id: "c1".into(),
            tool_name: "web_search".into(),
            input: serde_json::Value::Null,
        }
    }

    async fn expires_within(limit: &SilenceLimit, wait: Duration) -> bool {
        tokio::time::timeout(wait, limit.expired()).await.is_ok()
    }

    #[tokio::test(start_paused = true)]
    async fn a_silent_provider_runs_out_but_a_running_tool_does_not() {
        let mut limit = SilenceLimit::new(SILENCE_LIMIT);
        assert!(expires_within(&limit, SILENCE_LIMIT + Duration::from_secs(1)).await);

        limit.hear(&tool_started());
        assert!(!expires_within(&limit, SILENCE_LIMIT * 3).await);

        limit.hear(&AgentEvent::ToolCallFinished {
            call_id: "c1".into(),
            result: Box::new(ToolResult::default()),
        });
        assert!(!expires_within(&limit, SILENCE_LIMIT - Duration::from_secs(1)).await);
        assert!(expires_within(&limit, Duration::from_secs(2)).await);
    }

    #[tokio::test(start_paused = true)]
    async fn an_engine_load_without_a_fraction_pauses_it_until_it_settles() {
        let mut limit = SilenceLimit::new(SILENCE_LIMIT);
        limit.hear_load(LoadSignal::Progress(StreamProgress {
            stage: ProgressStage::LoadingWeights,
            percent: None,
        }));
        assert!(!expires_within(&limit, SILENCE_LIMIT * 3).await);
        limit.hear_load(LoadSignal::Settled);
        assert!(expires_within(&limit, SILENCE_LIMIT + Duration::from_secs(1)).await);
    }
}
