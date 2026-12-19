use crate::config;
use serde_json::{Map, Value, json};
use std::io;
use std::path::{Path, PathBuf};

const MARK: &str = "paper-office-hook";

const CLAUDE_EVENTS: &[&str] = &[
    "SessionStart",
    "SessionEnd",
    "UserPromptSubmit",
    "PreToolUse",
    "PostToolUse",
    "PostToolUseFailure",
    "PermissionRequest",
    "SubagentStart",
    "SubagentStop",
    "Stop",
    "StopFailure",
    "Interrupt",
];

const CODEX_EVENTS: &[&str] = &[
    "SessionStart",
    "SessionEnd",
    "UserPromptSubmit",
    "PreToolUse",
    "PostToolUse",
    "PermissionRequest",
    "SubagentStart",
    "SubagentStop",
    "Stop",
    "Interrupt",
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Claude,
    Codex,
}

impl Tool {
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "claude" => Some(Self::Claude),
            "codex" => Some(Self::Codex),
            _ => None,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Codex => "codex",
        }
    }

    fn events(self) -> &'static [&'static str] {
        match self {
            Self::Claude => CLAUDE_EVENTS,
            Self::Codex => CODEX_EVENTS,
        }
    }

    pub fn settings_path(self) -> PathBuf {
        let (variable, folder, file) = match self {
            Self::Claude => ("CLAUDE_CONFIG_DIR", ".claude", "settings.json"),
            Self::Codex => ("CODEX_HOME", ".codex", "hooks.json"),
        };
        std::env::var_os(variable).map(PathBuf::from).unwrap_or_else(|| config::user_home().join(folder)).join(file)
    }
}

pub fn hook_command(executable: &Path, tool: Tool) -> io::Result<String> {
    let path = executable.to_string_lossy().replace('\\', "/");
    if path.contains(['"', '$', '`', '\n', '\'']) {
        return Err(io::Error::other("the app folder path has characters a hook command cannot carry"));
    }
    Ok(format!("\"{path}\" {}", tool.id()))
}

fn is_ours(handler: &Value) -> bool {
    handler.get("command").and_then(Value::as_str).is_some_and(|command| command.contains(MARK))
}

fn without_ours(settings: &Value) -> Value {
    let mut result = settings.clone();
    let Some(hooks) = result.get_mut("hooks").and_then(Value::as_object_mut) else {
        return result;
    };
    let mut touched = false;
    hooks.retain(|_, groups| {
        let Some(groups) = groups.as_array_mut() else {
            return true;
        };
        let before = groups.len();
        groups.retain_mut(|group| {
            let Some(handlers) = group.get_mut("hooks").and_then(Value::as_array_mut) else {
                return true;
            };
            let before = handlers.len();
            handlers.retain(|handler| !is_ours(handler));
            handlers.len() == before || !handlers.is_empty()
        });
        let emptied = before > 0 && groups.is_empty();
        touched |= emptied;
        !emptied
    });
    if touched && hooks.is_empty() {
        result.as_object_mut().map(|fields| fields.shift_remove("hooks"));
    }
    result
}

pub fn with_hooks(settings: &Value, tool: Tool, command: &str) -> io::Result<Value> {
    let mut result = without_ours(settings);
    let fields = result.as_object_mut().ok_or_else(|| io::Error::other("settings are not a JSON object"))?;
    let hooks = fields
        .entry("hooks")
        .or_insert_with(|| Value::Object(Map::new()))
        .as_object_mut()
        .ok_or_else(|| io::Error::other("\"hooks\" is not a JSON object"))?;
    for event in tool.events() {
        let timeout = if *event == "PermissionRequest" { 120 } else { 2 };
        hooks
            .entry(*event)
            .or_insert_with(|| json!([]))
            .as_array_mut()
            .ok_or_else(|| io::Error::other(format!("\"{event}\" is not a list")))?
            .push(json!({"hooks": [{"type": "command", "command": command, "timeout": timeout}]}));
    }
    Ok(result)
}

fn load(path: &Path) -> io::Result<Value> {
    if path.symlink_metadata().is_ok_and(|meta| meta.file_type().is_symlink()) {
        return Err(io::Error::other(format!("{} is a symlink, so it was left alone; add the hooks by hand", path.display())));
    }
    match std::fs::read_to_string(path) {
        Ok(text) if text.trim().is_empty() => Ok(json!({})),
        Ok(text) => serde_json::from_str(&text).map_err(|error| io::Error::other(format!("{}: {error}", path.display()))),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(json!({})),
        Err(error) => Err(error),
    }
}

fn save(path: &Path, value: &Value) -> io::Result<()> {
    let backup = path.with_extension("json.paper-office.bak");
    if path.exists() && !backup.exists() {
        config::write_private(&backup, &std::fs::read(path)?)?;
    }
    let mut text = serde_json::to_string_pretty(value)?;
    text.push('\n');
    config::write_private(path, text.as_bytes())
}

pub fn install(path: &Path, tool: Tool, command: &str) -> io::Result<bool> {
    let current = load(path)?;
    let next = with_hooks(&current, tool, command)?;
    if next == current {
        return Ok(false);
    }
    save(path, &next).map(|()| true)
}

pub fn uninstall(path: &Path) -> io::Result<bool> {
    let current = load(path)?;
    let next = without_ours(&current);
    if next == current {
        return Ok(false);
    }
    save(path, &next).map(|()| true)
}

pub fn is_installed(path: &Path) -> bool {
    load(path).is_ok_and(|current| without_ours(&current) != current)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn install_keeps_other_hooks_and_uninstall_restores_them() {
        let original = json!({"model": "opus", "hooks": {"Stop": [{"hooks": [{"type": "command", "command": "say done"}]}], "Notification": []}});
        let installed = with_hooks(&original, Tool::Claude, "\"/x/paper-office-hook\" claude").unwrap();
        assert_eq!(installed["hooks"]["Stop"].as_array().unwrap().len(), 2);
        let again = with_hooks(&installed, Tool::Claude, "\"/x/paper-office-hook\" claude").unwrap();
        assert_eq!(installed, again);
        assert_eq!(without_ours(&installed)["hooks"]["Stop"], original["hooks"]["Stop"]);
        assert_eq!(without_ours(&with_hooks(&json!({}), Tool::Codex, "paper-office-hook").unwrap()), json!({}));
    }
}
