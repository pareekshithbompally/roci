//! On-device chat, search embeddings and read-aloud on llama.cpp in this process (`llama-shim-sys`, on transcribe.cpp's
//! ggml), on the Mac as on iPhone and iPad (docs/adr/0010). One registry holds what is loaded (one model per role). A
//! model loads only after a check that its memory fits what the app may still use (the shim's reading: iOS's own
//! per-app answer, `os_proc_available_memory`, on iPhone and iPad; free plus inactive memory on the Mac): its cost is
//! llama.cpp's own dry-run measurement with the settings the load uses, the least recently used other model is evicted
//! first, and a chat's context is halved (down to `MIN_CHAT_CONTEXT`) before a load is refused. Speech (transcribe.cpp)
//! asks the same registry for room. Models unload when idle, on delete, on memory pressure, and on quit.
//! Every call runs in a GPU turn, and the shim checks in after each token, batch or frame so more urgent work can step in.
//! Locks are taken in one order: the role's job queue, then the GPU turn, then the registry only to pick or load a model;
//! a running model is shared, so freeing it from the registry closes it when its job ends, never under it.

use std::cell::Cell;
use std::collections::HashMap;
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Once, OnceLock};
use std::time::Instant;

use llama_shim_sys as sys;
use parking_lot::Mutex;
use serde_json::{Value, json};

use super::catalog::{self, Kind};
use super::gpu::{self, Priority};
use super::readings::{log_memory, read_memory_figure, take_reply, to_c_path};
use super::{ModelId, storage};
use crate::events::{Event, Events};
use crate::{Error, Paths, Result};

/// Tokens a chat keeps in mind unless the caller asks for another size.
const CHAT_CONTEXT: c_int = 8192;
/// The smallest context a chat is fitted down to before its load is refused (llama-server's `--fit-ctx` default).
const MIN_CHAT_CONTEXT: c_int = 4096;
/// Tokens an embedding reads at most per text: a search piece is at most `MAX_PIECE_CHARS` (2,000) characters, under
/// ~1,000 tokens even in the densest scripts. llama.cpp measures its ceiling at 378 MB here, 1,696 MB at 8,192 tokens.
const EMBED_CONTEXT: c_int = 2048;
/// Image tokens a picture is read at: 1.6 s and 1.9 GB a page on an M2, against 13.8 s and 3.4 GB at the model's default.
const PICTURE_TOKENS: c_int = 280;
/// Tokens a reranker reads at most per pair: a search piece and its query in the model's template.
const RERANK_CONTEXT: c_int = 2048;
/// Memory left free beyond a model's own cost when deciding whether it fits.
const HEADROOM: u64 = 256 << 20;

/// A model named by its file rather than by the catalog (a GGUF in the Hugging Face cache, of any revision), and what it
/// is loaded as. Only chat models load this way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelFile {
    pub path: PathBuf,
    pub kind: Kind,
}

impl ModelFile {
    /// A chat model's weights file.
    pub fn chat(path: impl Into<PathBuf>) -> Self {
        ModelFile {
            path: path.into(),
            kind: Kind::Chat,
        }
    }

    /// Its name in the registry and the logs: the file's name.
    fn name(&self) -> String {
        self.path
            .file_name()
            .map_or_else(|| self.path.display().to_string(), |n| n.to_string_lossy().into_owned())
    }
}

/// A model kind's slot in the registry.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Role {
    Chat,
    Embedding,
    Voice,
    Rerank,
}

impl Role {
    /// How many roles there are (the last one's index, plus one): the size of everything kept per role.
    const COUNT: usize = Role::Rerank as usize + 1;

    fn of(kind: Kind) -> Option<Self> {
        match kind {
            Kind::Chat => Some(Role::Chat),
            Kind::Embedding => Some(Role::Embedding),
            Kind::Voice => Some(Role::Voice),
            Kind::Reranker => Some(Role::Rerank),
            Kind::Speech => None,
        }
    }
}

/// A loaded model's handle in the shim.
#[derive(Clone, Copy)]
enum Handle {
    Chat(*mut sys::LlamaChat),
    Embedding(*mut sys::LlamaEmbedder),
    Voice(*mut sys::LlamaVoice),
    Rerank(*mut sys::LlamaEmbedder),
}

/// One loaded model: which file, the context size asked for (loaded at it or fitted below it), when it was last used.
struct Slot {
    model: String,
    path: PathBuf,
    context: c_int,
    engine: Arc<Engine>,
    used: Instant,
    /// The embedder's vision projector is attached (loaded on the first picture, freed with the model).
    sees_pictures: bool,
}

/// A model open in the shim, closed when the registry and every running job have let go of it.
struct Engine(Handle);

// SAFETY: a handle is used by one job at a time (its role's queue, inside a GPU turn); the shim's calls aren't tied to a
// thread.
unsafe impl Send for Engine {}
// SAFETY: as above.
unsafe impl Sync for Engine {}

impl Drop for Engine {
    fn drop(&mut self) {
        // SAFETY: each handle came from its open call and is closed once, here.
        unsafe {
            match self.0 {
                Handle::Chat(h) => sys::llama_shim_chat_close(h),
                Handle::Embedding(h) | Handle::Rerank(h) => sys::llama_shim_embed_close(h),
                Handle::Voice(h) => sys::llama_shim_voice_close(h),
            }
        }
    }
}

type Loaded = HashMap<Role, Slot>;

