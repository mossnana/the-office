use paper_office::config::{DEFAULT_PORT, ServerInfo, Settings};
use paper_office::server::{Decision, Message, Server};
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn start(timeout: u64) -> (Server, Receiver<Message>) {
    let (sender, receiver): (Sender<Message>, _) = channel();
    let sender = Mutex::new(sender);
    let settings = Settings { port: 0, approval_timeout_secs: timeout, ..Settings::default() };
    assert_ne!(settings.port, DEFAULT_PORT);
    let server = Server::start(&settings, Arc::new(move |message| drop(sender.lock().unwrap().send(message)))).unwrap();
    (server, receiver)
}

fn request(info: &ServerInfo, token: &str, path: &str, body: &str) -> String {
    let mut stream = TcpStream::connect(("127.0.0.1", info.port)).unwrap();
    write!(stream, "POST {path} HTTP/1.1\r\nAuthorization: Bearer {token}\r\nContent-Length: {}\r\n\r\n{body}", body.len()).unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    answer
}

fn home(name: &str, info: &ServerInfo) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("paper-office-test-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("server.json"), serde_json::to_vec(info).unwrap()).unwrap();
    folder
}

fn hook(home: &PathBuf, event: &Value) -> std::process::Child {
    let mut child = Command::new(env!("CARGO_BIN_EXE_paper-office-hook"))
        .arg("claude")
        .env("PAPER_OFFICE_HOME", home)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(event.to_string().as_bytes()).unwrap();
    child
}

fn ask() -> Value {
    json!({"hook_event_name": "PermissionRequest", "session_id": "s", "cwd": "/w/shop", "tool_name": "Bash", "tool_input": {"command": "git push"}})
}

#[test]
fn wrong_token_is_refused() {
    let (server, messages) = start(5);
    assert!(request(&server.info, "nope", "/hook/claude", &ask().to_string()).starts_with("HTTP/1.1 401"));
    assert!(messages.recv_timeout(Duration::from_millis(100)).is_err());
}

#[test]
fn hook_prints_the_decision() {
    for (decision, expected) in [(Decision::Allow, "allow"), (Decision::Deny, "deny")] {
        let (server, messages) = start(5);
        let folder = home(expected, &server.info);
        let child = hook(&folder, &ask());
        let Message::Permission { event, reply, .. } = messages.recv_timeout(Duration::from_secs(5)).unwrap() else {
            panic!("expected a permission request");
        };
        assert_eq!(event.detail, "command: git push");
        reply.send(decision).unwrap();
        let output: Value = serde_json::from_slice(&child.wait_with_output().unwrap().stdout).unwrap();
        assert_eq!(output["hookSpecificOutput"]["decision"]["behavior"], expected);
        std::fs::remove_dir_all(folder).unwrap();
    }
}

#[test]
fn no_answer_means_no_decision() {
    let (server, messages) = start(1);
    let folder = home("timeout", &server.info);
    let output = hook(&folder, &ask()).wait_with_output().unwrap();
    assert!(output.status.success() && output.stdout.is_empty());
    let Message::Permission { .. } = messages.recv().unwrap() else { panic!("expected a permission request") };
    assert!(matches!(messages.recv().unwrap(), Message::PermissionGone(_)));
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn killed_hook_withdraws_the_card() {
    let (server, messages) = start(30);
    let folder = home("killed", &server.info);
    let mut child = hook(&folder, &ask());
    let pending = messages.recv_timeout(Duration::from_secs(5)).unwrap();
    child.kill().unwrap();
    child.wait().unwrap();
    assert!(matches!(messages.recv_timeout(Duration::from_secs(3)).unwrap(), Message::PermissionGone(_)));
    drop(pending);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn closed_office_never_blocks_the_agent() {
    let (server, _messages) = start(5);
    let folder = home("closed", &ServerInfo { port: 1, ..server.info.clone() });
    let output = hook(&folder, &ask()).wait_with_output().unwrap();
    assert!(output.status.success() && output.stdout.is_empty());
    std::fs::remove_dir_all(folder).unwrap();
}
