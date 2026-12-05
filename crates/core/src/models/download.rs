//! Model downloads over HTTP (docs/adr/0008). Each file grows in a partial file; a new attempt asks for the rest with
//! `Range: bytes=<len>-` and appends (a 206), or starts over when the server sends the whole file (a 200). Every finished
//! file is checked against the catalog's SHA-256 before it is moved into place; a mismatch deletes it. Progress and the
//! outcome go out as events. A download stops when the app quits and resumes on the next start.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::pin::pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use parking_lot::Mutex;
use reqwest::StatusCode;
use reqwest::header::RANGE;
use tokio::io::AsyncWriteExt;
use tokio::sync::Notify;

use super::catalog::{self, LocalModel, ModelFile};
use super::{Models, llama_server, storage};
use crate::events::{Event, Events};
use crate::{Error, Paths, Result};

/// A download's stop request: set once, seen between pieces and while waiting for the next one.
#[derive(Debug, Default)]
pub(crate) struct CancelFlag {
    set: AtomicBool,
    notify: Notify,
}

impl CancelFlag {
    pub(crate) fn cancel(&self) {
        self.set.store(true, Ordering::SeqCst);
        self.notify.notify_waiters();
    }

    pub(crate) fn is_cancelled(&self) -> bool {
        self.set.load(Ordering::SeqCst)
    }

    /// Resolves once `cancel` was called.
    async fn wait_cancelled(&self) {
        loop {
            let mut notified = pin!(self.notify.notified());
            notified.as_mut().enable();
            if self.is_cancelled() {
                return;
            }
            notified.await;
        }
    }
}

/// The models downloading now, each with its stop request.
#[derive(Debug, Default)]
pub(crate) struct Downloads {
    active: Mutex<HashMap<&'static str, Arc<CancelFlag>>>,
}

impl Downloads {
    /// Registers a download; None when that model is already downloading.
    pub(crate) fn begin_download(&self, id: &'static str) -> Option<Arc<CancelFlag>> {
        let mut active = self.active.lock();
        if active.contains_key(id) {
            return None;
        }
        let flag = Arc::new(CancelFlag::default());
        active.insert(id, Arc::clone(&flag));
        Some(flag)
    }

    pub(crate) fn end_download(&self, id: &str) {
        self.active.lock().remove(id);
    }

    pub(crate) fn is_active(&self, id: &str) -> bool {
        self.active.lock().contains_key(id)
    }

    /// Asks a running download to stop; what arrived is kept and resumed next time.
    pub(crate) fn cancel_download(&self, id: &str) {
        if let Some(flag) = self.active.lock().get(id) {
            flag.cancel();
        }
    }
}

/// Sends progress whenever the whole-percent value changes.
struct Reporter {
    events: Events,
    model: &'static LocalModel,
    last_percent: u64,
}

impl Reporter {
    fn report_progress(&mut self, received: u64) {
        let total = self.model.bytes();
        let percent = received * 100 / total.max(1);
        if percent != self.last_percent {
            self.last_percent = percent;
            self.events.send_event(Event::ModelDownloadProgressed {
                model_id: self.model.id.to_string(),
                downloaded_bytes: received,
                total_bytes: total,
            });
        }
    }
}

impl Models {
    /// Starts a download in the background; progress and the outcome arrive as `ModelDownloadProgressed` and
    /// `ModelDownloadFinished` events. Nothing happens when the model is already downloading. Needs a tokio runtime.
    pub fn start_model_download(&self, id: &super::ModelId) -> Result<()> {
        let model = catalog::find_model(id.as_str())?;
        let runtime = tokio::runtime::Handle::try_current()
            .map_err(|e| Error::Unavailable(format!("no async runtime for the download: {e}")))?;
        let Some(cancel) = self.downloads.begin_download(model.id) else {
            return Ok(()); // already downloading
        };
        let models = self.clone();
        runtime.spawn(async move {
            let outcome = download_model(&models.client, &models.paths, &models.events, model, &cancel).await;
            models.downloads.end_download(model.id);
            match outcome {
                Ok(()) => {
                    // The engine learns of it (a restart, when it serves that kind); search's model being in is the
                    // caller's to follow from the event.
                    let kind = model.kind;
                    let _ = tokio::task::spawn_blocking(move || llama_server::restart_for_model(kind)).await;
                    models.events.send_event(Event::ModelDownloadFinished {
                        model_id: model.id.to_string(),
                        error: None,
                        cancelled: false,
                    });
                }
                Err(error) => {
                    if !matches!(error, Error::Cancelled) {
                        tracing::error!("download of {} failed: {error}", model.id);
                    }
                    let cancelled = matches!(error, Error::Cancelled);
                    models.events.send_event(Event::ModelDownloadFinished {
                        model_id: model.id.to_string(),
                        error: (!cancelled).then(|| error.to_string()),
                        cancelled,
                    });
                }
            }
        });
        Ok(())
    }