struct Inner {
    paths: Arc<Paths>,
    events: Events,
    /// What is loaded, one slot per role.
    loaded: Mutex<Loaded>,
    /// Bumped by every use of a role, so an idle deadline only unloads if nothing used it since.
    uses: [AtomicU64; Role::COUNT],
    /// One job at a time per role: a second (a search query behind indexing) waits here, outside the GPU queue.
    jobs: [Mutex<()>; Role::COUNT],
}

/// The in-process engine. Cheap to clone; every clone shares the one registry.
#[derive(Clone)]
pub struct LocalEngine {
    inner: Arc<Inner>,
}

impl std::fmt::Debug for LocalEngine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LocalEngine").finish_non_exhaustive()
    }
}

thread_local! {
    /// The priority of the GPU turn running on this thread, for the shim's checkpoints.
    static TURN: Cell<Priority> = const { Cell::new(Priority::Interactive) };
}

/// The shim's checkpoint (after each token, batch or frame): more urgent waiting work runs now.
extern "C" fn checkpoint() {
    gpu::step_aside(TURN.with(Cell::get));
}

/// The engine and the extra work memory pressure runs, set once by `watch_memory_pressure`.
static PRESSURE: OnceLock<(LocalEngine, Box<dyn Fn() + Send + Sync>)> = OnceLock::new();

/// Once at launch: the system's memory-pressure signal (Mac, iPhone, iPad) frees every idle model `engine` holds, then
/// runs `also` (speech-to-text's release).
pub(crate) fn watch_memory_pressure(engine: LocalEngine, also: Box<dyn Fn() + Send + Sync>) {
    if PRESSURE.set((engine, also)).is_ok() {
        // SAFETY: a plain `extern "C"` function that lives for the whole program.
        unsafe { sys::llama_shim_watch_pressure(on_pressure) }
    }
}

extern "C" fn on_pressure(level: c_int) {
    std::thread::spawn(move || {
        let Some((engine, also)) = PRESSURE.get() else { return };
        engine.free_all_models(&format!("memory pressure (level {level})"));
        also();
    });
}

/// Runs `work` in a GPU turn at `priority`, the shim's checkpoints stepping aside at that priority.
fn run_in_gpu_turn<T>(priority: Priority, work: impl FnOnce() -> T) -> T {
    gpu::run_in_turn(priority, || {
        TURN.with(|turn| turn.set(priority));
        work()
    })
}

/// Stops a chat reply started by `stream_chat` with this `stream_id`, running or still waiting for its turn.
pub fn cancel_chat(stream_id: u64) {
    // SAFETY: a plain value; an id that never runs is ignored.
    unsafe { sys::llama_shim_cancel(stream_id) }
}

impl LocalEngine {
    /// The engine over the models in `paths`' model directory; connects the shim's checkpoint to the GPU queue once.
    pub fn new(paths: Arc<Paths>, events: Events) -> Self {
        // Before any model loads: llama.cpp's and ggml's logs go to tracing, not stderr.
        super::native_log::install_native_logging();
        static CONNECT: Once = Once::new();
        // SAFETY: a plain `extern "C"` function that lives for the whole program.
        CONNECT.call_once(|| unsafe { sys::llama_shim_set_checkpoint(checkpoint) });
        Self {
            inner: Arc::new(Inner {
                paths,
                events,
                loaded: Mutex::default(),
                uses: Default::default(),
                jobs: Default::default(),
            }),
        }
    }

    /// Streams a chat reply from the downloaded chat `model` at `context_tokens` (8,192 when None). `request` is the
    /// shim's JSON request (OpenAI-style `messages`, `tools`, `json_schema`, sampling, `max_tokens`, `stream_id`); each
    /// shim event (`{"type":"text",…}`, `{"type":"tool-call",…}`) reaches `on_event` as it comes. Resolves with the
    /// shim's summary (`promptTokens`, `completionTokens`, `cancelled`, `thinkingCapped`) once the reply ends or
    /// `cancel_chat` stops it.
    pub async fn stream_chat(
        &self,
        model: &ModelId,
        context_tokens: Option<u32>,
        request: String,
        mut on_event: impl FnMut(Value) + Send + 'static,
    ) -> Result<Value> {
        let engine = self.clone();
        let model = model.clone();
        tokio::task::spawn_blocking(move || engine.run_chat(&model, context_tokens, &request, &mut on_event)).await?
    }

    /// `stream_chat` on the calling thread (blocking).
    pub fn run_chat(
        &self,
        model: &ModelId,
        context_tokens: Option<u32>,
        request: &str,
        on_event: &mut dyn FnMut(Value),
    ) -> Result<Value> {
        let path = self.get_model_file(model.as_str(), Kind::Chat)?;
        self.run_chat_at(model.as_str(), &path, context_tokens, request, on_event)
    }

    /// `stream_chat` on a chat model named by its file, not by the catalog: a GGUF anywhere on disk (one in the Hugging
    /// Face cache, of any revision). It shares the chat slot with the catalog's models; no load events are sent for it.
    pub async fn stream_chat_from_file(
        &self,
        file: ModelFile,
        context_tokens: Option<u32>,
        request: String,
        mut on_event: impl FnMut(Value) + Send + 'static,
    ) -> Result<Value> {
        let engine = self.clone();
        tokio::task::spawn_blocking(move || engine.run_chat_from_file(&file, context_tokens, &request, &mut on_event))
            .await?
    }

    /// `stream_chat_from_file` on the calling thread (blocking). `NotFound` when the file isn't there.
    pub fn run_chat_from_file(
        &self,
        file: &ModelFile,
        context_tokens: Option<u32>,
        request: &str,
        on_event: &mut dyn FnMut(Value),
    ) -> Result<Value> {
        if file.kind != Kind::Chat {
            return Err(Error::InvalidInput(format!(
                "{} is a {:?} model; only chat models load from a file",
                file.name(),
                file.kind
            )));
        }
        if !file.path.is_file() {
            return Err(Error::NotFound(format!("no model file at {}", file.path.display())));
        }
        self.run_chat_at(&file.name(), &file.path, context_tokens, request, on_event)
    }

