//! The search indexer, owning the index end to end.

use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::sync::broadcast::{self, error::RecvError};
use tokio::sync::{mpsc, oneshot};
use tokio::time::Instant;

use super::hybrid::{ChatSearchHit, SearchHit};
use super::index::{
    self, ChatLine, ChunkData, FileHit, FileSource, MeetingText, PictureTask, clear_index, count_missing_vectors,
    drop_piece, find_file_id, find_next_picture, get_file_source, list_embedded_texts, list_source_ids,
    read_chat_lines, read_dictation_text, read_meeting_text, save_file_vector, save_pieces,
};
use super::pieces::{split_chat, split_dictation, split_document, split_meeting, split_notes, split_pictures};
use super::sources::{
    SourceState, get_index_state, list_pending_sources, list_stale_sources, list_unindexed_sources, set_index_state,
};
use super::{Embedder, Reranker};
use crate::events::Event;
use crate::library::assets::is_plain_text;
use crate::library::{DocumentReader, PageWord};
use crate::models::gpu::Priority;
use crate::models::reservation::follow_reservation;
use crate::sessions::items::ItemKind;
use crate::settings::general::read_general;
use crate::settings::read_settings;
use crate::store::Store;
use crate::store::schema::PICTURE_PIECE;
use crate::{Error, Result, now_ms};

/// How long saves settle before their meeting or chat is indexed (typing a note indexes once).
const SETTLE: Duration = Duration::from_secs(2);
/// Texts per embedding call (bounds the memory one call takes).
const EMBED_BATCH: usize = 8;
/// The longer side, in pixels, a page or image is drawn at for its picture (the model reads it at 280 image tokens).
const PICTURE_MAX_SIDE: u32 = 1024;
/// The indexer's version: raise it when how sources are read or split changes, and every library file is indexed again.
const INDEXER_VERSION: i64 = 4;
/// A file read as PDF pages (the apps save every PDF with this type).
const PDF_MEDIA_TYPE: &str = "application/pdf";
/// The media types of images, whose picture is the image itself.
const IMAGE_MEDIA_TYPE: &str = "image/";
/// Why a file with no text (a scan, an empty file) isn't ready.
const NO_TEXT: &str = "No text in it";
/// Why a document isn't ready when there is no document reader to read it (a build without the Mac's).
const UNREADABLE: &str = "This kind of file can't be read here";
/// Passages a refined document search gives the reranker to order (the eval measured 30; fewer keep the wait short).
const RERANK_POOL: usize = 20;
/// Why a rebuild couldn't be asked for.
const NOT_RUNNING: &str = "The search index isn't running";

/// What a rebuild covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    All,
    Meetings,
    Chats,
}

/// A document's name and its text page by page (a text file is one page), as `get_document_pages` returns them.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct DocumentPages {
    pub name: String,
    pub pages: Vec<String>,
}

/// What the indexer is asked besides the events it follows.
enum Command {
    /// Search's embedding model just finished downloading.
    EmbedderReady,
    Rebuild(Scope, oneshot::Sender<Result<()>>),
}

/// What indexing and search need: the store, the embedding model, the reranker, and the document reader.
struct Context {
    store: Store,
    embedder: Arc<dyn Embedder>,
    reranker: Option<Arc<dyn Reranker>>,
    reader: Option<Arc<dyn DocumentReader>>,
}

/// The running indexer. Cheap to clone; dropping every clone stops it.
#[derive(Clone)]
pub struct Indexer {
    context: Arc<Context>,
    commands: mpsc::UnboundedSender<Command>,
}

impl std::fmt::Debug for Indexer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Indexer").finish_non_exhaustive()
    }
}

// ── Lifecycle ──

impl Indexer {
    /// Starts following meeting and chat saves and documents you gave the app, on a tokio task.
    pub fn start_indexer(
        store: Store,
        events: broadcast::Receiver<Event>,
        embedder: Arc<dyn Embedder>,
        reranker: Option<Arc<dyn Reranker>>,
        reader: Option<Arc<dyn DocumentReader>>,
    ) -> Indexer {
        let context = Arc::new(Context {
            store,
            embedder,
            reranker,
            reader,
        });
        let (commands, receiver) = mpsc::unbounded_channel();
        tokio::spawn(follow_saves(Arc::clone(&context), events, receiver));
        Indexer { context, commands }
    }

    /// Search's embedding model finished downloading: the pieces without a vector get one.
    pub fn notify_embedder_ready(&self) {
        let _ = self.commands.send(Command::EmbedderReady);
    }

    /// Calls `notify_embedder_ready` when a model `is_embedder` names finishes downloading, until all clones drop.
    pub fn follow_downloads(&self, mut events: broadcast::Receiver<Event>, is_embedder: fn(&str) -> bool) {
        let commands = self.commands.downgrade();
        tokio::spawn(async move {
            loop {
                match events.recv().await {
                    Ok(Event::ModelDownloadFinished {
                        model_id,
                        error: None,
                        cancelled: false,
                    }) if is_embedder(&model_id) => {
                        let Some(commands) = commands.upgrade() else { return };
                        let _ = commands.send(Command::EmbedderReady);
                    }
                    Ok(_) | Err(RecvError::Lagged(_)) => {}
                    Err(RecvError::Closed) => return,
                }
            }
        });
    }
}

// ── Worker ──

/// Runs `work` on the blocking pool with the context; a panic in it is logged.
async fn run_indexing<T: Send + 'static>(
    context: &Arc<Context>,
    work: impl FnOnce(&Context) -> T + Send + 'static,
) -> Option<T> {
    let context = Arc::clone(context);
    tokio::task::spawn_blocking(move || work(&context))
        .await
        .inspect_err(|error| tracing::error!("indexing stopped: {error}"))
        .ok()
}

