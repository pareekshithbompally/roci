//! The native engines' logs (llama.cpp with ggml, and transcribe.cpp), which otherwise go straight to stderr, forwarded
//! into `tracing` under the targets `llama` and `transcribe`. One threshold applies to both: messages below the level
//! `LLAMA_LOG` names (`error`, `warn`, `info`, `debug`; default `warn`) are dropped here, so Metal pipeline compiles and
//! per-token grammar notes never show unless asked for.

use std::ffi::CStr;
use std::os::raw::{c_char, c_int, c_void};
use std::sync::Once;
use std::sync::atomic::{AtomicU8, Ordering};

use transcribe_cpp::sys::{transcribe_log_level, transcribe_log_set};

/// The environment variable that sets the threshold.
pub const LOG_LEVEL_VAR: &str = "LLAMA_LOG";

/// A native message's level, in order of severity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum NativeLevel {
    Debug = 1,
    Info = 2,
    Warn = 3,
    Error = 4,
}

impl NativeLevel {
    fn from_u8(value: u8) -> Self {
        match value {
            1 => NativeLevel::Debug,
            2 => NativeLevel::Info,
            4 => NativeLevel::Error,
            _ => NativeLevel::Warn,
        }
    }

    /// The threshold a `LLAMA_LOG` value names; `Warn` when unset or unknown.
    pub fn from_setting(value: Option<&str>) -> Self {
        match value.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
            Some("debug" | "trace") => NativeLevel::Debug,
            Some("info") => NativeLevel::Info,
            Some("error") => NativeLevel::Error,
            _ => NativeLevel::Warn,
        }
    }
}

/// What a raw level means: a level, a continuation of the previous message, or nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RawLevel {
    Level(NativeLevel),
    Continuation,
    None,
}

/// ggml's `ggml_log_level` (llama.cpp uses ggml's).
fn read_ggml_level(level: c_int) -> RawLevel {
    match level {
        1 => RawLevel::Level(NativeLevel::Debug),
        2 => RawLevel::Level(NativeLevel::Info),
        3 => RawLevel::Level(NativeLevel::Warn),
        4 => RawLevel::Level(NativeLevel::Error),
        5 => RawLevel::Continuation,
        _ => RawLevel::None,
    }
}

/// transcribe.cpp's `transcribe_log_level`, ordered differently from ggml's.
fn read_transcribe_level(level: transcribe_log_level) -> RawLevel {
    match level {
        transcribe_log_level::TRANSCRIBE_LOG_LEVEL_DEBUG => RawLevel::Level(NativeLevel::Debug),
        transcribe_log_level::TRANSCRIBE_LOG_LEVEL_INFO => RawLevel::Level(NativeLevel::Info),
        transcribe_log_level::TRANSCRIBE_LOG_LEVEL_WARN => RawLevel::Level(NativeLevel::Warn),
        transcribe_log_level::TRANSCRIBE_LOG_LEVEL_ERROR => RawLevel::Level(NativeLevel::Error),
        transcribe_log_level::TRANSCRIBE_LOG_LEVEL_CONT => RawLevel::Continuation,
        _ => RawLevel::None,
    }
}

/// Which library a message came from (its `tracing` target).
#[derive(Debug, Clone, Copy)]
enum Source {
    Llama,
    Transcribe,
}

type GgmlLogCallback = unsafe extern "C" fn(level: c_int, text: *const c_char, user_data: *mut c_void);

unsafe extern "C" {
    /// llama.cpp's sink; it also installs the callback as ggml's (`ggml_log_set`).
    fn llama_log_set(callback: Option<GgmlLogCallback>, user_data: *mut c_void);
}

/// The lowest level forwarded.
static THRESHOLD: AtomicU8 = AtomicU8::new(NativeLevel::Warn as u8);
/// The level of the last message, which a continuation takes.
static LAST_LEVEL: AtomicU8 = AtomicU8::new(NativeLevel::Info as u8);