    /// A chat reply from the model file at `path` (`model` names it in the registry and the logs).
    fn run_chat_at(
        &self,
        model: &str,
        path: &Path,
        context_tokens: Option<u32>,
        request: &str,
        on_event: &mut dyn FnMut(Value),
    ) -> Result<Value> {
        let context = context_tokens.map_or(CHAT_CONTEXT, |n| c_int::try_from(n).unwrap_or(c_int::MAX));
        let body = CString::new(request).map_err(|e| Error::InvalidInput(e.to_string()))?;
        let result = self.run_model(
            Role::Chat,
            Priority::Interactive,
            |loaded| self.open_model(loaded, Role::Chat, model, path, context),
            |handle| {
                let Handle::Chat(chat) = handle else {
                    return Err(Error::Internal("the chat slot holds another model".into()));
                };
                let mut sink: &mut dyn FnMut(Value) = on_event;
                let user = &mut sink as *mut &mut dyn FnMut(Value) as *mut c_void;
                // SAFETY: the shim calls `forward_event` with `user` only during this call, on this thread, while `sink`
                // is alive; the returned string is ours to free.
                take_reply(unsafe { sys::llama_shim_chat_reply(chat, body.as_ptr(), forward_event, user) })
            },
        );
        log_memory("chat reply");
        self.rearm_idle(Role::Chat);
        result.map(|mut reply| {
            reply.as_object_mut().map(|o| o.remove("ok"));
            reply
        })
    }

    /// Unit-length vectors for `texts` from search's embedding model, in order, in a GPU turn at `priority` (a query
    /// someone waits for is Interactive, indexing Background); blocking, so never on the async runtime's threads.
    /// `NotFound` until the model is downloaded.
    pub fn embed_texts(&self, texts: &[String], priority: Priority) -> Result<Vec<Vec<f32>>> {
        let model = catalog::find_search_embedder()?;
        let path = storage::get_installed_path(&self.inner.paths, model, model.main_file())?;
        let count = texts.len();
        let texts = CString::new(json!(texts).to_string()).map_err(|e| Error::InvalidInput(e.to_string()))?;
        let reply = self.run_model(
            Role::Embedding,
            priority,
            |loaded| self.open_model(loaded, Role::Embedding, model.id, &path, EMBED_CONTEXT),
            |handle| {
                let Handle::Embedding(embedder) = handle else {
                    return Err(Error::Internal("the embedding slot holds another model".into()));
                };
                // SAFETY: `texts` outlives the call; the returned string is ours to free.
                take_reply(unsafe { sys::llama_shim_embed(embedder, texts.as_ptr()) })
            },
        );
        log_memory(&format!("embedded {count}"));
        self.rearm_idle(Role::Embedding);
        serde_json::from_value(reply?["vectors"].take()).map_err(|e| Error::Internal(e.to_string()))
    }

    /// One picture's unit vector in the texts' space, in a GPU turn of its own; the projector attaches on the first picture.
    pub fn embed_picture(&self, bytes: &[u8], priority: Priority) -> Result<Vec<f32>> {
        let model = catalog::find_search_embedder()?;
        let path = storage::get_installed_path(&self.inner.paths, model, model.main_file())?;
        let projector = model
            .projector_file()
            .ok_or_else(|| Error::Unavailable("search's model reads no pictures".into()))?;
        let projector_path = to_c_path(&storage::get_installed_path(&self.inner.paths, model, projector)?)?;
        let reply = self.run_model(
            Role::Embedding,
            priority,
            |loaded| {
                let engine = self.open_model(loaded, Role::Embedding, model.id, &path, EMBED_CONTEXT)?;
                if loaded.get(&Role::Embedding).is_some_and(|s| !s.sees_pictures) {
                    make_room(loaded, Some(Role::Embedding), model.id, projector.bytes)?;
                    let Handle::Embedding(embedder) = engine.0 else {
                        return Err(Error::Internal("the embedding slot holds another model".into()));
                    };
                    // SAFETY: a live handle and a C string that outlives the call; the reply is ours to free.
                    // A projector that can't load pauses pictures (Unavailable) rather than failing each file.
                    take_reply(unsafe {
                        sys::llama_shim_embed_attach_projector(embedder, projector_path.as_ptr(), PICTURE_TOKENS)
                    })
                    .map_err(|e| Error::Unavailable(e.to_string()))?;
                    if let Some(slot) = loaded.get_mut(&Role::Embedding) {
                        slot.sees_pictures = true;
                    }
                    log_memory(&format!("{}: vision projector attached", model.id));
                }
                Ok(engine)
            },
            |handle| {
                let Handle::Embedding(embedder) = handle else {
                    return Err(Error::Internal("the embedding slot holds another model".into()));
                };
                // SAFETY: `bytes` outlives the call; the returned string is ours to free.
                take_reply(unsafe { sys::llama_shim_embed_picture(embedder, bytes.as_ptr(), bytes.len()) })
            },
        );
        self.rearm_idle(Role::Embedding);
        serde_json::from_value(reply?["vector"].take()).map_err(|e| Error::Internal(e.to_string()))
    }