/// The worker: saves settle, then each is indexed once; launch, downloads and rebuilds run as they come, one at a time.
async fn follow_saves(
    context: Arc<Context>,
    mut events: broadcast::Receiver<Event>,
    mut commands: mpsc::UnboundedReceiver<Command>,
) {
    let mut pending: BTreeSet<(ItemKind, String)> = BTreeSet::new();
    // PDFs whose notes alone changed.
    let mut marked: BTreeSet<String> = BTreeSet::new();
    let mut due: Option<Instant> = None;
    // Pictures may be waiting: they are embedded one per turn of this loop, after anything else that is due.
    let mut pictures_due = true;
    // Texts and pictures that came during a voice conversation are saved without vectors; its end is when they get them.
    let mut reservation = follow_reservation();
    loop {
        let settle_at = due;
        let settled = async move {
            match settle_at {
                Some(at) => tokio::time::sleep_until(at).await,
                None => std::future::pending().await,
            }
        };
        let idle = pictures_due && due.is_none();
        tokio::select! {
            biased;
            event = events.recv() => {
                let queued = match event {
                    Ok(Event::MeetingUpdated { meeting_id }) => vec![(ItemKind::Meeting, meeting_id)],
                    Ok(Event::ChatSaved { session_id }) => vec![(ItemKind::Chat, session_id)],
                    Ok(Event::FileAdded { asset_id }) => vec![(ItemKind::File, asset_id)],
                    Ok(Event::FileMarked { asset_id }) => {
                        marked.insert(asset_id);
                        Vec::new()
                    }
                    Ok(Event::DictationSaved { id }) => vec![(ItemKind::Dictation, id)],
                    Ok(Event::StoreOpened) => {
                        run_indexing(&context, |context| {
                            retry_unindexed(context);
                            if context.embedder.is_installed() {
                                catch_up_pending(context);
                            }
                        })
                        .await;
                        pictures_due = true;
                        // A save still settling when the app last quit, or one that failed, is indexed now.
                        list_stale(&context).await
                    }
                    Ok(_) => Vec::new(),
                    Err(RecvError::Lagged(missed)) => {
                        // Saves among the missed events must not wait for a relaunch: every stale source is queued.
                        tracing::warn!("the search indexer missed {missed} events; reconciling");
                        list_stale(&context).await
                    }
                    Err(RecvError::Closed) => return,
                };
                pending.extend(queued);
                if !(pending.is_empty() && marked.is_empty()) {
                    due = due.or_else(|| Some(Instant::now() + SETTLE));
                }
            }
            command = commands.recv() => match command {
                Some(Command::EmbedderReady) => {
                    run_indexing(&context, catch_up_pending).await;
                    pictures_due = true;
                }
                Some(Command::Rebuild(scope, done)) => {
                    let (result_tx, result_rx) = oneshot::channel();
                    run_indexing(&context, move |context| {
                        let _ = result_tx.send(rebuild_scope(context, scope));
                    })
                    .await;
                    let result = result_rx.await.unwrap_or_else(|_| Err(Error::Internal("the rebuild stopped".into())));
                    let _ = done.send(result);
                }
                None => return,
            },
            Ok(()) = reservation.changed() => {
                if !*reservation.borrow_and_update() {
                    run_indexing(&context, catch_up_pending).await;
                    pictures_due = true;
                }
            }
            () = settled => {
                due = None;
                let sources = std::mem::take(&mut pending);
                let marked = std::mem::take(&mut marked);
                run_indexing(&context, move |context| {
                    for (owner, id) in &sources {
                        log_failure(index_source(context, *owner, id), *owner, id);
                    }
                    for id in marked.into_iter().map(|id| (ItemKind::File, id)).filter(|s| !sources.contains(s)) {
                        log_failure(index_notes(context, &id.1), id.0, &id.1);
                    }
                })
                .await;
                pictures_due = true;
            }
            () = std::future::ready(()), if idle => {
                pictures_due = run_indexing(&context, embed_next_picture).await.unwrap_or(false);
            }
        }
    }
}

/// Sources changed or unfinished since they were last indexed; none when they can't be read (logged).
async fn list_stale(context: &Arc<Context>) -> Vec<(ItemKind, String)> {
    context
        .store
        .read_blocking(list_stale_sources)
        .await
        .inspect_err(|error| tracing::error!("finding stale sources failed: {error}"))
        .unwrap_or_default()
}

/// Embeds the next waiting picture in a GPU turn of its own; whether there may be more (false: none, or no model yet).
fn embed_next_picture(context: &Context) -> bool {
    let task = match context.store.read_now(find_next_picture) {
        Ok(Some(task)) => task,
        Ok(None) => return false,
        Err(error) => {
            tracing::error!("finding the next picture failed: {error}");
            return false;
        }
    };
    match embed_picture(context, &task) {
        Ok(()) => true,
        Err(Error::Unavailable(_)) => false,
        // A page that can't be drawn or read is left out; the file's text and other pages stay searchable.
        Err(error) => {
            tracing::warn!("picture {} of file {} left out: {error}", task.chunk_id, task.file_id);
            let dropped = context.store.write_now(|conn| drop_piece(conn, task.chunk_id));
            dropped.and_then(|()| settle_file(context, &task.file_id)).is_ok()
        }
    }
}

/// One picture read, embedded and saved, then its file's state moved on.
fn embed_picture(context: &Context, task: &PictureTask) -> Result<()> {
    let Some(reader) = &context.reader else {
        return Err(Error::Unavailable(UNREADABLE.into()));
    };
    let path = context.store.paths().app_data.join(&task.path);
    let picture = reader.read_picture(&path, task.page.map(|p| p as u32), PICTURE_MAX_SIDE)?;
    let vector = context.embedder.embed_picture(&picture, Priority::Background)?;
    context
        .store
        .write_now(|conn| save_file_vector(conn, task.chunk_id, &vector))?;
    settle_file(context, &task.file_id)
}

/// A file's state by the vectors it lacks: ready once nothing is left, else pending (the apps see the count move).
fn settle_file(context: &Context, file_id: &str) -> Result<()> {
    let left = context
        .store
        .read_now(|conn| count_missing_vectors(conn, ItemKind::File, file_id))?;
    let state = if left == 0 {
        SourceState::Ready
    } else {
        SourceState::Pending
    };
    record_state(context, ItemKind::File, file_id, state, None);
    Ok(())
}

/// Logs a source that couldn't be indexed (its state says so; the next save or launch tries again).
fn log_failure(result: Result<()>, owner: ItemKind, id: &str) {
    if let Err(error) = result {
        tracing::error!("indexing {owner:?} {id} failed: {error}");
    }
}

