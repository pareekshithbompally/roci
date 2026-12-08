//! What a reply waits on besides its words: a local model loading, and a provider that isn't on this device. The load
//! is followed and reported; silence from a provider ends the reply after `SILENCE_LIMIT`, so no reply spins forever.
//! A model on this device isn't held to the limit: a long prompt read or a wait for the GPU is work, not silence.

use std::time::Duration;

use roci_ai::agent::AgentEvent;
use roci_ai::providers::llama_server::{ModelLoadFollower, follow_model_load};
use roci_ai::providers::{LoadStage, ModelLoad, OnDeviceRuntime, Runtimes};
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

impl LoadWatch {
    /// The load `model_id` goes through on `runtimes`: only a model on this device loads before it answers.
    pub(crate) fn of(runtimes: &Runtimes, model_id: &str) -> Self {
        match &runtimes.on_device {
            Some(OnDeviceRuntime::Server { base_url }) => LoadWatch::Server {
                base_url: base_url.clone(),
                model: model_id.to_owned(),
            },
            Some(OnDeviceRuntime::InProcess { .. }) => LoadWatch::InProcess {
                model_id: model_id.to_owned(),
            },
            None => LoadWatch::None,
        }
    }

    /// Starts following the load, sending what it hears to `loads`.
    fn follow(&self, events: &Events, loads: mpsc::UnboundedSender<ModelLoad>) -> Following {
        match self {
            LoadWatch::None => Following::Nothing,
            LoadWatch::Server { base_url, model } => {
                Following::Server(follow_model_load(base_url, model, move |load| {
                    let _ = loads.send(load);
                }))
            }
            LoadWatch::InProcess { model_id } => {
                let mut heard = events.subscribe_events();
                let model_id = model_id.clone();
                Following::Engine(tokio::spawn(async move {
                    loop {
                        let stage = match heard.recv().await {
                            Ok(Event::ModelLoadStarted { model_id: id }) if id == model_id => LoadStage::Weights,
                            Ok(Event::ModelLoadChanged { model_id: id, .. }) if id == model_id => LoadStage::Loaded,
                            // A missed event only leaves the status a step behind: the first word clears it.
                            Ok(_) | Err(broadcast::error::RecvError::Lagged(_)) => continue,
                            Err(broadcast::error::RecvError::Closed) => return,
                        };
                        if loads.send(ModelLoad { stage, percent: None }).is_err() {
                            return;
                        }
                    }
                }))
            }
        }
    }
}

/// A load being followed; dropping it stops the follow (llama-server's follower stops itself when dropped).
enum Following {
    Nothing,
    Server(#[allow(dead_code, reason = "held for its Drop, which stops the follow")] ModelLoadFollower),
    Engine(tokio::task::JoinHandle<()>),
}

impl Drop for Following {
    fn drop(&mut self) {
        if let Following::Engine(task) = self {
            task.abort();
        }
    }
}

/// What a reply heard while it waited.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Waited {
    Load(ModelLoad),
    /// The provider was silent past the limit.
    Silent {
        seconds: u64,
    },
}

/// One reply's waits: the load it follows and the silence it allows its provider. Drop it once the model is done.
pub(crate) struct ReplyWait {
    loads: mpsc::UnboundedReceiver<ModelLoad>,
    _following: Following,
    /// None for a model on this device.
    silence: Option<SilenceLimit>,
}

impl ReplyWait {
    pub(crate) fn start(watch: &LoadWatch, events: &Events) -> Self {
        let (sender, loads) = mpsc::unbounded_channel();
        Self {
            loads,
            _following: watch.follow(events, sender),
            silence: (*watch == LoadWatch::None).then(|| SilenceLimit::new(SILENCE_LIMIT)),
        }
    }

    /// The model sent something.
    pub(crate) fn hear(&mut self, event: &AgentEvent) {
        if let Some(silence) = &mut self.silence {
            silence.hear(event);
        }
    }