    /// How well each of `passages` answers `query` (0–1, in their order), by search's reranking model.
    pub fn rerank_texts(&self, query: &str, passages: &[String], priority: Priority) -> Result<Vec<f64>> {
        let model = catalog::find_search_reranker()?;
        let path = storage::get_installed_path(&self.inner.paths, model, model.main_file())?;
        let count = passages.len();
        let query = CString::new(query).map_err(|e| Error::InvalidInput(e.to_string()))?;
        let passages = CString::new(json!(passages).to_string()).map_err(|e| Error::InvalidInput(e.to_string()))?;
        let reply = self.run_model(
            Role::Rerank,
            priority,
            |loaded| self.open_model(loaded, Role::Rerank, model.id, &path, RERANK_CONTEXT),
            |handle| {
                let Handle::Rerank(reranker) = handle else {
                    return Err(Error::Internal("the reranking slot holds another model".into()));
                };
                // SAFETY: `query` and `passages` outlive the call; the returned string is ours to free.
                take_reply(unsafe { sys::llama_shim_rerank(reranker, query.as_ptr(), passages.as_ptr()) })
            },
        );
        log_memory(&format!("reranked {count}"));
        self.rearm_idle(Role::Rerank);
        serde_json::from_value(reply?["scores"].take()).map_err(|e| Error::Internal(e.to_string()))
    }

    /// One sentence spoken by the voice model `id` (its model file and audio projector), as WAV bytes (runs on the
    /// caller's thread). Decoding the WAV is `speech`'s.
    pub fn speak_text(
        &self,
        id: &str,
        path: &Path,
        projector: &Path,
        text: &str,
        voice: Option<&str>,
    ) -> Result<Vec<u8>> {
        let text = CString::new(text).map_err(|e| Error::InvalidInput(e.to_string()))?;
        let voice = voice
            .map(CString::new)
            .transpose()
            .map_err(|e| Error::InvalidInput(e.to_string()))?;
        let wav = self.run_model(
            Role::Voice,
            Priority::Interactive,
            |loaded| self.open_voice(loaded, id, path, projector),
            |handle| {
                let Handle::Voice(handle) = handle else {
                    return Err(Error::Internal("the voice slot holds another model".into()));
                };
                speak_wav(handle, &text, voice.as_deref())
            },
        )?;
        log_memory("spoke");
        Ok(wav)
    }

    /// Frees the model of `kind` now (its files are about to be deleted).
    pub fn unload_model(&self, kind: Kind) {
        if let Some(role) = Role::of(kind) {
            self.free_model(role);
        }
    }

    /// Marks `kind`'s model as just used, so it stays loaded until it idles.
    pub fn touch_model(&self, kind: Kind) {
        if let Some(role) = Role::of(kind) {
            self.rearm_idle(role);
        }
    }

    /// Frees every loaded model in a GPU turn of its own (none mid-job; a running one closes when its job ends): memory
    /// pressure, or the app leaving the screen. Blocking.
    pub fn free_all_models(&self, why: &str) {
        let freed = gpu::run_in_turn(Priority::Interactive, || {
            std::mem::take(&mut *self.inner.loaded.lock()).len()
        });
        log_memory(&format!("{why}: freed {freed} model(s)"));
    }

    /// Room for a speech model about to load (`need`: its footprint as measured on an earlier load; 0 the first time):
    /// the least recently used model here is evicted until it fits, else the load is refused.
    pub fn make_room_for_speech(&self, model: &str, need: u64) -> Result<()> {
        make_room(&mut self.inner.loaded.lock(), None, model, need)
    }

    /// Runs `work` on `role`'s model (picked or loaded by `open` under the registry's lock, which is let go before
    /// `work`): one job per role, in a GPU turn at `priority`.
    fn run_model<T>(
        &self,
        role: Role,
        priority: Priority,
        open: impl FnOnce(&mut Loaded) -> Result<Arc<Engine>>,
        work: impl FnOnce(Handle) -> Result<T>,
    ) -> Result<T> {
        let _queue = self.inner.jobs[role as usize].lock();
        run_in_gpu_turn(priority, || {
            let engine = open(&mut self.inner.loaded.lock())?;
            work(engine.0)
        })
    }

    /// The slot of `role` holding `path` at `context` tokens, loading it (after making room, a chat fitted down if it
    /// must be) when it isn't already.
    fn open_model(
        &self,
        loaded: &mut Loaded,
        role: Role,
        model: &str,
        path: &Path,
        context: c_int,
    ) -> Result<Arc<Engine>> {
        let fresh = loaded
            .get(&role)
            .is_some_and(|s| s.path == path && s.context == context);
        if !fresh {
            loaded.remove(&role);
            let fitted = fit_context(loaded, role, model, path, context)?;
            let handle = self.load_model(model, || open_handle(role, path, fitted))?;
            loaded.insert(
                role,
                Slot {
                    model: model.to_string(),
                    path: path.to_path_buf(),
                    context,
                    engine: Arc::new(Engine(handle)),
                    used: Instant::now(),
                    sees_pictures: false,
                },
            );
        }
        let slot = loaded
            .get_mut(&role)
            .ok_or_else(|| Error::NotFound(format!("the model {model} isn't loaded")))?;
        slot.used = Instant::now();
        Ok(Arc::clone(&slot.engine))
    }