/// Indexes one source: its pieces saved, searchable by words at once, then the vectors it lacks (pictures by their own pass).
fn index_source(context: &Context, owner: ItemKind, id: &str) -> Result<()> {
    let store = &context.store;
    let state = store.read_now(|conn| get_index_state(conn, owner, id))?;
    if owner == ItemKind::File && state.is_some_and(|s| s.is_done(INDEXER_VERSION)) {
        return Ok(());
    }
    let pieces = match read_pieces(context, owner, id) {
        Ok(Some(pieces)) => pieces,
        Ok(None) => return Ok(()),
        Err(error) => return mark_failed(context, owner, id, error),
    };
    if is_unchanged(&pieces, &read_embedded(context, owner, id)?) && state.is_some_and(|s| s.is_done(INDEXER_VERSION)) {
        // Checked now, so a launch doesn't take it for stale.
        return store
            .write_now(|conn| set_index_state(conn, owner, id, INDEXER_VERSION, SourceState::Ready, None, now_ms()));
    }
    save_and_embed(context, owner, id, pieces)
}

/// Indexes a marked-up PDF's notes alone: its own pieces and pictures stay, with their vectors.
fn index_notes(context: &Context, id: &str) -> Result<()> {
    let store = &context.store;
    let state = store.read_now(|conn| get_index_state(conn, ItemKind::File, id))?;
    let first = store.read_now(|conn| index::find_notes_start(conn, id))?;
    let (Some(first), true) = (first, state.is_some_and(|s| s.version == INDEXER_VERSION)) else {
        return index_source(context, ItemKind::File, id);
    };
    let Some(file) = store.read_now(|conn| get_file_source(conn, id))? else {
        return Ok(());
    };
    let pieces = split_notes(&file.name, &read_notes(context, &file), first);
    if pieces.is_empty() {
        store.write_now(|conn| index::clear_notes(conn, id))?;
    } else {
        save_and_embed(context, ItemKind::File, id, pieces)?;
    }
    // Its own pieces and pictures may still be waiting for their vectors.
    settle_file(context, id)
}

/// The texts of a source's pieces that have their vector.
fn read_embedded(context: &Context, owner: ItemKind, id: &str) -> Result<BTreeSet<String>> {
    let texts = context.store.read_now(|conn| list_embedded_texts(conn, owner, id))?;
    Ok(texts.into_iter().collect())
}

/// Saves `pieces`, searchable by words at once, then the vectors they lack; its state follows.
fn save_and_embed(context: &Context, owner: ItemKind, id: &str, pieces: Vec<ChunkData>) -> Result<()> {
    let store = &context.store;
    store.write_now(|conn| save_pieces(conn, owner, id, &pieces))?;
    // Read after the save: a piece that moved to another place lost its vector and is embedded again.
    let have = read_embedded(context, owner, id)?;
    if !is_searched_by_meaning(owner) || pieces.iter().all(|p| have.contains(&p.chunk_text)) {
        record_state(context, owner, id, SourceState::Ready, None);
        return Ok(());
    }
    record_state(context, owner, id, SourceState::Pending, None);
    // No model yet: searchable by words, pending until it is downloaded. An embedding error leaves it pending too.
    let progress = |done, total| send_progress(context, owner, id, done, total);
    if let Some(embedded) = add_new_vectors(
        context.embedder.as_ref(),
        &have,
        pieces,
        Priority::Background,
        &progress,
    )? {
        store.write_now(|conn| save_pieces(conn, owner, id, &embedded))?;
        // Pictures still waiting keep it pending: the picture pass embeds them one per turn.
        if store.read_now(|conn| count_missing_vectors(conn, owner, id))? == 0 {
            record_state(context, owner, id, SourceState::Ready, None);
        }
    }
    Ok(())
}

/// Whether a source of `owner` gets vectors: dictations are only ever found by their words.
fn is_searched_by_meaning(owner: ItemKind) -> bool {
    owner != ItemKind::Dictation
}

/// Whether the saved pieces are these, each with its vector: nothing added, changed or removed.
fn is_unchanged(pieces: &[ChunkData], have: &BTreeSet<String>) -> bool {
    let wanted: BTreeSet<&String> = pieces.iter().map(|p| &p.chunk_text).collect();
    wanted.len() == have.len() && wanted.iter().all(|text| have.contains(*text))
}

/// The source's pieces as the store has it now; `None` leaves its index as it is.
fn read_pieces(context: &Context, owner: ItemKind, id: &str) -> Result<Option<Vec<ChunkData>>> {
    let store = &context.store;
    let source = match owner {
        ItemKind::Meeting => Source::Meeting(store.read_now(|conn| read_meeting_text(conn, id))?),
        ItemKind::Chat => Source::Chat(store.read_now(|conn| read_chat_lines(conn, id))?),
        ItemKind::File => match store.read_now(|conn| get_file_source(conn, id))? {
            Some(file) => Source::File(Some(read_document_text(context, &file)?)),
            None => Source::File(None),
        },
        ItemKind::Dictation => Source::Dictation(store.read_now(|conn| read_dictation_text(conn, id))?),
    };
    split_source(source)
}

/// What a source is indexed from, as the store has it (`None`: it's gone).
enum Source {
    Meeting(Option<MeetingText>),
    Chat(Option<Vec<ChatLine>>),
    File(Option<DocumentText>),
    Dictation(Option<String>),
}

/// A library file's text: a PDF's pages, or any other document whole as one page.
struct DocumentText {
    /// Its name, which heads each of its pieces.
    name: String,
    pages: Vec<String>,
    /// What is written on a PDF's pages in notes and text boxes, page by page; empty for any other document.
    notes: Vec<String>,
    /// Its pieces' type: `page` for a PDF's, `text` for any other document's.
    kind: &'static str,
    /// Its pages (a PDF) or the image are searched as pictures too.
    pictures: bool,
}

/// `hits` reordered by the reranker's scores, the best `limit`; search's own order when the reranker fails.
async fn rerank_hits(reranker: Arc<dyn Reranker>, query: String, hits: Vec<FileHit>, limit: usize) -> Vec<FileHit> {
    let passages: Vec<String> = hits.iter().map(|h| h.chunk_text.clone()).collect();
    let scored = tokio::task::spawn_blocking(move || reranker.rerank(&query, &passages, Priority::Interactive)).await;
    let checked = scored
        .map_err(Error::from)
        .and_then(|scored| scored)
        .and_then(|scores| {
            (scores.len() == hits.len())
                .then_some(scores)
                .ok_or_else(|| Error::Internal("the reranker scored another number of passages".into()))
        });
    let scores = match checked {
        Ok(scores) => scores,
        Err(error) => {
            tracing::warn!("Reranking failed ({error}); search keeps its own order");
            return hits.into_iter().take(limit).collect();
        }
    };
    let mut ranked: Vec<(f64, FileHit)> = scores.into_iter().zip(hits).collect();
    ranked.sort_by(|a, b| b.0.total_cmp(&a.0));
    ranked.into_iter().take(limit).map(|(_, hit)| hit).collect()
}

