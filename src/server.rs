use crate::config::{self, ServerInfo, Settings};
use crate::payload::{self, AgentEvent, Signal};
use serde_json::{Value, json};
use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

const MAX_HEADERS: usize = 16 * 1024;
const MAX_BODY: usize = 4 * 1024 * 1024;
const MAX_CLIENTS: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Allow,
    Deny,
}

#[derive(Debug)]
pub enum Remote {
    Say(String),
    Action(String),
    Walk(String),
}

pub enum Message {
    Event(AgentEvent),
    Permission { id: u64, event: AgentEvent, reply: Sender<Decision> },
    PermissionGone(u64),
    Remote { actor: String, command: Remote, reply: Sender<Result<(), String>> },
    Describe(Sender<Value>),
}

pub type Outbox = Arc<dyn Fn(Message) + Send + Sync>;

struct Shared {
    token: String,
    approvals: Arc<AtomicBool>,
    approval_timeout: Duration,
    outbox: Outbox,
    next_id: AtomicU64,
    clients: AtomicUsize,
}

pub struct Server {
    pub info: ServerInfo,
    pub approvals: Arc<AtomicBool>,
}

impl Server {
    pub fn start(settings: &Settings, outbox: Outbox) -> io::Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, settings.port))
            .or_else(|_| TcpListener::bind((Ipv4Addr::LOCALHOST, 0)))?;
        let info = ServerInfo {
            port: listener.local_addr()?.port(),
            token: config::new_token()?,
            approval_timeout_secs: settings.approval_timeout_secs,
        };
        let approvals = Arc::new(AtomicBool::new(settings.approvals));
        let shared = Arc::new(Shared {
            token: info.token.clone(),
            approvals: approvals.clone(),
            approval_timeout: Duration::from_secs(settings.approval_timeout_secs),
            outbox,
            next_id: AtomicU64::new(1),
            clients: AtomicUsize::new(0),
        });
        std::thread::Builder::new().name("webhook".into()).spawn(move || accept(listener, shared))?;
        Ok(Self { info, approvals })
    }

    pub fn announce(&self) -> io::Result<()> {
        config::write_json(&config::server_info_path(), &self.info)
    }

    pub fn withdraw(&self) {
        let path = config::server_info_path();
        if config::read_json::<ServerInfo>(&path).is_some_and(|info| info.token == self.info.token) {
            let _ = std::fs::remove_file(path);
        }
    }
}

fn accept(listener: TcpListener, shared: Arc<Shared>) {
    for stream in listener.incoming() {
        let Ok(stream) = stream else {
            std::thread::sleep(Duration::from_millis(50));
            continue;
        };
        if shared.clients.fetch_add(1, Ordering::SeqCst) >= MAX_CLIENTS {
            shared.clients.fetch_sub(1, Ordering::SeqCst);
            continue;
        }
        let worker = shared.clone();
        let spawned = std::thread::Builder::new().stack_size(256 * 1024).spawn(move || {
            let _ = serve(stream, &worker);
            worker.clients.fetch_sub(1, Ordering::SeqCst);
        });
        if spawned.is_err() {
            shared.clients.fetch_sub(1, Ordering::SeqCst);
        }
    }
}

struct Request {
    method: String,
    path: String,
    token: String,
    body: Vec<u8>,
}

fn read_request(stream: &mut TcpStream) -> Result<Request, u16> {
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut buffer = Vec::new();
    let mut chunk = [0u8; 4096];
    let mut pull = |buffer: &mut Vec<u8>| -> Result<(), u16> {
        if Instant::now() > deadline {
            return Err(408);
        }
        match stream.read(&mut chunk) {
            Ok(0) | Err(_) => Err(400),
            Ok(count) => {
                buffer.extend_from_slice(&chunk[..count]);
                Ok(())
            }
        }
    };
    let head_end = loop {
        if let Some(position) = buffer.windows(4).position(|window| window == b"\r\n\r\n") {
            break position;
        }
        if buffer.len() > MAX_HEADERS {
            return Err(431);
        }
        pull(&mut buffer)?;
    };
    let head = String::from_utf8(buffer[..head_end].to_vec()).map_err(|_| 400u16)?;
    let mut lines = head.split("\r\n");
    let mut first = lines.next().unwrap_or_default().split(' ');
    let method = first.next().unwrap_or_default().to_owned();
    let path = first.next().unwrap_or_default().to_owned();
    let mut length = 0;
    let mut token = String::new();
    for line in lines {
        let Some((name, value)) = line.split_once(':') else {
            return Err(400);
        };
        let value = value.trim();
        if name.eq_ignore_ascii_case("content-length") {
            length = value.parse::<usize>().map_err(|_| 400u16)?;
        } else if name.eq_ignore_ascii_case("transfer-encoding") {
            return Err(411);
        } else if name.eq_ignore_ascii_case("authorization") {
            token = value.strip_prefix("Bearer ").unwrap_or_default().to_owned();
        }
    }
    if length > MAX_BODY {
        return Err(413);
    }
    let mut body = buffer.split_off(head_end + 4);
    while body.len() < length {
        pull(&mut body)?;
    }
    body.truncate(length);
    Ok(Request { method, path, token, body })
}