    /// The voice slot for `path`, loading it with its projector when it isn't already.
    fn open_voice(&self, loaded: &mut Loaded, model: &str, path: &Path, projector: &Path) -> Result<Arc<Engine>> {
        if loaded.get(&Role::Voice).is_none_or(|s| s.path != path) {
            loaded.remove(&Role::Voice);
            make_room(
                loaded,
                Some(Role::Voice),
                model,
                measure_model(Role::Voice, path, 0, Some(projector))?,
            )?;
            let handle = self.load_model(model, || open_voice_handle(path, projector))?;
            loaded.insert(
                Role::Voice,
                Slot {
                    model: model.to_string(),
                    path: path.to_path_buf(),
                    context: 0,
                    engine: Arc::new(Engine(handle)),
                    used: Instant::now(),
                    sees_pictures: false,
                },
            );
        }
        let slot = loaded
            .get_mut(&Role::Voice)
            .ok_or_else(|| Error::NotFound(format!("the model {model} isn't loaded")))?;
        slot.used = Instant::now();
        Ok(Arc::clone(&slot.engine))
    }

    /// Loads with `open`, reporting the start and its outcome, and logs the footprint it added (beside llama.cpp's
    /// measurement).
    fn load_model(&self, model: &str, open: impl FnOnce() -> Result<Handle>) -> Result<Handle> {
        self.report_load(model, None);
        let before = read_memory_figure("footprint");
        let opened = open();
        self.report_load(model, Some(opened.is_ok()));
        if opened.is_ok() {
            log_memory(&format!(
                "loaded {model} (+{} MB)",
                read_memory_figure("footprint").saturating_sub(before) >> 20
            ));
        }
        opened
    }

    /// Reports a load's start (`None`) or outcome (loaded or not) for a catalog model (the folder name is the catalog id).
    fn report_load(&self, model: &str, loaded: Option<bool>) {
        let Ok(entry) = catalog::find_model(model) else { return };
        let model_id = entry.id.to_string();
        self.inner.events.send_event(match loaded {
            None => Event::ModelLoadStarted { model_id },
            Some(loaded) => Event::ModelLoadChanged { model_id, loaded },
        });
    }

    /// Frees `role`'s model in a GPU turn of its own, so never while a reply, embedding or voice is using it.
    fn free_model(&self, role: Role) {
        let freed = run_in_gpu_turn(Priority::Interactive, || {
            self.inner.loaded.lock().remove(&role).map(|s| s.model.clone())
        });
        if let Some(model) = freed {
            log_memory(&format!("unloaded {model}"));
        }
    }

    /// Arms the role's idle deadline (Settings' idle time): unloads then unless used again first; none when kept until
    /// quit.
    fn rearm_idle(&self, role: Role) {
        let generation = self.inner.uses[role as usize].fetch_add(1, Ordering::SeqCst) + 1;
        let Some(idle) = super::idle_after() else { return };
        let engine = self.clone();
        let unload_if_idle = move || {
            if engine.inner.uses[role as usize].load(Ordering::SeqCst) == generation {
                engine.free_model(role);
            }
        };
        match tokio::runtime::Handle::try_current() {
            Ok(runtime) => {
                runtime.spawn(async move {
                    tokio::time::sleep(idle).await;
                    let _ = tokio::task::spawn_blocking(unload_if_idle).await;
                });
            }
            // Called off any runtime: a thread of its own waits instead.
            Err(_) => {
                std::thread::spawn(move || {
                    std::thread::sleep(idle);
                    unload_if_idle();
                });
            }
        }
    }

    /// The file a model's engine loads: the catalog's first file, once the model is downloaded.
    fn get_model_file(&self, id: &str, kind: Kind) -> Result<PathBuf> {
        let model = catalog::find_model_of_kind(id, kind)?;
        storage::get_installed_path(&self.inner.paths, model, model.main_file())
    }
}

/// The context `model` loads at: `context`, else halved down to `MIN_CHAT_CONTEXT` (chat only) until llama.cpp's
/// measured cost fits after making room.
fn fit_context(loaded: &mut Loaded, role: Role, model: &str, path: &Path, context: c_int) -> Result<c_int> {
    let mut tokens = context;
    loop {
        let fits = make_room(loaded, Some(role), model, measure_model(role, path, tokens, None)?);
        let smaller = tokens / 2;
        match fits {
            Ok(()) => {
                if tokens != context {
                    log_memory(&format!("{model}: context fitted to {tokens} of {context} tokens"));
                }
                return Ok(tokens);
            }
            Err(error) if role != Role::Chat || smaller < MIN_CHAT_CONTEXT => return Err(error),
            Err(_) => tokens = smaller,
        }
    }
}

/// What opening `path` in `role`'s settings at `context` tokens adds to the app's memory: llama.cpp's own dry run (KV
/// cache and compute buffers; mapped weights don't count), plus a voice's projector, which is read into memory.
fn measure_model(role: Role, path: &Path, context: c_int, projector: Option<&Path>) -> Result<u64> {
    let path = to_c_path(path)?;
    let projector = projector.map(to_c_path).transpose()?;
    let projector_ptr = projector.as_ref().map_or(std::ptr::null(), |p| p.as_ptr());
    // SAFETY: valid C strings (or null) for the call; the returned string is ours to free.
    let measured =
        take_reply(unsafe { sys::llama_shim_measure(role as c_int, path.as_ptr(), context, projector_ptr) })?;
    measured["bytes"]
        .as_u64()
        .ok_or_else(|| Error::Internal("llama.cpp measured no memory".into()))
}

/// Frees the least recently used models (other than `keep`'s) until `need` bytes and `HEADROOM` fit in the memory the
/// app may still use; refuses when even then they don't. Unknown available memory (0) lets the load go ahead.
fn make_room(loaded: &mut Loaded, keep: Option<Role>, model: &str, need: u64) -> Result<()> {
    let need = need + HEADROOM;
    loop {
        let available = read_memory_figure("available");
        if available == 0 || available >= need {
            return Ok(());
        }
        let Some(oldest) = loaded
            .iter()
            .filter(|(r, _)| Some(**r) != keep)
            .min_by_key(|(_, s)| s.used)
            .map(|(r, _)| *r)
        else {
            log_memory(&format!("refused {model}: needs {} MB", need >> 20));
            return Err(Error::Unavailable(
                "There isn't enough free memory to load this model right now.".into(),
            ));
        };
        let evicted = loaded.remove(&oldest).map(|s| s.model.clone()).unwrap_or_default();
        log_memory(&format!("evicted {evicted} to make room for {model}"));
    }
}