/// The document at `path`, as search has it.
fn find_document(context: &Context, path: &str) -> Result<FileSource> {
    let find = |conn: &rusqlite::Connection| {
        let id = find_file_id(conn, path)?;
        id.map_or(Ok(None), |id| get_file_source(conn, &id))
    };
    context
        .store
        .read_now(find)?
        .ok_or_else(|| Error::NotFound(format!("No document at {path}")))
}

/// A library file's text: plain text from disk, anything else by the document reader (an error when there is none).
fn read_document_text(context: &Context, file: &FileSource) -> Result<DocumentText> {
    let path = context.store.paths().app_data.join(&file.path);
    if is_plain_text(&file.media_type) {
        let bytes = std::fs::read(&path)
            .map_err(|e| Error::Io(std::io::Error::new(e.kind(), format!("{}: {e}", file.name))))?;
        return Ok(DocumentText {
            name: file.name.clone(),
            pages: vec![String::from_utf8_lossy(&bytes).into_owned()],
            notes: Vec::new(),
            kind: index::UNPAGED_PIECE,
            pictures: false,
        });
    }
    let Some(reader) = &context.reader else {
        return Err(Error::Unavailable(UNREADABLE.into()));
    };
    Ok(if file.media_type == PDF_MEDIA_TYPE {
        DocumentText {
            name: file.name.clone(),
            pages: reader.read_pdf_pages(&path)?,
            notes: read_notes(context, file),
            kind: index::PAGE_PIECE,
            pictures: file.pictures,
        }
    } else {
        DocumentText {
            name: file.name.clone(),
            pages: vec![reader.read_text(&path)?],
            notes: Vec::new(),
            kind: index::UNPAGED_PIECE,
            pictures: file.pictures && file.media_type.starts_with(IMAGE_MEDIA_TYPE),
        }
    })
}

/// What is written on a PDF's pages in notes and text boxes; none (logged) when they can't be read, as its own words can.
fn read_notes(context: &Context, file: &FileSource) -> Vec<String> {
    let Some(reader) = &context.reader else {
        return Vec::new();
    };
    reader
        .read_pdf_notes(&context.store.paths().app_data.join(&file.path))
        .inspect_err(|error| tracing::warn!("the notes on {} left out: {error}", file.path))
        .unwrap_or_default()
}

/// Each page's words with the notes written on it after them.
fn join_notes(mut pages: Vec<String>, notes: Vec<String>) -> Vec<String> {
    for (page, note) in pages.iter_mut().zip(notes).filter(|(_, note)| !note.is_empty()) {
        page.push_str("\n\nNotes on this page:\n");
        page.push_str(&note);
    }
    pages
}

/// The pieces a source is saved as; `None` leaves its index as it is; an error for a file with no text to search.
fn split_source(source: Source) -> Result<Option<Vec<ChunkData>>> {
    Ok(match source {
        Source::Meeting(Some(text)) if !text.waiting => Some(split_meeting(&text)),
        Source::Chat(Some(lines)) => Some(split_chat(&lines)),
        Source::Dictation(Some(text)) => Some(split_dictation(&text)),
        Source::File(Some(text)) => {
            let mut pieces = split_document(&text.name, &text.pages, text.kind);
            if text.pictures {
                let pages = (text.kind == index::PAGE_PIECE).then_some(text.pages.len());
                pieces.extend(split_pictures(&text.name, pages, pieces.len()));
            }
            pieces.extend(split_notes(&text.name, &text.notes, pieces.len()));
            if pieces.is_empty() {
                return Err(Error::InvalidInput(NO_TEXT.into()));
            }
            Some(pieces)
        }
        _ => None,
    })
}

/// The reason a failed source is kept with: the error's own words, without its code's prefix.
fn describe_failure(error: &Error) -> String {
    match error {
        Error::NotFound(reason)
        | Error::InvalidInput(reason)
        | Error::Unavailable(reason)
        | Error::Database(reason)
        | Error::Internal(reason) => reason.clone(),
        Error::Io(error) => error.to_string(),
        other => other.to_string(),
    }
}

/// Tells the apps how far a source's vectors have come: `done` of `total` passages.
fn send_progress(context: &Context, owner: ItemKind, id: &str, done: usize, total: usize) {
    context.store.events().send_event(Event::SourceProgressed {
        owner_kind: owner.index_kind().into(),
        owner_id: id.into(),
        done: done as u64,
        total: total as u64,
    });
}

/// Keeps how indexing the source went and tells the apps.
fn record_state(context: &Context, owner: ItemKind, id: &str, state: SourceState, error: Option<&str>) {
    let kept = context
        .store
        .write_now(|conn| set_index_state(conn, owner, id, INDEXER_VERSION, state, error, now_ms()));
    if let Err(e) = kept {
        tracing::error!("{owner:?} {id} state not kept: {e}");
        return;
    }
    context.store.events().send_event(Event::SourceIndexed {
        owner_kind: owner.index_kind().into(),
        owner_id: id.into(),
        state: state.as_str().into(),
    });
}

/// Keeps the failure as the source's state, with why and returns it.
fn mark_failed(context: &Context, owner: ItemKind, id: &str, error: Error) -> Result<()> {
    record_state(context, owner, id, SourceState::Failed, Some(&describe_failure(&error)));
    Err(error)
}

/// The pieces with vectors for the texts that had none, `progress` told after each batch.
fn add_new_vectors(
    embedder: &dyn Embedder,
    have: &BTreeSet<String>,
    mut pieces: Vec<ChunkData>,
    priority: Priority,
    progress: &dyn Fn(usize, usize),
) -> Result<Option<Vec<ChunkData>>> {
    let missing: Vec<usize> = (0..pieces.len())
        .filter(|&i| pieces[i].chunk_type != PICTURE_PIECE && !have.contains(&pieces[i].chunk_text))
        .collect();
    let texts: Vec<String> = missing.iter().map(|&i| pieces[i].chunk_text.clone()).collect();
    let Some(vectors) = embed_in_batches(embedder, &texts, priority, progress)? else {
        return Ok(None);
    };
    for (i, vector) in missing.into_iter().zip(vectors) {
        pieces[i].embedding = Some(vector);
    }
    Ok(Some(pieces))
}

