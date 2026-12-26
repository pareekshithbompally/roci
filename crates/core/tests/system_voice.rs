//! macOS's own voice speaks a sentence to its end; a test of its own, as its end comes on the app's main run loop.

#[cfg(target_os = "macos")]
fn main() {
    std::thread::spawn(|| {
        let spoken = std::panic::catch_unwind(speak_two_sentences);
        if let Ok(Err(error)) = &spoken {
            eprintln!("the system voice didn't speak: {error}");
        }
        std::process::exit(i32::from(!matches!(spoken, Ok(Ok(())))));
    });
    objc2_foundation::NSRunLoop::mainRunLoop().run();
}

#[cfg(not(target_os = "macos"))]
fn main() {}

// T1: the voice's end is never heard, so every sentence waits out its time and is only shown.
#[cfg(target_os = "macos")]
fn speak_two_sentences() -> roci_core::Result<()> {
    use roci_core::speech::{SYSTEM_VOICES, Speech, VoiceRunner, measure_wav_seconds};
    use std::sync::Arc;

    let paths = roci_core::Paths {
        app_data: "/nowhere".into(),
        database: "/nowhere/db".into(),
        resources: "/nowhere/resources".into(),
        logs: "/nowhere/logs".into(),
        downloads: "/nowhere/downloads".into(),
        llama_server: None,
    };
    let speech = Speech::new(
        Arc::new(paths),
        roci_core::events::Events::new(),
        VoiceRunner::Server,
        None,
    );
    let runtime = tokio::runtime::Runtime::new()?;
    let text = "The quarterly review is on Friday. Maya asked for one more day.";
    let file = runtime.block_on(speech.render_speech(text, SYSTEM_VOICES, None, None))?;
    assert!(
        measure_wav_seconds(&file.wav).is_some_and(|seconds| seconds > 1.0),
        "both sentences are heard"
    );
    let times: Vec<u64> = file.marks.iter().map(|mark| mark.at_ms).collect();
    assert!(
        times.is_sorted() && times.last() > Some(&0),
        "its words are timed: {times:?}"
    );
    println!("the system voice spoke two sentences to their end");
    Ok(())
}
