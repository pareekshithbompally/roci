//! A local HTTP server for tests: each request gets the next scripted reply (or its path's); what it was sent is kept.

use std::collections::VecDeque;
use std::sync::Arc;

use parking_lot::Mutex;
use serde_json::Value;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

/// One scripted reply.
#[derive(Clone)]
pub struct Reply {
    status: u16,
    content_type: &'static str,
    body: String,
}

impl Reply {
    pub fn json(status: u16, value: Value) -> Self {
        Reply {
            status,
            content_type: "application/json",
            body: value.to_string(),
        }
    }

    /// A server-sent event stream: one `data:` line per event, then `[DONE]`.
    pub fn sse(events: &[Value]) -> Self {
        let mut body: String = events.iter().map(|e| format!("data: {e}\n\n")).collect();
        body.push_str("data: [DONE]\n\n");
        Reply {
            status: 200,
            content_type: "text/event-stream",
            body,
        }
    }

    /// A stream of `data:` lines with no `[DONE]` (llama-server's model events).
    pub fn events(events: &[Value]) -> Self {
        Reply {
            status: 200,
            content_type: "text/event-stream",
            body: events.iter().map(|e| format!("data: {e}\n")).collect(),
        }
    }
}

/// One request the server was sent.
#[derive(Debug, Clone)]
pub struct Captured {
    /// The request line (`POST /v1/chat/completions HTTP/1.1`).
    pub head: String,
    pub headers: Vec<(String, String)>,
    pub body: String,
}

impl Captured {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    pub fn json(&self) -> Value {
        serde_json::from_str(&self.body).unwrap_or(Value::Null)
    }

    /// A form's parts in order, each as its headers and its value.
    pub fn parts(&self) -> Vec<(String, String)> {
        let boundary = self
            .header("content-type")
            .and_then(|kind| kind.split("boundary=").nth(1));
        let mark = format!("--{}", boundary.unwrap_or_default());
        let parts = self.body.split(&mark).filter_map(|part| part.split_once("\r\n\r\n"));
        parts
            .map(|(head, value)| (head.trim().replace("\r\n", "; "), value.trim_end().to_owned()))
            .collect()
    }

    pub fn path(&self) -> &str {
        self.head.split(' ').nth(1).unwrap_or_default()
    }
}

enum Script {
    InOrder(VecDeque<Reply>),
    ByPath(Vec<(String, Reply)>),
}

pub struct TestServer {
    address: std::net::SocketAddr,
    requests: Arc<Mutex<Vec<Captured>>>,
}

impl TestServer {
    /// `http://127.0.0.1:<port>/v1`.
    pub fn base_url(&self) -> String {
        format!("http://{}/v1", self.address)
    }

    pub fn root(&self) -> String {
        format!("http://{}", self.address)
    }

    pub fn requests(&self) -> Vec<Captured> {
        self.requests.lock().clone()
    }
}

/// Answers requests with `replies` in order; past the last, 404.
pub async fn serve(replies: Vec<Reply>) -> TestServer {
    start(Script::InOrder(replies.into())).await
}

/// Answers each request with the reply for its path (query left out); any other path, 404.
pub async fn serve_paths(routes: Vec<(&str, Reply)>) -> TestServer {
    start(Script::ByPath(
        routes.into_iter().map(|(p, r)| (p.to_string(), r)).collect(),
    ))
    .await
}

async fn start(script: Script) -> TestServer {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let address = listener.local_addr().expect("address");
    let requests = Arc::new(Mutex::new(Vec::new()));
    let script = Arc::new(Mutex::new(script));
    let seen = Arc::clone(&requests);
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let seen = Arc::clone(&seen);
            let script = Arc::clone(&script);
            tokio::spawn(async move {
                let Some(captured) = read_request(&mut socket).await else {
                    return;
                };
                let path = captured.path().split('?').next().unwrap_or_default().to_string();
                seen.lock().push(captured);
                let reply = match &mut *script.lock() {
                    Script::InOrder(replies) => replies.pop_front(),
                    Script::ByPath(routes) => routes.iter().find(|(p, _)| *p == path).map(|(_, r)| r.clone()),
                }
                .unwrap_or_else(|| Reply::json(404, serde_json::json!({ "error": "not found" })));
                let head = format!(
                    "HTTP/1.1 {} X\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    reply.status,
                    reply.content_type,
                    reply.body.len()
                );
                let _ = socket.write_all(head.as_bytes()).await;
                let _ = socket.write_all(reply.body.as_bytes()).await;
                let _ = socket.shutdown().await;
            });
        }
    });
    TestServer { address, requests }
}

async fn read_request(socket: &mut tokio::net::TcpStream) -> Option<Captured> {
    let mut data = Vec::new();
    let mut buffer = [0u8; 8192];
    let end = loop {
        let read = socket.read(&mut buffer).await.ok()?;
        if read == 0 {
            return None;
        }
        data.extend_from_slice(&buffer[..read]);
        if let Some(at) = data.windows(4).position(|w| w == b"\r\n\r\n") {
            break at;
        }
    };
    let head = String::from_utf8_lossy(&data[..end]).to_string();
    let mut lines = head.split("\r\n");
    let request_line = lines.next().unwrap_or_default().to_string();
    let headers: Vec<(String, String)> = lines
        .filter_map(|line| line.split_once(':'))
        .map(|(n, v)| (n.trim().to_string(), v.trim().to_string()))
        .collect();
    let length = headers
        .iter()
        .find(|(n, _)| n.eq_ignore_ascii_case("content-length"))
        .and_then(|(_, v)| v.parse::<usize>().ok())
        .unwrap_or(0);
    let mut body = data[end + 4..].to_vec();
    while body.len() < length {
        let read = socket.read(&mut buffer).await.ok()?;
        if read == 0 {
            break;
        }
        body.extend_from_slice(&buffer[..read]);
    }
    Some(Captured {
        head: request_line,
        headers,
        body: String::from_utf8_lossy(&body).to_string(),
    })
}