/// Vectors for `texts` in batches, each a GPU turn at `priority`, `progress` told how many are done after each.
fn embed_in_batches(
    embedder: &dyn Embedder,
    texts: &[String],
    priority: Priority,
    progress: &dyn Fn(usize, usize),
) -> Result<Option<Vec<Vec<f32>>>> {
    let mut vectors = Vec::with_capacity(texts.len());
    for batch in texts.chunks(EMBED_BATCH) {
        match embedder.embed_passages(batch, priority) {
            Ok(v) => {
                vectors.extend(v);
                progress(vectors.len(), texts.len());
            }
            Err(Error::Unavailable(_)) => return Ok(None),
            Err(error) => return Err(error),
        }
    }
    Ok(Some(vectors))
}

/// At launch: documents this indexer hasn't read (new, or read by an older one) and sources indexed before states were kept.
fn retry_unindexed(context: &Context) {
    match context
        .store
        .read_now(|conn| list_unindexed_sources(conn, INDEXER_VERSION))
    {
        Ok(sources) => sources
            .into_iter()
            .for_each(|(owner, id)| log_failure(index_source(context, owner, &id), owner, &id)),
        Err(error) => tracing::error!("finding sources to index failed: {error}"),
    }
}

/// The sources still pending (pieces without a vector: the model was missing, busy or failed), read from their states.
fn catch_up_pending(context: &Context) {
    match context.store.read_now(list_pending_sources) {
        Ok(sources) => sources
            .into_iter()
            .for_each(|(owner, id)| log_failure(index_source(context, owner, &id), owner, &id)),
        Err(error) => tracing::error!("finding pending sources failed: {error}"),
    }
}

/// Everything in `scope` cleared and indexed again, announcing progress source by source and then the end.
fn rebuild_scope(context: &Context, scope: Scope) -> Result<()> {
    let owners: &[ItemKind] = match scope {
        Scope::All => &ItemKind::ALL,
        Scope::Meetings => &[ItemKind::Meeting],
        Scope::Chats => &[ItemKind::Chat],
    };
    let events = context.store.events();
    for &owner in owners {
        context.store.write_now(|conn| clear_index(conn, owner))?;
        let ids = context.store.read_now(|conn| list_source_ids(conn, owner))?;
        for (i, id) in ids.iter().enumerate() {
            events.send_event(Event::IndexProgressed {
                done: i as u64 + 1,
                total: ids.len() as u64,
            });
            log_failure(index_source(context, owner, id), owner, id);
        }
    }
    events.send_event(Event::IndexRebuilt);
    Ok(())
}

// ── What the apps ask ──

impl Indexer {
    /// One query's vector, or none (words only) while the model isn't downloaded.
    async fn embed_query(&self, query: &str) -> Result<Option<Vec<f32>>> {
        let embedder = Arc::clone(&self.context.embedder);
        let query = query.to_owned();
        match tokio::task::spawn_blocking(move || embedder.embed_query(&query, Priority::Interactive)).await? {
            Ok(vector) => Ok(Some(vector)),
            Err(Error::Unavailable(_)) => Ok(None),
            Err(error) => Err(error),
        }
    }

    /// Meeting pieces matching `query`, best first, in every meeting or only `within` these, at most `per_meeting` of each.
    pub async fn search_meetings(
        &self,
        query: String,
        limit: usize,
        within: Option<Vec<String>>,
        per_meeting: Option<usize>,
    ) -> Result<Vec<SearchHit>> {
        let vector = self.embed_query(&query).await?;
        self.context
            .store
            .read_blocking(move |conn| {
                index::search_meetings(conn, &query, vector.as_deref(), limit, within.as_deref(), per_meeting)
            })
            .await
    }

    /// Chat pieces matching `query`, best first.
    pub async fn search_chats(&self, query: String, limit: usize) -> Result<Vec<ChatSearchHit>> {
        let vector = self.embed_query(&query).await?;
        self.context
            .store
            .read_blocking(move |conn| index::search_chats(conn, &query, vector.as_deref(), limit))
            .await
    }

    /// Documents' passages matching `query`, best first, each with its page.
    pub async fn search_documents(
        &self,
        query: String,
        limit: usize,
        paths: Option<Vec<String>>,
    ) -> Result<Vec<FileHit>> {
        let vector = self.embed_query(&query).await?;
        let reranker = self.find_reranker().await;
        let pool = if reranker.is_some() {
            limit.max(RERANK_POOL)
        } else {
            limit
        };
        let searched = query.clone();
        let hits = self
            .context
            .store
            .read_blocking(move |conn| index::search_files(conn, &searched, vector.as_deref(), pool, paths.as_deref()))
            .await?;
        Ok(match reranker {
            Some(reranker) => rerank_hits(reranker, query, hits, limit).await,
            None => hits,
        })
    }

    /// The reranker when Refine results is on and its model is downloaded.
    async fn find_reranker(&self) -> Option<Arc<dyn Reranker>> {
        let reranker = self.context.reranker.clone().filter(|r| r.is_installed())?;
        let settings = read_settings(&self.context.store).await.ok()?;
        read_general(&settings).refine_search.then_some(reranker)
    }

    /// A document's text, page by page, read from its file: what reading a document and sending it whole take.
    pub async fn get_document_pages(&self, path: String) -> Result<DocumentPages> {
        let context = Arc::clone(&self.context);
        tokio::task::spawn_blocking(move || {
            let text = read_document_text(&context, &find_document(&context, &path)?)?;
            Ok(DocumentPages {
                name: text.name,
                pages: join_notes(text.pages, text.notes),
            })
        })
        .await?
    }

    /// The words on a scanned page (from 1) of the PDF at `path` and where they are; none for a page with text of its own.
    pub async fn read_page_words(&self, path: String, page: u32) -> Result<Vec<PageWord>> {
        let context = Arc::clone(&self.context);
        tokio::task::spawn_blocking(move || {
            let file = find_document(&context, &path)?;
            let Some(reader) = &context.reader else {
                return Err(Error::Unavailable(UNREADABLE.into()));
            };
            reader.read_page_words(&context.store.paths().app_data.join(&file.path), page)
        })
        .await?
    }