    /// Stops a download; what arrived is kept and resumed next time.
    pub fn cancel_model_download(&self, id: &super::ModelId) -> Result<()> {
        let model = catalog::find_model(id.as_str())?;
        self.downloads.cancel_download(model.id);
        Ok(())
    }

    /// Whether the model is downloading now.
    pub fn is_downloading(&self, id: &str) -> bool {
        self.downloads.is_active(id)
    }
}

/// Every file not already in place, all at once; `Error::Cancelled` when stopped midway.
async fn download_model(
    client: &reqwest::Client,
    paths: &Paths,
    events: &Events,
    model: &'static LocalModel,
    cancel: &CancelFlag,
) -> Result<()> {
    let missing: Vec<&'static ModelFile> = model
        .files
        .iter()
        .filter(|f| !storage::has_file(paths, model, f))
        .collect();
    let placed = model.bytes() - missing.iter().map(|f| f.bytes).sum::<u64>();
    let reporter = Mutex::new(Reporter {
        events: events.clone(),
        model,
        last_percent: u64::MAX,
    });
    let received: Mutex<HashMap<&'static str, u64>> = Mutex::default();
    let fetches = missing.iter().map(|file| {
        let (reporter, received) = (&reporter, &received);
        let part = storage::get_part_path(paths, model, file);
        let target = storage::get_file_path(paths, model, file);
        async move {
            let mut on_bytes = |bytes: u64| {
                let mut received = received.lock();
                received.insert(file.name, bytes);
                reporter.lock().report_progress(placed + received.values().sum::<u64>());
            };
            download_file(client, &model.url(file), file, &part, &target, cancel, &mut on_bytes).await
        }
    });
    futures::future::try_join_all(fetches).await?;
    Ok(())
}

/// One file: fetched into `part` (resuming what is there), checked against its SHA-256, then moved to `target`.
pub(crate) async fn download_file(
    client: &reqwest::Client,
    url: &str,
    file: &ModelFile,
    part: &Path,
    target: &Path,
    cancel: &CancelFlag,
    on_bytes: &mut (dyn FnMut(u64) + Send),
) -> Result<()> {
    for dir in [part.parent(), target.parent()].into_iter().flatten() {
        tokio::fs::create_dir_all(dir).await?;
    }
    fetch_file(client, url, part, cancel, on_bytes).await?;
    let (name, sha256) = (file.name, file.sha256);
    let (part, target): (PathBuf, PathBuf) = (part.to_path_buf(), target.to_path_buf());
    tokio::task::spawn_blocking(move || storage::verify_and_place(name, sha256, &part, &target)).await?
}