fn respond(stream: &mut TcpStream, status: u16, body: &Value) -> io::Result<()> {
    let reason = match status {
        200 => "OK",
        202 => "Accepted",
        204 => "No Content",
        401 => "Unauthorized",
        404 => "Not Found",
        _ => "Error",
    };
    let text = if body.is_null() { String::new() } else { body.to_string() };
    let head = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        text.len()
    );
    stream.write_all(head.as_bytes())?;
    stream.write_all(text.as_bytes())
}

fn same_token(given: &str, expected: &str) -> bool {
    given.len() == expected.len() && given.bytes().zip(expected.bytes()).fold(0, |diff, (a, b)| diff | (a ^ b)) == 0
}

fn serve(mut stream: TcpStream, shared: &Shared) -> io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(2)))?;
    stream.set_write_timeout(Some(Duration::from_secs(2)))?;
    let request = match read_request(&mut stream) {
        Ok(request) => request,
        Err(status) => return respond(&mut stream, status, &json!({"error": "bad request"})),
    };
    if !same_token(&request.token, &shared.token) {
        return respond(&mut stream, 401, &json!({"error": "missing or wrong token"}));
    }
    let body: Value = if request.body.is_empty() {
        Value::Null
    } else {
        match serde_json::from_slice(&request.body) {
            Ok(value) => value,
            Err(_) => return respond(&mut stream, 400, &json!({"error": "body is not JSON"})),
        }
    };
    let segments: Vec<&str> = request.path.trim_matches('/').split('/').collect();
    match (request.method.as_str(), segments.as_slice()) {
        ("GET", ["state"]) => {
            let (reply, answer) = channel();
            (shared.outbox)(Message::Describe(reply));
            match answer.recv_timeout(Duration::from_secs(3)) {
                Ok(state) => respond(&mut stream, 200, &state),
                Err(_) => respond(&mut stream, 503, &json!({"error": "office is busy"})),
            }
        }
        ("POST", ["hook", source]) => match payload::parse(source, &body) {
            None => respond(&mut stream, 202, &json!({"ignored": true})),
            Some(event) if event.signal == Signal::Permission => permission(stream, shared, event),
            Some(event) => {
                (shared.outbox)(Message::Event(event));
                respond(&mut stream, 202, &json!({"ok": true}))
            }
        },
        ("POST", ["characters", actor, kind @ ("say" | "action" | "walk")]) => {
            let field = |key: &str| body.get(key).and_then(Value::as_str).unwrap_or_default().to_owned();
            let command = match *kind {
                "say" => Remote::Say(payload::shorten(&field("text"), 200)),
                "action" => Remote::Action(field("action")),
                _ => Remote::Walk(field("place")),
            };
            let (reply, answer) = channel();
            (shared.outbox)(Message::Remote { actor: actor.to_string(), command, reply });
            match answer.recv_timeout(Duration::from_secs(3)) {
                Ok(Ok(())) => respond(&mut stream, 200, &json!({"ok": true})),
                Ok(Err(error)) => respond(&mut stream, 404, &json!({"error": error})),
                Err(_) => respond(&mut stream, 503, &json!({"error": "office is busy"})),
            }
        }
        _ => respond(&mut stream, 404, &json!({"error": "unknown route"})),
    }
}

fn permission(mut stream: TcpStream, shared: &Shared, event: AgentEvent) -> io::Result<()> {
    if !shared.approvals.load(Ordering::Relaxed) || payload::needs_terminal(&event.tool) {
        return respond(&mut stream, 204, &Value::Null);
    }
    let id = shared.next_id.fetch_add(1, Ordering::Relaxed);
    let (reply, answer) = channel();
    (shared.outbox)(Message::Permission { id, event, reply });
    let decision = wait_for_decision(&stream, &answer, shared.approval_timeout);
    if decision.is_none() {
        (shared.outbox)(Message::PermissionGone(id));
    }
    match decision {
        Some(Decision::Allow) => respond(&mut stream, 200, &json!({"decision": "allow"})),
        Some(Decision::Deny) => respond(&mut stream, 200, &json!({"decision": "deny"})),
        None => respond(&mut stream, 204, &Value::Null),
    }
}

fn wait_for_decision(stream: &TcpStream, answer: &Receiver<Decision>, timeout: Duration) -> Option<Decision> {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        match answer.recv_timeout(Duration::from_millis(300)) {
            Ok(decision) => return Some(decision),
            Err(RecvTimeoutError::Disconnected) => return None,
            Err(RecvTimeoutError::Timeout) if client_left(stream) => return None,
            Err(RecvTimeoutError::Timeout) => {}
        }
    }
    None
}

fn client_left(stream: &TcpStream) -> bool {
    if stream.set_nonblocking(true).is_err() {
        return true;
    }
    let left = match stream.peek(&mut [0u8; 1]) {
        Ok(count) => count == 0,
        Err(error) => error.kind() != io::ErrorKind::WouldBlock,
    };
    left || stream.set_nonblocking(false).is_err()
}