    /// Clears `scope`'s index and indexes everything in it again (Settings › Search Index), on the indexer's task.
    pub async fn rebuild_index(&self, scope: Scope) -> Result<()> {
        let (done, finished) = oneshot::channel();
        self.commands
            .send(Command::Rebuild(scope, done))
            .map_err(|_| Error::Unavailable(NOT_RUNNING.into()))?;
        finished.await.map_err(|_| Error::Unavailable(NOT_RUNNING.into()))?
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::search::testing::{axis_vector, insert_meeting, open_test_store, open_test_store_at};
    use crate::store::schema::DEFAULT_DIM;

    fn meeting(waiting: bool) -> MeetingText {
        MeetingText {
            title: "Weekly sync".into(),
            transcript: "We ship on Friday.".into(),
            waiting,
            ..Default::default()
        }
    }

    #[test]
    fn a_ready_meeting_is_indexed_and_one_still_waiting_for_its_transcript_is_left_as_it_is() {
        let ready = split_source(Source::Meeting(Some(meeting(false)))).unwrap().unwrap();
        assert_eq!(
            ready.iter().map(|p| p.chunk_text.as_str()).collect::<Vec<_>>(),
            vec!["Weekly sync", "We ship on Friday."]
        );
        assert!(split_source(Source::Meeting(Some(meeting(true)))).unwrap().is_none());
    }

    #[test]
    fn an_item_that_is_gone_leaves_nothing_to_save() {
        assert!(split_source(Source::Meeting(None)).unwrap().is_none());
        assert!(split_source(Source::Chat(None)).unwrap().is_none());
        assert!(split_source(Source::File(None)).unwrap().is_none());
    }

    #[test]
    fn a_scan_is_searched_by_its_pictures_or_fails_without_them() {
        let scan = |pictures| DocumentText {
            name: "scan.pdf".into(),
            pages: vec![String::new(), "  ".into()],
            notes: Vec::new(),
            kind: "page",
            pictures,
        };
        let error = split_source(Source::File(Some(scan(false)))).unwrap_err();
        assert_eq!(describe_failure(&error), NO_TEXT);
        let pieces = split_source(Source::File(Some(scan(true)))).unwrap().unwrap();
        let pages: Vec<_> = pieces.iter().map(|p| (p.chunk_type.as_str(), p.page)).collect();
        assert_eq!(pages, [(PICTURE_PIECE, Some(1)), (PICTURE_PIECE, Some(2))]);
    }

    #[test]
    fn a_chat_is_saved_as_its_turns() {
        let lines = vec![
            ChatLine {
                from_user: true,
                text: "What did we decide about the launch?".into(),
            },
            ChatLine {
                from_user: false,
                text: "We ship on Friday.".into(),
            },
        ];
        let pieces = split_source(Source::Chat(Some(lines))).unwrap().unwrap();
        assert_eq!(
            pieces[0].chunk_text,
            "User: What did we decide about the launch?\nAssistant: We ship on Friday."
        );
    }

    /// Deterministic vectors: each text leans on an axis picked from its bytes.
    struct FakeEmbedder;

    impl Embedder for FakeEmbedder {
        fn embed_passages(&self, texts: &[String], _priority: Priority) -> Result<Vec<Vec<f32>>> {
            Ok(texts
                .iter()
                .map(|text| {
                    let axis = text.bytes().map(usize::from).sum::<usize>() % (DEFAULT_DIM as usize - 1);
                    axis_vector(axis, axis + 1, 0.1)
                })
                .collect())
        }
    }

    /// Embedding tells how far it got after each batch: what the apps show as a source's progress.
    #[test]
    fn embedding_reports_progress_after_each_batch() {
        let texts: Vec<String> = (0..20).map(|i| format!("passage {i}")).collect();
        let told = std::sync::Mutex::new(Vec::new());
        let vectors = embed_in_batches(&FakeEmbedder, &texts, Priority::Background, &|done, total| {
            told.lock().unwrap().push((done, total));
        })
        .unwrap()
        .unwrap();
        assert_eq!(vectors.len(), 20);
        assert_eq!(*told.lock().unwrap(), [(8, 20), (16, 20), (20, 20)]);
    }

    /// Waits for the source's index state to become `state`, as `Event::SourceIndexed` says.
    async fn wait_for_state(events: &mut broadcast::Receiver<Event>, id: &str, state: &str) {
        let wait = async {
            loop {
                if let Event::SourceIndexed {
                    owner_id, state: now, ..
                } = events.recv().await.unwrap()
                    && owner_id == id
                    && now == state
                {
                    return;
                }
            }
        };
        tokio::time::timeout(Duration::from_secs(60), wait)
            .await
            .expect("the source reached its state");
    }

    #[tokio::test(start_paused = true)]
    async fn a_saved_meeting_is_embedded_and_ready_once_saves_settle() {
        let store = open_test_store();
        let mut seen = store.events().subscribe_events();
        let indexer = Indexer::start_indexer(
            store.clone(),
            store.events().subscribe_events(),
            Arc::new(FakeEmbedder),
            None,
            None,
        );
        store
            .write_blocking(|conn| {
                insert_meeting(conn, "m1", "ready");
                conn.execute(
                    "INSERT INTO transcripts (meeting_id, text, created_at) VALUES ('m1', 'We ship on Friday. Priya runs the launch.', 1)",
                    [],
                )?;
                Ok(())
            })
            .await
            .unwrap();
        let saved_at = Instant::now();
        store.events().send_event(Event::MeetingUpdated {
            meeting_id: "m1".into(),
        });
        wait_for_state(&mut seen, "m1", "ready").await;
        assert!(saved_at.elapsed() >= SETTLE, "indexed once saves settled");

        let (pieces, embedded, state, error) = store
            .write_blocking(|conn| {
                let pieces: i64 = conn.query_row(
                    "SELECT COUNT(*) FROM chunks WHERE owner_kind = 'meeting' AND owner_id = 'm1'",
                    [],
                    |row| row.get(0),
                )?;
                let embedded = list_embedded_texts(conn, ItemKind::Meeting, "m1")?.len() as i64;
                let (state, error): (String, Option<String>) = conn.query_row(
                    "SELECT state, error FROM index_state WHERE owner_kind = 'meeting' AND owner_id = 'm1'",
                    [],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )?;
                Ok((pieces, embedded, state, error))
            })
            .await
            .unwrap();
        assert_eq!(pieces, 2, "its title and its transcript");
        assert_eq!(embedded, pieces, "every piece has a vector");
        assert_eq!((state.as_str(), error), ("ready", None));

        let hits = indexer.search_meetings("Priya".into(), 5, None, Some(1)).await.unwrap();
        assert_eq!(hits.first().map(|h| h.meeting_id.as_str()), Some("m1"));
    }

    // Every piece left after the save already has its vector; the removed one must still leave search.
    #[tokio::test(start_paused = true)]
    async fn a_save_that_only_removes_text_takes_it_out_of_search() {
        let store = open_test_store();
        let mut seen = store.events().subscribe_events();
        let _indexer = Indexer::start_indexer(
            store.clone(),
            store.events().subscribe_events(),
            Arc::new(FakeEmbedder),
            None,
            None,
        );
        store
            .write_blocking(|conn| {
                insert_meeting(conn, "m1", "ready");
                conn.execute_batch(
                    "INSERT INTO transcripts (meeting_id, text, created_at) VALUES ('m1', 'We ship on Friday.', 1);
                     INSERT INTO notes (id, meeting_id, text, created_at, updated_at) VALUES ('n1', 'm1', 'Ask Priya about the budget', 1, 1);",
                )?;
                Ok(())
            })
            .await
            .unwrap();
        let updated = || Event::MeetingUpdated {
            meeting_id: "m1".into(),
        };
        store.events().send_event(updated());
        wait_for_state(&mut seen, "m1", "ready").await;
        store
            .write_blocking(|conn| Ok(conn.execute("DELETE FROM notes WHERE meeting_id = 'm1'", [])?))
            .await
            .unwrap();
        store.events().send_event(updated());
        wait_for_state(&mut seen, "m1", "ready").await;
        let left: i64 = store
            .write_blocking(|conn| {
                Ok(conn.query_row(
                    "SELECT COUNT(*) FROM chunks WHERE owner_id = 'm1' AND chunk_text LIKE '%Priya%'",
                    [],
                    |row| row.get(0),
                )?)
            })
            .await
            .unwrap();
        assert_eq!(left, 0, "the removed note is no longer searchable");
    }

    // S3 a kept dictation is indexed on its save and found by its words; its delete takes it out.
    #[tokio::test(start_paused = true)]
    async fn a_dictation_is_found_by_its_words() {
        use crate::search::text_search::{SearchKind, SearchParams, search_text};
        use crate::transcription::dictations::{DictationRow, create_dictation, delete_dictation};

        let store = open_test_store();
        let mut seen = store.events().subscribe_events();
        let _indexer = Indexer::start_indexer(
            store.clone(),
            store.events().subscribe_events(),
            Arc::new(FakeEmbedder),
            None,
            None,
        );
        store
            .write_blocking(|conn| {
                create_dictation(
                    conn,
                    &DictationRow {
                        id: "d1".into(),
                        text: "Remind Priya the invoice is due Friday.".into(),
                        created_at: 1,
                        duration_ms: None,
                        model: None,
                    },
                )
            })
            .await
            .unwrap();
        store.events().send_event(Event::DictationSaved { id: "d1".into() });
        wait_for_state(&mut seen, "d1", "ready").await;
        let params = SearchParams {
            query: "invoice".into(),
            kinds: vec![SearchKind::Dictation],
            limit: 10,
            ..Default::default()
        };
        let page = store
            .write_blocking(move |conn| search_text(conn, &params))
            .await
            .unwrap();
        assert_eq!(page.hits.iter().map(|h| h.id.as_str()).collect::<Vec<_>>(), ["d1"]);
        let unembedded = store
            .read_blocking(|conn| count_missing_vectors(conn, ItemKind::Dictation, "d1"))
            .await
            .unwrap();
        assert_eq!(unembedded, 1, "a dictation is never embedded");
        let (pieces, states) = store
            .write_blocking(|conn| {
                delete_dictation(conn, &"d1".into())?;
                let count = |sql: &str| conn.query_row(sql, [], |row| row.get::<_, i64>(0));
                Ok((
                    count("SELECT COUNT(*) FROM chunks WHERE owner_kind = 'dictation'")?,
                    count("SELECT COUNT(*) FROM index_state WHERE owner_kind = 'dictation'")?,
                ))
            })
            .await
            .unwrap();
        assert_eq!((pieces, states), (0, 0), "its delete takes its pieces and state");
    }

    #[tokio::test(start_paused = true)]
    async fn a_pdf_with_no_reader_is_failed_and_says_why() {
        let folder = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(folder.path().join("assets")).unwrap();
        std::fs::write(folder.path().join("assets/q3.pdf"), b"%PDF-1.4").unwrap();
        let store = open_test_store_at(folder.path().to_path_buf());
        let mut seen = store.events().subscribe_events();
        let indexer = Indexer::start_indexer(
            store.clone(),
            store.events().subscribe_events(),
            Arc::new(FakeEmbedder),
            None,
            None,
        );
        store
            .write_blocking(|conn| {
                conn.execute(
                    "INSERT INTO assets (id, kind, path, meta, created_at, kept)
                     VALUES ('f1', 'file', 'assets/q3.pdf', '{\"name\":\"Q3.pdf\",\"mediaType\":\"application/pdf\"}', 1, 1)",
                    [],
                )?;
                Ok(())
            })
            .await
            .unwrap();
        store.events().send_event(Event::FileAdded { asset_id: "f1".into() });
        wait_for_state(&mut seen, "f1", "failed").await;

        let (state, error, pieces) = store
            .write_blocking(|conn| {
                let (state, error): (String, Option<String>) = conn.query_row(
                    "SELECT state, error FROM index_state WHERE owner_kind = 'file' AND owner_id = 'f1'",
                    [],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )?;
                let pieces: i64 = conn.query_row(
                    "SELECT COUNT(*) FROM chunks WHERE owner_kind = 'file' AND owner_id = 'f1'",
                    [],
                    |row| row.get(0),
                )?;
                Ok((state, error, pieces))
            })
            .await
            .unwrap();
        assert_eq!(
            (state.as_str(), error.as_deref(), pieces),
            ("failed", Some(UNREADABLE), 0)
        );
        let pages = indexer.get_document_pages("assets/q3.pdf".into()).await.unwrap_err();
        assert_eq!(pages.code(), "unavailable");
    }

    /// A two-page PDF read once, whose second page's note changes.
    #[derive(Default)]
    struct MarkedPdf {
        reads: std::sync::atomic::AtomicUsize,
        note: std::sync::Mutex<String>,
    }

    impl DocumentReader for MarkedPdf {
        fn read_pdf_pages(&self, _: &std::path::Path) -> Result<Vec<String>> {
            self.reads.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Ok(vec!["Revenue rose.".into(), "Costs fell.".into()])
        }

        fn read_pdf_notes(&self, _: &std::path::Path) -> Result<Vec<String>> {
            Ok(vec![String::new(), self.note.lock().unwrap().clone()])
        }

        fn read_page_words(&self, _: &std::path::Path, _: u32) -> Result<Vec<PageWord>> {
            Ok(Vec::new())
        }

        fn read_text(&self, _: &std::path::Path) -> Result<String> {
            Err(Error::Unavailable("not a PDF".into()))
        }

        fn read_picture(&self, _: &std::path::Path, _: Option<u32>, _: u32) -> Result<Vec<u8>> {
            Err(Error::Unavailable("not drawn".into()))
        }
    }

    /// Marking up a PDF makes its notes searchable without reading its pages (a scan's by OCR) or embedding them again.
    #[tokio::test]
    async fn a_marked_up_pdf_has_its_notes_indexed_and_nothing_else_read_again() {
        let store = open_test_store();
        store
            .write_blocking(|conn| {
                conn.execute(
                    "INSERT INTO assets (id, kind, path, meta, created_at, kept)
                     VALUES ('f1', 'file', 'assets/q3.pdf', '{\"name\":\"Q3.pdf\",\"mediaType\":\"application/pdf\"}', 1, 1)",
                    [],
                )?;
                Ok(())
            })
            .await
            .unwrap();
        let reader = Arc::new(MarkedPdf::default());
        let context = Context {
            store: store.clone(),
            embedder: Arc::new(FakeEmbedder),
            reranker: None,
            reader: Some(reader.clone()),
        };
        let read_pieces = || {
            store
                .read_now(|conn| {
                    Ok(conn
                        .prepare("SELECT c.id, c.chunk_text, c.page FROM chunks c JOIN vec_chunks v ON v.chunk_id = c.id ORDER BY c.chunk_index")?
                        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
                        .collect::<rusqlite::Result<Vec<(i64, String, i64)>>>()?)
                })
                .unwrap()
        };
        index_source(&context, ItemKind::File, "f1").unwrap();
        let own = read_pieces();
        assert_eq!(own.len(), 2);

        *reader.note.lock().unwrap() = "Ask finance about this.".into();
        index_notes(&context, "f1").unwrap();
        let noted = read_pieces();
        assert_eq!(noted[..2], own[..]);
        assert_eq!((noted[2].1.as_str(), noted[2].2), ("Q3\nAsk finance about this.", 2));

        reader.note.lock().unwrap().clear();
        index_notes(&context, "f1").unwrap();
        assert_eq!(read_pieces(), own);
        assert_eq!(reader.reads.load(std::sync::atomic::Ordering::SeqCst), 1);

        // One of its own pieces still waits for the model: marking the PDF up doesn't call it done.
        store
            .write_now(|conn| {
                conn.execute("DELETE FROM vec_chunks WHERE chunk_id = ?1", [own[0].0])?;
                Ok(())
            })
            .unwrap();
        index_notes(&context, "f1").unwrap();
        let state = store
            .read_now(|conn| get_index_state(conn, ItemKind::File, "f1"))
            .unwrap();
        assert!(!state.unwrap().is_done(INDEXER_VERSION));
    }

    /// No vectors until `ready` is set: the model is still downloading.
    struct DownloadingEmbedder {
        ready: Arc<std::sync::atomic::AtomicBool>,
    }

    impl Embedder for DownloadingEmbedder {
        fn embed_passages(&self, texts: &[String], priority: Priority) -> Result<Vec<Vec<f32>>> {
            if !self.ready.load(std::sync::atomic::Ordering::SeqCst) {
                return Err(Error::Unavailable("not downloaded".into()));
            }
            FakeEmbedder.embed_passages(texts, priority)
        }

        fn is_installed(&self) -> bool {
            self.ready.load(std::sync::atomic::Ordering::SeqCst)
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_source_waiting_for_the_model_gets_its_vectors_once_its_download_finishes() {
        let store = open_test_store();
        let mut seen = store.events().subscribe_events();
        let ready = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let indexer = Indexer::start_indexer(
            store.clone(),
            store.events().subscribe_events(),
            Arc::new(DownloadingEmbedder {
                ready: Arc::clone(&ready),
            }),
            None,
            None,
        );
        indexer.follow_downloads(store.events().subscribe_events(), |id| id == "embedder");
        store
            .write_blocking(|conn| {
                insert_meeting(conn, "m1", "ready");
                Ok(())
            })
            .await
            .unwrap();
        store.events().send_event(Event::MeetingUpdated {
            meeting_id: "m1".into(),
        });
        wait_for_state(&mut seen, "m1", "pending").await;

        ready.store(true, std::sync::atomic::Ordering::SeqCst);
        store.events().send_event(Event::ModelDownloadFinished {
            model_id: "other".into(),
            error: None,
            cancelled: false,
        });
        store.events().send_event(Event::ModelDownloadFinished {
            model_id: "embedder".into(),
            error: None,
            cancelled: false,
        });
        wait_for_state(&mut seen, "m1", "ready").await;
    }

    #[tokio::test(start_paused = true)]
    async fn a_save_lost_to_a_lagging_receiver_is_indexed_by_the_reconcile_pass() {
        let store = open_test_store();
        let _indexer = Indexer::start_indexer(
            store.clone(),
            store.events().subscribe_events(),
            Arc::new(FakeEmbedder),
            None,
            None,
        );
        // Let the indexer reach its first wait on the event stream.
        tokio::task::yield_now().await;
        store
            .write_blocking(|conn| {
                insert_meeting(conn, "lost", "ready");
                conn.execute(
                    "INSERT INTO transcripts (meeting_id, text, created_at) VALUES ('lost', 'The budget moves to March.', 1)",
                    [],
                )?;
                Ok(())
            })
            .await
            .unwrap();
        // The save's own event, then more events than the channel holds, so the indexer lags and misses the save.
        store.events().send_event(Event::MeetingUpdated {
            meeting_id: "lost".into(),
        });
        for _ in 0..2_000 {
            store.events().send_event(Event::SettingChanged {
                key: crate::settings::SettingKey::Haptics,
            });
        }
        // Subscribed after the flood, so this receiver doesn't lag too.
        let mut seen = store.events().subscribe_events();
        wait_for_state(&mut seen, "lost", "ready").await;
        let state = store
            .write_blocking(|conn| get_index_state(conn, ItemKind::Meeting, "lost"))
            .await
            .unwrap()
            .expect("the meeting has an index state");
        assert!(state.is_done(INDEXER_VERSION));
    }
}
