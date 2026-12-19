use paper_office::config::{self, ServerInfo};
use paper_office::install::{self, Tool};
use paper_office::payload;
use serde_json::{Value, json};
use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

const USAGE: &str = "usage:
  paper-office-hook claude|codex                     forward one hook event from stdin
  paper-office-hook install claude|codex [--file F]  connect a tool to the office
  paper-office-hook uninstall claude|codex [--file F]
  paper-office-hook status";

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = arguments.iter().map(String::as_str).collect();
    match words.as_slice() {
        [name] if Tool::parse(name).is_some() => {
            forward(name);
            ExitCode::SUCCESS
        }
        ["status"] => {
            for tool in [Tool::Claude, Tool::Codex] {
                let state = if install::is_installed(&tool.settings_path()) { "connected" } else { "not connected" };
                println!("{}: {state}", tool.id());
            }
            ExitCode::SUCCESS
        }
        [verb @ ("install" | "uninstall"), name, rest @ ..] => {
            let file = match rest {
                [] => None,
                ["--file", file] => Some(PathBuf::from(file)),
                _ => return usage(),
            };
            match Tool::parse(name) {
                Some(tool) => change(*verb == "install", tool, file.unwrap_or_else(|| tool.settings_path())),
                None => usage(),
            }
        }
        _ => usage(),
    }
}

fn usage() -> ExitCode {
    eprintln!("{USAGE}");
    ExitCode::from(2)
}

fn change(connect: bool, tool: Tool, file: PathBuf) -> ExitCode {
    let result = if connect {
        std::env::current_exe()
            .and_then(|executable| install::hook_command(&executable, tool))
            .and_then(|command| install::install(&file, tool, &command))
    } else {
        install::uninstall(&file)
    };
    match result {
        Ok(true) => println!("updated {}", file.display()),
        Ok(false) => println!("nothing to change in {}", file.display()),
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    }
    if connect {
        println!("restart open {} sessions to pick up the hooks", tool.id());
        if tool == Tool::Codex {
            println!("then type /hooks in Codex once to trust them");
        }
    }
    ExitCode::SUCCESS
}

fn forward(source: &str) {
    let mut input = Vec::new();
    if io::stdin().lock().take(16 * 1024 * 1024).read_to_end(&mut input).is_err() {
        return;
    }
    let Ok(event) = serde_json::from_slice::<Value>(&input) else {
        return;
    };
    let Some(info) = config::read_json::<ServerInfo>(&config::server_info_path()) else {
        return;
    };
    let asks = event.get("hook_event_name").and_then(Value::as_str) == Some("PermissionRequest");
    let wait = if asks { info.approval_timeout_secs + 3 } else { 1 };
    let Some(answer) = post(&info, source, &payload::slim(&event), Duration::from_secs(wait)) else {
        return;
    };
    if asks && let Some(output) = decision_output(&answer) {
        println!("{output}");
    }
}

fn decision_output(answer: &Value) -> Option<Value> {
    let decision = match answer.get("decision")?.as_str()? {
        "allow" => json!({"behavior": "allow"}),
        "deny" => json!({"behavior": "deny", "message": "Denied by the user from Paper Office."}),
        _ => return None,
    };
    Some(json!({"hookSpecificOutput": {"hookEventName": "PermissionRequest", "decision": decision}}))
}

fn post(info: &ServerInfo, source: &str, event: &Value, wait: Duration) -> Option<Value> {
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, info.port));
    let mut stream = TcpStream::connect_timeout(&address, Duration::from_millis(300)).ok()?;
    stream.set_read_timeout(Some(wait)).ok()?;
    stream.set_write_timeout(Some(Duration::from_secs(1))).ok()?;
    let body = event.to_string();
    let head = format!(
        "POST /hook/{source} HTTP/1.1\r\nHost: 127.0.0.1\r\nAuthorization: Bearer {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        info.token,
        body.len()
    );
    stream.write_all(head.as_bytes()).ok()?;
    stream.write_all(body.as_bytes()).ok()?;
    let mut response = Vec::new();
    stream.take(64 * 1024).read_to_end(&mut response).ok()?;
    let text = String::from_utf8(response).ok()?;
    let (head, body) = text.split_once("\r\n\r\n")?;
    if !head.starts_with("HTTP/1.1 200") {
        return None;
    }
    serde_json::from_str(body).ok()
}
