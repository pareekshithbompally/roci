//! Live dictation: one stream on its own thread, returning committed and tentative text as audio arrives.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use serde::{Deserialize, Serialize};
use transcribe_cpp::{Stream, StreamOptions};

use super::engine::{Engine, Loaded, to_engine_error};
use super::send_live_text;
use super::vocabulary::respell_text;
use crate::events::Events;
use crate::models::gpu::{self, Priority};
use crate::{Error, Result};

/// The text so far: what's settled, then what's still being revised (Apple speech's live text too).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct LiveText {
    pub committed: String,
    pub tentative: String,
}

impl LiveText {
    fn of_stream(stream: &Stream<'_>) -> Self {
        let text = stream.text();
        LiveText {
            committed: respell_text(text.committed),
            tentative: respell_text(text.tentative),
        }
    }
}

enum Request {
    Feed(Vec<f32>),
    /// End of audio: the final text is the answer.
    Finish,
}

type Reply = Result<LiveText>;

/// A running dictation's handle; dropping every copy abandons the stream.
#[derive(Clone)]
pub(super) struct LiveSession {
    requests: Sender<(Request, Sender<Reply>)>,
    events: Events,
}

impl LiveSession {
    /// Loads the model if needed and begins a stream; fails when the model can't stream.
    pub(super) fn start(
        engine: Arc<Engine>,
        events: Events,
        id: &'static str,
        path: PathBuf,
        language: String,
    ) -> Result<Self> {
        let (requests, inbox) = mpsc::channel();
        let (ready, started) = mpsc::channel();
        thread::spawn(move || {
            engine.touch();
            let outcome = engine.with_loaded(id, &path, |loaded| serve_stream(loaded, &language, &ready, &inbox));
            if let Err(error) = outcome {
                // Before the stream began, the starter is still waiting for this.
                let _ = ready.send(Err(error));
            }
        });
        started
            .recv()
            .map_err(|_| Error::Internal("live transcription stopped".into()))??;
        Ok(LiveSession { requests, events })
    }

    fn ask(&self, request: Request) -> Reply {
        let (reply, answer) = mpsc::channel();
        self.requests.send((request, reply)).map_err(|_| ended())?;
        let text = answer.recv().map_err(|_| ended())??;
        send_live_text(&self.events, &text);
        Ok(text)
    }

    pub(super) fn feed(&self, pcm: Vec<f32>) -> Reply {
        self.ask(Request::Feed(pcm))
    }

    pub(super) fn finish(self) -> Reply {
        self.ask(Request::Finish)
    }
}

fn ended() -> Error {
    Error::Internal("live transcription ended".into())
}

/// The stream's thread: begin, report ready, answer requests until Finish or the handle drops (cancel).
fn serve_stream(
    loaded: &mut Loaded,
    language: &str,
    ready: &Sender<Result<()>>,
    inbox: &Receiver<(Request, Sender<Reply>)>,
) -> Result<()> {
    if !loaded.streams {
        return Err(Error::InvalidInput("this model can't transcribe live".into()));
    }
    let options = loaded.build_run_options(language, true)?;
    let mut stream = loaded
        .session
        .stream(&options, &StreamOptions::default())
        .map_err(to_engine_error)?;
    let _ = ready.send(Ok(()));
    for (request, reply) in inbox {
        let finishing = matches!(request, Request::Finish);
        let update = gpu::run_in_turn(Priority::Realtime, || match request {
            Request::Feed(pcm) => stream.feed(&pcm),
            Request::Finish => stream.finalize(),
        });
        let _ = reply.send(update.map(|_| LiveText::of_stream(&stream)).map_err(to_engine_error));
        if finishing {
            return Ok(());
        }
    }
    stream.reset();
    Ok(())
}