/// Fetches `url` into `part`: the rest of it when some is there (`Range`), all of it otherwise or when the server ignores
/// the range. `on_bytes` hears how much of the file is in `part` as it grows. A stop keeps what arrived.
async fn fetch_file(
    client: &reqwest::Client,
    url: &str,
    part: &Path,
    cancel: &CancelFlag,
    on_bytes: &mut (dyn FnMut(u64) + Send),
) -> Result<()> {
    if cancel.is_cancelled() {
        return Err(Error::Cancelled);
    }
    let existing = tokio::fs::metadata(part).await.map(|m| m.len()).unwrap_or(0);
    let mut request = client.get(url);
    if existing > 0 {
        request = request.header(RANGE, format!("bytes={existing}-"));
    }
    let mut response = tokio::select! {
        response = request.send() => response?,
        () = cancel.wait_cancelled() => return Err(Error::Cancelled),
    };
    let status = response.status();
    let (mut file, mut received) = match status {
        StatusCode::PARTIAL_CONTENT if existing > 0 => {
            let file = tokio::fs::OpenOptions::new().append(true).open(part).await?;
            (file, existing)
        }
        // The partial file already holds everything there is: it is checked as it stands.
        StatusCode::RANGE_NOT_SATISFIABLE if existing > 0 => {
            on_bytes(existing);
            return Ok(());
        }
        status if status.is_success() => {
            if existing > 0 {
                tracing::info!("{url} sent the whole file instead of the rest; starting over");
            }
            (tokio::fs::File::create(part).await?, 0)
        }
        status => return Err(Error::Network(format!("{url}: HTTP {status}"))),
    };
    on_bytes(received);
    loop {
        let chunk = tokio::select! {
            chunk = response.chunk() => chunk?,
            () = cancel.wait_cancelled() => {
                file.flush().await?;
                return Err(Error::Cancelled);
            }
        };
        let Some(chunk) = chunk else { break };
        file.write_all(&chunk).await?;
        received += chunk.len() as u64;
        on_bytes(received);
    }
    file.flush().await?;
    file.sync_all().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    /// What the test server got and how it answers.
    #[derive(Default)]
    struct Served {
        /// The `Range` header of each request (None when it had none).
        ranges: Vec<Option<String>>,
    }

    /// A tiny HTTP/1.1 server on a local port that serves `body` for any path. With `honour_range`, a `Range:
    /// bytes=<n>-` request gets a 206 with the rest; otherwise every request gets the whole body with a 200.
    async fn serve(body: Vec<u8>, honour_range: bool) -> (String, Arc<Mutex<Served>>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/model.gguf", listener.local_addr().unwrap());
        let served = Arc::new(Mutex::new(Served::default()));
        let log = Arc::clone(&served);
        tokio::spawn(async move {
            loop {
                let Ok((mut socket, _)) = listener.accept().await else {
                    return;
                };
                let body = body.clone();
                let log = Arc::clone(&log);
                tokio::spawn(async move {
                    let mut request = Vec::new();
                    let mut buffer = [0u8; 1024];
                    while !request.windows(4).any(|w| w == b"\r\n\r\n") {
                        let read = socket.read(&mut buffer).await.unwrap();
                        if read == 0 {
                            return;
                        }
                        request.extend_from_slice(&buffer[..read]);
                    }
                    let text = String::from_utf8_lossy(&request).to_string();
                    let range = text.lines().find_map(|line| {
                        let (name, value) = line.split_once(':')?;
                        name.eq_ignore_ascii_case("range").then(|| value.trim().to_string())
                    });
                    log.lock().ranges.push(range.clone());
                    let start = range
                        .as_deref()
                        .and_then(|r| r.strip_prefix("bytes="))
                        .and_then(|r| r.strip_suffix('-'))
                        .and_then(|n| n.parse::<usize>().ok())
                        .filter(|_| honour_range);
                    let (status, slice) = match start {
                        Some(start) => ("206 Partial Content", &body[start..]),
                        None => ("200 OK", &body[..]),
                    };
                    let head = format!(
                        "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        slice.len()
                    );
                    socket.write_all(head.as_bytes()).await.unwrap();
                    socket.write_all(slice).await.unwrap();
                    socket.shutdown().await.unwrap();
                });
            }
        });
        (url, served)
    }

    fn model_bytes() -> Vec<u8> {
        (0..200_000u32).map(|n| (n % 251) as u8).collect()
    }

    fn sha256_of(bytes: &[u8]) -> String {
        Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
    }

    /// A catalog-style entry for the test body (leaked: `ModelFile` holds static strings).
    fn file_for(body: &[u8], sha256: Option<&str>) -> ModelFile {
        let sha256: &'static str = Box::leak(sha256.map_or_else(|| sha256_of(body), str::to_string).into_boxed_str());
        ModelFile {
            name: "model.gguf",
            bytes: body.len() as u64,
            sha256,
            source: None,
        }
    }

    #[tokio::test]
    async fn a_partial_file_resumes_with_a_range_request() {
        let body = model_bytes();
        let (url, served) = serve(body.clone(), true).await;
        let dir = tempfile::tempdir().unwrap();
        let (part, target) = (dir.path().join("model.gguf.part"), dir.path().join("model.gguf"));
        let already = 70_001;
        std::fs::write(&part, &body[..already]).unwrap();
        let mut heard = Vec::new();
        download_file(
            &reqwest::Client::new(),
            &url,
            &file_for(&body, None),
            &part,
            &target,
            &CancelFlag::default(),
            &mut |bytes| heard.push(bytes),
        )
        .await
        .unwrap();
        assert_eq!(served.lock().ranges, vec![Some(format!("bytes={already}-"))]);
        assert_eq!(std::fs::read(&target).unwrap(), body);
        assert_eq!(storage::hash_file_sha256(&target).unwrap(), sha256_of(&body));
        assert!(!part.exists());
        assert_eq!(heard.first(), Some(&(already as u64)));
        assert_eq!(heard.last(), Some(&(body.len() as u64)));
    }

    #[tokio::test]
    async fn a_200_to_a_range_request_discards_the_partial_file_and_starts_over() {
        let body = model_bytes();
        let (url, served) = serve(body.clone(), false).await;
        let dir = tempfile::tempdir().unwrap();
        let (part, target) = (dir.path().join("model.gguf.part"), dir.path().join("model.gguf"));
        // Bytes that aren't the file's start: kept, they would corrupt it.
        std::fs::write(&part, vec![0xAAu8; 5_000]).unwrap();
        download_file(
            &reqwest::Client::new(),
            &url,
            &file_for(&body, None),
            &part,
            &target,
            &CancelFlag::default(),
            &mut |_| {},
        )
        .await
        .unwrap();
        assert_eq!(served.lock().ranges, vec![Some("bytes=5000-".to_string())]);
        assert_eq!(std::fs::read(&target).unwrap(), body);
        assert!(!part.exists());
    }

    #[tokio::test]
    async fn a_file_that_fails_its_checksum_is_deleted_and_never_placed() {
        let body = model_bytes();
        let (url, _) = serve(body.clone(), true).await;
        let dir = tempfile::tempdir().unwrap();
        let (part, target) = (dir.path().join("model.gguf.part"), dir.path().join("model.gguf"));
        let wrong = sha256_of(b"something else");
        let error = download_file(
            &reqwest::Client::new(),
            &url,
            &file_for(&body, Some(&wrong)),
            &part,
            &target,
            &CancelFlag::default(),
            &mut |_| {},
        )
        .await
        .unwrap_err();
        assert_eq!(error.code(), "checksum_mismatch");
        assert!(!target.exists());
        assert!(!part.exists());
    }

    #[tokio::test]
    async fn a_cancelled_download_keeps_what_arrived() {
        let body = model_bytes();
        let (url, served) = serve(body.clone(), true).await;
        let dir = tempfile::tempdir().unwrap();
        let (part, target) = (dir.path().join("model.gguf.part"), dir.path().join("model.gguf"));
        std::fs::write(&part, &body[..1_000]).unwrap();
        let cancel = CancelFlag::default();
        cancel.cancel();
        let error = download_file(
            &reqwest::Client::new(),
            &url,
            &file_for(&body, None),
            &part,
            &target,
            &cancel,
            &mut |_| {},
        )
        .await
        .unwrap_err();
        assert_eq!(error.code(), "cancelled");
        assert!(served.lock().ranges.is_empty());
        assert_eq!(std::fs::read(&part).unwrap(), &body[..1_000]);
        assert!(!target.exists());
    }

    #[test]
    fn one_download_per_model() {
        let downloads = Downloads::default();
        assert!(downloads.begin_download("a").is_some());
        assert!(downloads.begin_download("a").is_none());
        downloads.end_download("a");
        assert!(downloads.begin_download("a").is_some());
    }
}