/// Installs the callbacks, once per process, before any model loads (transcribe.cpp's contract). transcribe.cpp's goes
/// first because it also sets ggml's; llama.cpp's then takes ggml's over, so ggml's messages arrive as `llama`.
pub fn install_native_logging() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let threshold = NativeLevel::from_setting(std::env::var(LOG_LEVEL_VAR).ok().as_deref());
        THRESHOLD.store(threshold as u8, Ordering::Relaxed);
        // SAFETY: both callbacks match their C signatures and never unwind; installed once, at startup.
        unsafe {
            transcribe_log_set(Some(forward_transcribe_log), std::ptr::null_mut());
            llama_log_set(Some(forward_ggml_log), std::ptr::null_mut());
        }
    });
}

unsafe extern "C" fn forward_ggml_log(level: c_int, text: *const c_char, _user_data: *mut c_void) {
    forward_native_log(Source::Llama, read_ggml_level(level), text);
}

unsafe extern "C" fn forward_transcribe_log(level: transcribe_log_level, text: *const c_char, _user_data: *mut c_void) {
    forward_native_log(Source::Transcribe, read_transcribe_level(level), text);
}

/// One message: its level settled (a continuation takes the previous one's), filtered, and sent to `tracing`. A panic
/// must not unwind into C.
fn forward_native_log(source: Source, raw: RawLevel, text: *const c_char) {
    let _ = std::panic::catch_unwind(|| {
        let level = match raw {
            RawLevel::None => return,
            RawLevel::Continuation => NativeLevel::from_u8(LAST_LEVEL.load(Ordering::Relaxed)),
            RawLevel::Level(level) => {
                LAST_LEVEL.store(level as u8, Ordering::Relaxed);
                level
            }
        };
        if text.is_null() || level < NativeLevel::from_u8(THRESHOLD.load(Ordering::Relaxed)) {
            return;
        }
        // SAFETY: the library passes a NUL-terminated string valid for this call.
        let text = unsafe { CStr::from_ptr(text) }.to_string_lossy();
        let text = text.trim_end_matches('\n');
        if !text.is_empty() {
            send_to_tracing(source, level, text);
        }
    });
}

/// `tracing`'s targets must be literals, so each source and level is its own call.
fn send_to_tracing(source: Source, level: NativeLevel, text: &str) {
    match (source, level) {
        (Source::Llama, NativeLevel::Error) => tracing::error!(target: "llama", "{text}"),
        (Source::Llama, NativeLevel::Warn) => tracing::warn!(target: "llama", "{text}"),
        (Source::Llama, NativeLevel::Info) => tracing::info!(target: "llama", "{text}"),
        (Source::Llama, NativeLevel::Debug) => tracing::debug!(target: "llama", "{text}"),
        (Source::Transcribe, NativeLevel::Error) => tracing::error!(target: "transcribe", "{text}"),
        (Source::Transcribe, NativeLevel::Warn) => tracing::warn!(target: "transcribe", "{text}"),
        (Source::Transcribe, NativeLevel::Info) => tracing::info!(target: "transcribe", "{text}"),
        (Source::Transcribe, NativeLevel::Debug) => tracing::debug!(target: "transcribe", "{text}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_threshold_is_warn_unless_llama_log_says_otherwise() {
        assert_eq!(NativeLevel::from_setting(None), NativeLevel::Warn);
        assert_eq!(NativeLevel::from_setting(Some("debug")), NativeLevel::Debug);
        assert_eq!(NativeLevel::from_setting(Some("INFO")), NativeLevel::Info);
        assert_eq!(NativeLevel::from_setting(Some("nonsense")), NativeLevel::Warn);
    }

    #[test]
    fn both_libraries_levels_map_onto_one_order() {
        assert_eq!(read_ggml_level(1), RawLevel::Level(NativeLevel::Debug));
        assert_eq!(read_ggml_level(5), RawLevel::Continuation);
        assert_eq!(
            read_transcribe_level(transcribe_log_level::TRANSCRIBE_LOG_LEVEL_DEBUG),
            RawLevel::Level(NativeLevel::Debug)
        );
        assert_eq!(
            read_transcribe_level(transcribe_log_level::TRANSCRIBE_LOG_LEVEL_ERROR),
            RawLevel::Level(NativeLevel::Error)
        );
    }
}