    /// The next thing heard: a step of the load, or the provider's silence running out. Pending while neither comes.
    pub(crate) async fn next(&mut self) -> Waited {
        let silence = &self.silence;
        tokio::select! {
            Some(load) = self.loads.recv() => Waited::Load(load),
            seconds = expired(silence) => Waited::Silent { seconds },
        }
    }
}

/// Resolves once `silence` has run out, with its limit in seconds; never without one.
async fn expired(silence: &Option<SilenceLimit>) -> u64 {
    match silence {
        Some(silence) => {
            silence.expired().await;
            silence.limit.as_secs()
        }
        None => std::future::pending().await,
    }
}

/// The silence a reply allows its provider: anything it sends restarts it, and it is paused while a tool runs (a tool
/// has its own limits: an MCP call's timeout, its approval's).
#[derive(Debug)]
struct SilenceLimit {
    limit: Duration,
    deadline: Instant,
    tools_running: usize,
}

impl SilenceLimit {
    fn new(limit: Duration) -> Self {
        Self {
            limit,
            deadline: Instant::now() + limit,
            tools_running: 0,
        }
    }

    fn hear(&mut self, event: &AgentEvent) {
        match event {
            AgentEvent::ToolCallStarted { .. } => self.tools_running += 1,
            AgentEvent::ToolCallFinished { .. } => self.tools_running = self.tools_running.saturating_sub(1),
            _ => {}
        }
        self.deadline = Instant::now() + self.limit;
    }

    async fn expired(&self) {
        if self.tools_running > 0 {
            return std::future::pending().await;
        }
        sleep_until(self.deadline).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use roci_ai::tools::ToolResult;

    async fn waits_past(wait: &mut ReplyWait, limit: Duration) -> Option<Waited> {
        tokio::time::timeout(limit, wait.next()).await.ok()
    }

    #[tokio::test(start_paused = true)]
    async fn a_silent_provider_runs_out_but_a_running_tool_or_a_working_model_does_not() {
        let events = Events::new();
        let mut wait = ReplyWait::start(&LoadWatch::None, &events);
        let past = SILENCE_LIMIT + Duration::from_secs(1);
        assert_eq!(waits_past(&mut wait, past).await, Some(Waited::Silent { seconds: 60 }));

        wait.hear(&AgentEvent::ToolCallStarted {
            call_id: "c1".into(),
            tool_name: "web_search".into(),
            input: serde_json::Value::Null,
        });
        assert_eq!(waits_past(&mut wait, SILENCE_LIMIT * 3).await, None);
        wait.hear(&AgentEvent::ToolCallFinished {
            call_id: "c1".into(),
            result: Box::new(ToolResult::default()),
        });
        // A model writing a long tool call shows nothing, yet keeps the limit from running out.
        tokio::time::advance(SILENCE_LIMIT - Duration::from_secs(1)).await;
        wait.hear(&AgentEvent::Working);
        assert_eq!(
            waits_past(&mut wait, SILENCE_LIMIT - Duration::from_secs(1)).await,
            None
        );
        assert!(waits_past(&mut wait, Duration::from_secs(2)).await.is_some());
    }

    #[tokio::test(start_paused = true)]
    async fn a_model_on_this_device_reports_its_load_and_is_never_held_to_the_limit() {
        let events = Events::new();
        let mut wait = ReplyWait::start(
            &LoadWatch::InProcess {
                model_id: "qwen".into(),
            },
            &events,
        );
        tokio::task::yield_now().await;
        events.send_event(Event::ModelLoadStarted {
            model_id: "qwen".into(),
        });
        assert_eq!(
            waits_past(&mut wait, Duration::from_secs(1)).await,
            Some(Waited::Load(ModelLoad {
                stage: LoadStage::Weights,
                percent: None
            }))
        );
        assert_eq!(waits_past(&mut wait, SILENCE_LIMIT * 3).await, None);
    }
}
