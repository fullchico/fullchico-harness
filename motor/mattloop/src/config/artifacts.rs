//! Os artefatos JSON nativos declarados no mapa: `hooks`, `guardrails`, `mcp` e o que o `apply` já escreveu (`owned`).
//! Só leitura e montagem das entradas nativas; quem grava é a camada `registry`.
use super::path;
use crate::base::json::read_json;
use serde_json::{json, Value};
use std::path::Path;

/// Eventos de hook aceitos pelo checklist oficial; nome fora da lista o Claude Code simplesmente pula.
pub const HOOK_EVENTS: [&str; 34] = [
    "SessionStart", "Setup", "UserPromptSubmit", "UserPromptExpansion", "PreSkillShellCommand", "PreToolUse",
    "PermissionRequest", "PermissionDenied", "PostToolUse", "PostToolUseFailure", "PostToolBatch", "Notification",
    "MessageDisplay", "SubagentStart", "SubagentStop", "TaskCreated", "TaskCompleted", "Stop", "StopFailure",
    "TeammateIdle", "InstructionsLoaded", "ConfigChange", "CwdChanged", "DirectoryAdded", "FileChanged", "WorktreeCreate",
    "WorktreeRemove", "PreCompact", "PostCompact", "PreModelSwitch", "PostModelSwitch", "Elicitation", "ElicitationResult",
    "SessionEnd",
];

/// Listas de `permissions` que o mapa pode alimentar.
pub const PERMISSION_LISTS: [&str; 3] = ["allow", "ask", "deny"];

pub const SETTINGS: &str = ".claude/settings.json";
pub const MCP_FILE: &str = ".mcp.json";

/// Um gancho de `hooks` do mapa.
#[derive(Clone, Debug)]
pub struct HookDef {
    pub id: String,
    pub event: String,
    pub matcher: Option<String>,
    pub command: String,
    pub timeout: Option<u64>,
    pub status: Option<String>,
}

impl HookDef {
    /// A entrada nativa: `{matcher?, hooks:[{type:"command", command, timeout?, statusMessage?}]}`.
    pub fn entry(&self) -> Value {
        let mut hook = json!({"type": "command", "command": self.command});
        if let Some(t) = self.timeout {
            hook["timeout"] = json!(t);
        }
        if let Some(s) = &self.status {
            hook["statusMessage"] = json!(s);
        }
        let mut entry = json!({});
        if let Some(m) = &self.matcher {
            entry["matcher"] = json!(m);
        }
        entry["hooks"] = json!([hook]);
        entry
    }
}

pub fn hooks(root: &Path) -> Vec<HookDef> {
    let doc = read_json(&path(root));
    let Some(map) = doc["hooks"].as_object() else { return vec![] };
    let text = |v: &Value| v.as_str().map(String::from);
    map.iter()
        .map(|(id, h)| HookDef {
            id: id.clone(),
            event: text(&h["event"]).unwrap_or_default(),
            matcher: text(&h["matcher"]),
            command: text(&h["command"]).unwrap_or_default(),
            timeout: h["timeout"].as_u64(),
            status: text(&h["statusMessage"]),
        })
        .collect()
}

/// Pares `(lista, regra)` de `guardrails`, na ordem do mapa.
pub fn guardrails(root: &Path) -> Vec<(String, String)> {
    let doc = read_json(&path(root));
    let Some(map) = doc["guardrails"].as_object() else { return vec![] };
    map.iter()
        .flat_map(|(list, rules)| {
            rules.as_array().into_iter().flatten().map(move |r| (list.clone(), r.as_str().unwrap_or_default().to_string()))
        })
        .collect()
}

/// Servidores de `mcp` do mapa, como estão.
pub fn mcp_servers(root: &Path) -> Vec<(String, Value)> {
    let doc = read_json(&path(root));
    doc["mcp"].as_object().map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect()).unwrap_or_default()
}

/// O que o `apply` registrou como escrito por nós (`owned.<categoria>`).
pub fn owned(root: &Path, category: &str) -> Vec<Value> {
    read_json(&path(root))["owned"][category].as_array().cloned().unwrap_or_default()
}

/// A entrada de hook do nativo com mesmo evento, matcher e comando (a "mesma" entrada, mesmo que alterada).
pub fn hook_index(settings: &Value, event: &str, matcher: Option<&str>, command: &str) -> Option<usize> {
    settings["hooks"][event].as_array()?.iter().position(|e| {
        e["matcher"].as_str() == matcher && e["hooks"].as_array().is_some_and(|h| h.iter().any(|x| x["command"] == command))
    })
}

pub fn has_rule(settings: &Value, list: &str, rule: &str) -> bool {
    settings["permissions"][list].as_array().is_some_and(|l| l.iter().any(|r| r == rule))
}

/// Registro de dono de uma permissão: `"<lista>:<regra>"`.
pub fn rule_key(list: &str, rule: &str) -> String {
    format!("{list}:{rule}")
}
