//! Gancho `rtk`: repassa o `PreToolUse` do Bash ao `rtk hook claude`.
use super::exec::capture_with_stdin;
use super::json::home;
use serde_json::Value;
use std::path::PathBuf;

/// `PreToolUse` do Bash: repassa o payload ao `rtk hook claude` e devolve a saída dele, só se o `rtk` existe e o
/// `~/.claude/settings.json` não tem o gancho global (senão reescreveria duas vezes). Vale também para subagente.
pub(crate) fn run(payload: &Value) -> Option<Value> {
    let global = std::fs::read_to_string(home().join(".claude/settings.json"))
        .is_ok_and(|t| t.contains("rtk hook claude"));
    if global {
        return None;
    }
    let dir = payload.get("cwd").and_then(|c| c.as_str()).map(PathBuf::from).filter(|d| d.is_dir()).unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
    if super::belt::switched_off(&dir, super::belt::RTK_SWITCH) {
        return None;
    }
    let out = capture_with_stdin(&dir, "rtk", &["hook", "claude"], Some(&payload.to_string()), std::time::Duration::from_secs(5))?;
    serde_json::from_str(out.trim()).ok()
}
