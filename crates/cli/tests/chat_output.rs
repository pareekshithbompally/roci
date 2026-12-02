//! `chat` prints the answer, and only the answer, on stdout: the native engines' logs and the backend's go to the log
//! file, tool calls to stderr. Runs the built binary against a local OpenAI-compatible server (no network).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::time::{SystemTime, UNIX_EPOCH};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

const ANSWER: &str = "Hello there, the answer is 42.";

/// One streamed chunk of the answer, as OpenAI-compatible servers send it.
fn make_chunk(delta: &str, finish: Option<&str>) -> String {
    let body = serde_json::json!({
        "id": "chatcmpl-1",
        "object": "chat.completion.chunk",
        "created": 0,
        "model": "fake",
        "choices": [{ "index": 0, "delta": { "content": delta }, "finish_reason": finish }],
    });
    format!("data: {body}\n\n")
}

/// The reply to one request: the streamed answer, or (for the title and follow-ups call) one JSON completion.
fn make_response(request: &str) -> String {
    if request.contains("\"stream\":true") {
        let words: Vec<&str> = ANSWER.split_inclusive(' ').collect();
        let mut body: String = words.iter().map(|w| make_chunk(w, None)).collect();
        body.push_str(&make_chunk("", Some("stop")));
        body.push_str("data: [DONE]\n\n");
        return format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
    }
    let extras = serde_json::json!({ "title": "Greeting", "suggestions": ["More", "Why 42?", "Thanks"] }).to_string();
    let body = serde_json::json!({
        "id": "chatcmpl-2",
        "object": "chat.completion",
        "created": 0,
        "model": "fake",
        "choices": [{ "index": 0, "message": { "role": "assistant", "content": extras }, "finish_reason": "stop" }],
        "usage": { "prompt_tokens": 1, "completion_tokens": 1, "total_tokens": 2 },
    })
    .to_string();
    format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

/// Reads one request whole (headers, then the body its Content-Length gives) and answers it.
async fn answer_request(mut stream: TcpStream) {
    let mut request = Vec::new();
    let mut buffer = [0u8; 8192];
    loop {
        let read = stream.read(&mut buffer).await.unwrap();
        if read == 0 {
            return;
        }
        request.extend_from_slice(&buffer[..read]);
        let text = String::from_utf8_lossy(&request);
        if let Some(end) = text.find("\r\n\r\n") {
            let length = text[..end]
                .lines()
                .find_map(|l| {
                    l.to_ascii_lowercase()
                        .strip_prefix("content-length:")
                        .map(|v| v.trim().to_string())
                })
                .and_then(|v| v.parse::<usize>().ok())
                .unwrap_or(0);
            if request.len() >= end + 4 + length {
                break;
            }
        }
    }
    let response = make_response(&String::from_utf8_lossy(&request));
    stream.write_all(response.as_bytes()).await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn chat_prints_only_the_answer_on_stdout() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        loop {
            let (stream, _) = listener.accept().await.unwrap();
            tokio::spawn(answer_request(stream));
        }
    });

    let data = tempfile::tempdir().unwrap();
    // A fresh models.dev cache, so start doesn't fetch it.
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis();
    std::fs::write(
        data.path().join("models-dev.json"),
        serde_json::json!({ "fetchedAt": now, "data": {} }).to_string(),
    )
    .unwrap();

    let output = tokio::process::Command::new(env!("CARGO_BIN_EXE_roci-cli"))
        .arg("--data")
        .arg(data.path())
        .args([
            "chat",
            "What is the answer?",
            "--model",
            "testserver::fake",
            "--base-url",
        ])
        .arg(format!("http://{address}/v1"))
        .env_remove("LLAMA_LOG")
        .env_remove("RUST_LOG")
        .output()
        .await
        .unwrap();

    let stdout = String::from_utf8(output.stdout).unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "chat failed: {stderr}");
    assert_eq!(
        stdout,
        format!("{ANSWER}\n"),
        "stdout holds the answer only; stderr: {stderr}"
    );
}
