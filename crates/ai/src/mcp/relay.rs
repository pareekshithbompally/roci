//! The stdio relay coding agents launch (`<app binary> mcp`): pipes stdio to the app's socket, launching the app first
//! when the socket is down; never prints to stdout. Opening the app is the caller's (the Mac app knows its bundle).

use std::io::{self, Read, Write};
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use crate::{Error, Result};

/// A cold launch loads the app and its tools; give it time.
const LAUNCH_TIMEOUT: Duration = Duration::from_secs(30);
const CONNECT_POLL: Duration = Duration::from_millis(250);

/// Run the relay until either side closes. `launch_app` opens the app (hidden) when nothing listens on `socket_path`.
/// The caller prints an error to stderr and exits non-zero.
pub fn run_mcp_relay(socket_path: &Path, launch_app: impl Fn() -> Result<()>) -> Result<()> {
    let stream = connect_or_launch(socket_path, launch_app, LAUNCH_TIMEOUT)?;
    relay_streams(stream, io::stdin(), io::stdout().lock())
}

fn connect_or_launch(path: &Path, launch_app: impl Fn() -> Result<()>, limit: Duration) -> Result<UnixStream> {
    if let Ok(stream) = UnixStream::connect(path) {
        return Ok(stream);
    }
    launch_app()?;
    let deadline = Instant::now() + limit;
    loop {
        thread::sleep(CONNECT_POLL);
        match UnixStream::connect(path) {
            Ok(stream) => return Ok(stream),
            Err(e) if Instant::now() >= deadline => {
                return Err(Error::Mcp(format!("the app did not start serving in time ({e})")));
            }
            Err(_) => {}
        }
    }
}

/// Pipe `input` → socket and socket → `output`; either side closing ends the session.
fn relay_streams(stream: UnixStream, mut input: impl Read + Send + 'static, mut output: impl Write) -> Result<()> {
    let mut upstream = stream.try_clone().map_err(|e| Error::Mcp(format!("socket: {e}")))?;
    thread::spawn(move || {
        let _ = io::copy(&mut input, &mut upstream);
        let _ = upstream.shutdown(Shutdown::Write);
    });
    let mut downstream = stream;
    io::copy(&mut downstream, &mut output).map_err(|e| Error::Mcp(format!("relay: {e}")))?;
    output.flush().map_err(|e| Error::Mcp(format!("relay: {e}")))
}