fn open_handle(role: Role, path: &Path, context: c_int) -> Result<Handle> {
    let path = to_c_path(path)?;
    let mut error = std::ptr::null_mut();
    // SAFETY: valid C strings; a null handle comes with an error string we free.
    let handle = unsafe {
        match role {
            Role::Embedding => Handle::Embedding(sys::llama_shim_embed_open(path.as_ptr(), context, &mut error)),
            Role::Rerank => Handle::Rerank(sys::llama_shim_rerank_open(path.as_ptr(), context, &mut error)),
            _ => Handle::Chat(sys::llama_shim_chat_open(path.as_ptr(), context, &mut error)),
        }
    };
    let null = match handle {
        Handle::Chat(h) => h.is_null(),
        Handle::Embedding(h) | Handle::Rerank(h) => h.is_null(),
        Handle::Voice(h) => h.is_null(),
    };
    if null {
        return Err(Error::Internal(take_error(error)));
    }
    Ok(handle)
}

fn open_voice_handle(path: &Path, projector: &Path) -> Result<Handle> {
    let (path, projector) = (to_c_path(path)?, to_c_path(projector)?);
    let mut error = std::ptr::null_mut();
    // SAFETY: valid C strings; a null handle comes with an error string we free.
    let voice = unsafe { sys::llama_shim_voice_open(path.as_ptr(), projector.as_ptr(), &mut error) };
    if voice.is_null() {
        return Err(Error::Internal(take_error(error)));
    }
    Ok(Handle::Voice(voice))
}

fn speak_wav(voice: *mut sys::LlamaVoice, text: &CStr, name: Option<&CStr>) -> Result<Vec<u8>> {
    let (mut wav, mut len, mut error) = (std::ptr::null_mut(), 0usize, std::ptr::null_mut());
    let name = name.map_or(std::ptr::null(), CStr::as_ptr);
    // SAFETY: valid pointers for the call; the WAV bytes are copied, then freed by the shim.
    let status = unsafe {
        sys::llama_shim_speak(
            voice,
            text.as_ptr(),
            name,
            std::ptr::null(),
            &mut wav,
            &mut len,
            &mut error,
        )
    };
    if status != 0 {
        return Err(Error::Internal(take_error(error)));
    }
    // SAFETY: the shim returned `len` valid bytes at `wav`.
    let bytes = unsafe { std::slice::from_raw_parts(wav, len) }.to_vec();
    // SAFETY: allocated by the shim, freed once.
    unsafe { sys::llama_shim_free_bytes(wav) };
    Ok(bytes)
}

/// Passes one shim event to the callback `run_chat` passed as `user`.
extern "C" fn forward_event(user: *mut c_void, event: *const c_char) {
    // SAFETY: `user` is the `&mut dyn FnMut(Value)` `run_chat` passed, alive for the whole call and used only from the
    // calling thread; `event` is valid for this call.
    let (callback, event) = unsafe { (&mut *(user as *mut &mut dyn FnMut(Value)), CStr::from_ptr(event)) };
    if let Ok(value) = serde_json::from_slice::<Value>(event.to_bytes()) {
        callback(value);
    }
}

