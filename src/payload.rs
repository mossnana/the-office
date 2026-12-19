use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
    Connected,
    Prompt,
    Tool,
    ToolDone,
    ToolFailed,
    HelperStarted,
    HelperDone,
    TurnDone,
    TurnFailed,
    Interrupted,
    Ended,
    Permission,
}

#[derive(Clone, Debug)]
pub struct AgentEvent {
    pub signal: Signal,
    pub source: String,
    pub session: String,
    pub helper: Option<String>,
    pub helper_type: String,
    pub cwd: String,
    pub tool: String,
    pub detail: String,
}

impl AgentEvent {
    pub fn key(&self) -> String {
        match &self.helper {
            Some(helper) => format!("{}:{}:{helper}", self.source, self.session),
            None => self.session_key(),
        }
    }

    pub fn session_key(&self) -> String {
        format!("{}:{}", self.source, self.session)
    }

    pub fn project(&self) -> String {
        project_name(&self.cwd)
    }
}

pub fn project_name(cwd: &str) -> String {
    let trimmed = cwd.trim_end_matches(['/', '\\']);
    let name = trimmed.rsplit(['/', '\\']).next().unwrap_or(trimmed);
    if name.is_empty() { "unknown project".into() } else { name.into() }
}

fn text(value: &Value, key: &str) -> String {
    value.get(key).and_then(Value::as_str).unwrap_or_default().to_owned()
}

pub fn shorten(value: &str, limit: usize) -> String {
    let joined = value.split_whitespace().collect::<Vec<_>>().join(" ");
    if joined.chars().count() <= limit {
        joined
    } else {
        joined.chars().take(limit.saturating_sub(3)).collect::<String>() + "..."
    }
}

fn main_argument(input: &Value) -> String {
    ["command", "file_path", "notebook_path", "path", "pattern", "url", "query", "description", "detail"]
        .iter()
        .map(|key| text(input, key))
        .find(|value| !value.is_empty())
        .unwrap_or_default()
}

pub fn full_input(input: &Value) -> String {
    match input {
        Value::Null => String::new(),
        Value::String(value) => value.clone(),
        Value::Object(fields) => fields
            .iter()
            .map(|(key, value)| match value {
                Value::String(value) => format!("{key}: {value}"),
                other => format!("{key}: {}", serde_json::to_string_pretty(other).unwrap_or_default()),
            })
            .collect::<Vec<_>>()
            .join("\n"),
        other => serde_json::to_string_pretty(other).unwrap_or_default(),
    }
}

pub fn parse(source: &str, payload: &Value) -> Option<AgentEvent> {
    let session = text(payload, "session_id");
    if session.is_empty() {
        return None;
    }
    let name = text(payload, "hook_event_name");
    let helper = Some(text(payload, "agent_id")).filter(|id| !id.is_empty());
    let helper_type = text(payload, "agent_type");
    let signal = match name.as_str() {
        "SessionStart" => Signal::Connected,
        "UserPromptSubmit" => Signal::Prompt,
        "PreToolUse" => Signal::Tool,
        "PostToolUse" => Signal::ToolDone,
        "PostToolUseFailure" => Signal::ToolFailed,
        "SubagentStart" if helper.is_some() && !helper_type.is_empty() => Signal::HelperStarted,
        "SubagentStop" if helper.is_some() => Signal::HelperDone,
        "Stop" => Signal::TurnDone,
        "StopFailure" => Signal::TurnFailed,
        "Interrupt" => Signal::Interrupted,
        "SessionEnd" => Signal::Ended,
        "PermissionRequest" => Signal::Permission,
        _ => return None,
    };
    let input = payload.get("tool_input").unwrap_or(&Value::Null);
    let detail = if signal == Signal::Permission { full_input(input) } else { shorten(&main_argument(input), 90) };
    Some(AgentEvent {
        signal,
        source: source.to_owned(),
        session,
        helper,
        helper_type,
        cwd: text(payload, "cwd"),
        tool: text(payload, "tool_name"),
        detail,
    })
}

pub fn slim(payload: &Value) -> Value {
    let mut result = serde_json::Map::new();
    for key in ["hook_event_name", "session_id", "cwd", "agent_id", "agent_type", "tool_name"] {
        if let Some(value) = payload.get(key) {
            result.insert(key.into(), value.clone());
        }
    }
    if let Some(input) = payload.get("tool_input") {
        let is_permission = text(payload, "hook_event_name") == "PermissionRequest";
        let kept = if is_permission {
            input.clone()
        } else {
            serde_json::json!({ "detail": shorten(&main_argument(input), 90) })
        };
        result.insert("tool_input".into(), kept);
    }
    Value::Object(result)
}

pub fn needs_terminal(tool: &str) -> bool {
    matches!(tool, "AskUserQuestion" | "ExitPlanMode" | "EnterPlanMode" | "request_user_input")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn helper_events_get_their_own_key() {
        let event = parse(
            "claude",
            &json!({"hook_event_name": "PreToolUse", "session_id": "s", "agent_id": "a", "cwd": "/x/shop/", "tool_name": "Bash", "tool_input": {"command": "ls  -la"}}),
        )
        .unwrap();
        assert_eq!(event.key(), "claude:s:a");
        assert_eq!(event.project(), "shop");
        assert_eq!(event.detail, "ls -la");
    }

    #[test]
    fn permission_detail_is_never_shortened() {
        let command = format!("echo start\n{}\nrm important", "x".repeat(5000));
        let payload = json!({"hook_event_name": "PermissionRequest", "session_id": "s", "tool_name": "Bash", "tool_input": {"command": command}});
        assert_eq!(parse("claude", &slim(&payload)).unwrap().detail, format!("command: {command}"));
    }

    #[test]
    fn slim_drops_file_contents_and_prompts() {
        let payload = json!({"hook_event_name": "PreToolUse", "session_id": "s", "prompt": "secret", "tool_name": "Write", "tool_input": {"file_path": "/a/b", "content": "secret"}});
        let slimmed = slim(&payload);
        assert!(!slimmed.to_string().contains("secret"));
        assert_eq!(parse("claude", &slimmed).unwrap().detail, "/a/b");
    }

    #[test]
    fn windows_paths_give_a_project_name() {
        assert_eq!(project_name("C:\\work\\shop\\"), "shop");
    }
}