/// An error string the shim allocated, read and freed.
fn take_error(error: *mut c_char) -> String {
    if error.is_null() {
        return "llama.cpp failed".into();
    }
    // SAFETY: the shim allocated it; freed once, here.
    let text = unsafe { CStr::from_ptr(error) }.to_string_lossy().into_owned();
    // SAFETY: as above.
    unsafe { sys::llama_shim_free_string(error) };
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    #[test]
    fn a_model_file_must_be_a_chat_model_that_is_there() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Arc::new(Paths {
            app_data: dir.path().to_path_buf(),
            database: dir.path().join("db.sqlite"),
            resources: dir.path().join("resources"),
            logs: dir.path().join("logs"),
            downloads: dir.path().join("downloads"),
            llama_server: None,
        });
        let engine = LocalEngine::new(paths, Events::new());
        let mut ignore = |_: Value| {};
        let missing = ModelFile::chat(dir.path().join("missing.gguf"));
        assert!(matches!(
            engine.run_chat_from_file(&missing, None, "{}", &mut ignore),
            Err(Error::NotFound(_))
        ));
        let voice = ModelFile {
            kind: Kind::Voice,
            ..missing
        };
        assert!(matches!(
            engine.run_chat_from_file(&voice, None, "{}", &mut ignore),
            Err(Error::InvalidInput(_))
        ));
    }

    /// Gemma 4 E4B from the Hugging Face cache, named by its file (another revision than the catalog's), answers a chat
    /// through the engine's registry.
    #[test]
    #[ignore = "needs a downloaded model"]
    fn a_chat_model_named_by_its_file_replies() {
        let home = std::env::var("HOME").unwrap();
        let file = ModelFile::chat(Path::new(&home).join(GEMMA_SNAPSHOT).join("gemma-4-E4B-it-Q4_0.gguf"));
        let dir = tempfile::tempdir().unwrap();
        let paths = Arc::new(Paths {
            app_data: dir.path().to_path_buf(),
            database: dir.path().join("db.sqlite"),
            resources: dir.path().join("resources"),
            logs: dir.path().join("logs"),
            downloads: dir.path().join("downloads"),
            llama_server: None,
        });
        let engine = LocalEngine::new(paths, Events::new());
        let request = json!({
            "stream_id": 2, "max_tokens": 32,
            "messages": [{"role": "user", "content": "Say hello in one word."}],
        })
        .to_string();
        let mut text = String::new();
        let summary = engine
            .run_chat_from_file(&file, Some(4096), &request, &mut |event: Value| {
                if let Some(piece) = event["text"].as_str() {
                    text.push_str(piece);
                }
            })
            .unwrap();
        assert!(!text.trim().is_empty());
        assert!(summary["completionTokens"].as_u64().unwrap() > 0);
    }

    /// The model ADR 0010's manual check loads: Gemma 4 E4B in the Hugging Face cache.
    const GEMMA_SNAPSHOT: &str = ".cache/huggingface/hub/models--ggml-org--gemma-4-E4B-it-GGUF/snapshots/27cd6836f8e2a6e5e6b57ea0e77fa72490706985";

    /// Gemma 4 E4B, loaded in this process through the shim (as on the Mac), answers a short chat; its events stream
    /// through the callback and the GPU queue's checkpoint runs per token.
    #[test]
    #[ignore = "needs a downloaded model"]
    fn a_chat_model_replies_in_process() {
        static CHECKPOINTS: AtomicUsize = AtomicUsize::new(0);
        extern "C" fn count() {
            CHECKPOINTS.fetch_add(1, Ordering::Relaxed);
        }
        let home = std::env::var("HOME").unwrap();
        let path = to_c_path(&Path::new(&home).join(GEMMA_SNAPSHOT).join("gemma-4-E4B-it-Q4_0.gguf")).unwrap();
        let mut error = std::ptr::null_mut();
        // SAFETY: valid C strings; the handle is closed below.
        let chat = unsafe { sys::llama_shim_chat_open(path.as_ptr(), 4096, &mut error) };
        assert!(!chat.is_null(), "open failed: {}", take_error(error));
        // SAFETY: a plain function for the whole program.
        unsafe { sys::llama_shim_set_checkpoint(count) };
        let body = CString::new(
            json!({
                "stream_id": 1, "max_tokens": 64,
                "messages": [{"role": "user", "content": "Reply with one short sentence: what colour is the sky on a clear day?"}],
            })
            .to_string(),
        )
        .unwrap();
        let mut text = String::new();
        let mut on_event = |event: Value| {
            if let Some(piece) = event["text"].as_str() {
                text.push_str(piece);
            }
        };
        let mut sink: &mut dyn FnMut(Value) = &mut on_event;
        let user = &mut sink as *mut &mut dyn FnMut(Value) as *mut c_void;
        let started = Instant::now();
        // SAFETY: `sink` outlives the call; the result string is freed by `take_reply`.
        let summary = take_reply(unsafe { sys::llama_shim_chat_reply(chat, body.as_ptr(), forward_event, user) });
        // SAFETY: opened above, closed once.
        unsafe { sys::llama_shim_chat_close(chat) };
        let summary = summary.unwrap();
        println!(
            "REPLY in {:.1}s: {text:?} | {summary} | checkpoints {}",
            started.elapsed().as_secs_f32(),
            CHECKPOINTS.load(Ordering::Relaxed)
        );
        assert!(!text.trim().is_empty());
        assert!(summary["completionTokens"].as_u64().unwrap() > 0);
    }

    /// The live-notes request through the llama shim's chat loop, five times: valid JSON each time, and a GPU-queue
    /// checkpoint per token. `LLAMA_GGUF` is a chat model file, `LIVE_NOTES_REQUEST` the request (`system`, `user`,
    /// `schema` as text).
    #[test]
    #[ignore = "needs a downloaded model"]
    fn live_notes_request_through_llama() {
        static CHECKPOINTS: AtomicUsize = AtomicUsize::new(0);
        extern "C" fn count() {
            CHECKPOINTS.fetch_add(1, Ordering::Relaxed);
        }
        extern "C" fn collect(user: *mut c_void, event: *const c_char) {
            // SAFETY: `user` is the test's Mutex<String>; `event` is valid for this call.
            let (text, event) = unsafe { (&*(user as *const Mutex<String>), CStr::from_ptr(event)) };
            let event: Value = serde_json::from_slice(event.to_bytes()).unwrap();
            if let Some(piece) = event["text"].as_str() {
                text.lock().push_str(piece);
            }
        }
        let path = CString::new(std::env::var("LLAMA_GGUF").unwrap()).unwrap();
        let req: Value =
            serde_json::from_str(&std::fs::read_to_string(std::env::var("LIVE_NOTES_REQUEST").unwrap()).unwrap())
                .unwrap();
        let schema: Value = serde_json::from_str(req["schema"].as_str().unwrap()).unwrap();
        let mut error = std::ptr::null_mut();
        // SAFETY: valid C strings; the handle is closed below.
        let chat = unsafe { sys::llama_shim_chat_open(path.as_ptr(), 8192, &mut error) };
        assert!(!chat.is_null(), "open failed");
        // SAFETY: a plain function for the whole program.
        unsafe { sys::llama_shim_set_checkpoint(count) };
        let mut valid = 0;
        for run in 1..=5u64 {
            let body = json!({
                "stream_id": run, "max_tokens": 1500, "json_schema": schema,
                "messages": [{"role": "system", "content": req["system"]}, {"role": "user", "content": req["user"]}],
            });
            let body = CString::new(body.to_string()).unwrap();
            let text = Mutex::new(String::new());
            CHECKPOINTS.store(0, Ordering::Relaxed);
            let started = Instant::now();
            // SAFETY: `text` outlives the call; the result string is freed below.
            let result =
                unsafe { sys::llama_shim_chat_reply(chat, body.as_ptr(), collect, &text as *const _ as *mut c_void) };
            // SAFETY: the shim's string, read then freed once.
            let summary = unsafe { CStr::from_ptr(result) }.to_string_lossy().into_owned();
            // SAFETY: as above.
            unsafe { sys::llama_shim_free_string(result) };
            let text = text.into_inner();
            let parsed: Option<Value> = serde_json::from_str(&text).ok();
            let shape = parsed.as_ref().map_or("NOT JSON".to_string(), |p| {
                format!(
                    "VALID points={} filled={}",
                    p["points"].as_array().map_or(0, Vec::len),
                    p["filled"].as_array().map_or(0, Vec::len)
                )
            });
            valid += usize::from(parsed.is_some());
            println!(
                "RUN {run}: {:.1}s | {summary} | checkpoints {} | {shape}",
                started.elapsed().as_secs_f32(),
                CHECKPOINTS.load(Ordering::Relaxed)
            );
            if run == 1 {
                println!(
                    "SAMPLE: {}",
                    text.chars().take(300).collect::<String>().replace('\n', " ")
                );
            }
        }
        // SAFETY: opened above, closed once.
        unsafe { sys::llama_shim_chat_close(chat) };
        assert_eq!(valid, 5);
    }

    /// The shim's text and picture vectors match llama-server's (`EMBED_REFERENCE`, `EMBED_GGUF`, `EMBED_MMPROJ`).
    #[test]
    #[ignore = "needs a downloaded model and a reference file"]
    fn embeddings_match_llama_servers() {
        let reference: Value =
            serde_json::from_str(&std::fs::read_to_string(std::env::var("EMBED_REFERENCE").unwrap()).unwrap()).unwrap();
        let path = CString::new(std::env::var("EMBED_GGUF").unwrap()).unwrap();
        let projector = CString::new(std::env::var("EMBED_MMPROJ").unwrap()).unwrap();
        let mut error = std::ptr::null_mut();
        // SAFETY: valid C strings; the handle is closed below.
        let embedder = unsafe { sys::llama_shim_embed_open(path.as_ptr(), EMBED_CONTEXT, &mut error) };
        assert!(!embedder.is_null(), "open failed");
        let texts = CString::new(json!([reference["text"]]).to_string()).unwrap();
        // SAFETY: valid C string; the result is freed by `take_reply`.
        let text = take_reply(unsafe { sys::llama_shim_embed(embedder, texts.as_ptr()) }).unwrap();
        // SAFETY: a live handle and a valid C string.
        take_reply(unsafe { sys::llama_shim_embed_attach_projector(embedder, projector.as_ptr(), PICTURE_TOKENS) })
            .unwrap();
        let bytes = std::fs::read(reference["picture"].as_str().unwrap()).unwrap();
        let started = Instant::now();
        // SAFETY: `bytes` outlives the call.
        let picture =
            take_reply(unsafe { sys::llama_shim_embed_picture(embedder, bytes.as_ptr(), bytes.len()) }).unwrap();
        let took = started.elapsed();
        // SAFETY: opened above, closed once.
        unsafe { sys::llama_shim_embed_close(embedder) };
        let cosine = |a: &Value, b: &Value| -> f32 {
            let (a, b): (Vec<f32>, Vec<f32>) = (
                serde_json::from_value(a.clone()).unwrap(),
                serde_json::from_value(b.clone()).unwrap(),
            );
            a.iter().zip(&b).map(|(x, y)| x * y).sum()
        };
        let text_match = cosine(&text["vectors"][0], &reference["text_vector"]);
        let picture_match = cosine(&picture["vector"], &reference["picture_vector"]);
        println!("EMBED: text {text_match:.4} · picture {picture_match:.4} in {took:.2?}");
        assert!(text_match > 0.999 && picture_match > 0.999);
    }

    /// One sentence through the llama shim's speech path: `VOICE_GGUF` and `VOICE_PROJECTOR` are a speech model and its
    /// projector, `VOICE_WAV` where to save the audio.
    #[test]
    #[ignore = "needs a downloaded model"]
    fn a_sentence_is_spoken_through_llama() {
        let path = CString::new(std::env::var("VOICE_GGUF").unwrap()).unwrap();
        let projector = CString::new(std::env::var("VOICE_PROJECTOR").unwrap()).unwrap();
        let mut error = std::ptr::null_mut();
        // SAFETY: valid C strings; the handle is closed below.
        let voice = unsafe { sys::llama_shim_voice_open(path.as_ptr(), projector.as_ptr(), &mut error) };
        assert!(!voice.is_null(), "open failed: {}", take_error(error));
        let text =
            CString::new("The quarterly review is on Friday morning, and Priya will send the notes by Thursday.")
                .unwrap();
        let started = Instant::now();
        let bytes = speak_wav(voice, &text, None).unwrap();
        // SAFETY: opened above, closed once.
        unsafe { sys::llama_shim_voice_close(voice) };
        std::fs::write(std::env::var("VOICE_WAV").unwrap(), &bytes).unwrap();
        println!(
            "VOICE: {} WAV bytes in {:.2}s",
            bytes.len(),
            started.elapsed().as_secs_f32()
        );
        // Decoding the WAV into samples is `speech`'s; a WAV header plus more than a header's worth of audio.
        assert!(bytes.starts_with(b"RIFF") && bytes.len() > 44);
    }
}
