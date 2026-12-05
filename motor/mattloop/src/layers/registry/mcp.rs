//! `apply` do MCP: `mcp.<nome>` do mapa vira servidor em `.mcp.json` (`mcpServers`).
use super::{acceptance::{Accepted, Gate}, Report};
use crate::base::json::{load_strict, read_json, write_atomic};
use crate::config::{self, MCP_FILE};
use serde_json::{json, Value};
use std::path::Path;

/// Prefixos comuns de segredo; valor com `${...}` é referência a variável e nunca é segredo.
const SECRET_PREFIXES: [&str; 9] = ["sk-", "ghp_", "gho_", "github_pat_", "xoxb-", "xoxp-", "AKIA", "AIza", "glpat-"];

fn looks_like_secret(s: &str) -> bool {
    if s.contains("${") {
        return false;
    }
    let t = s.trim();
    t.to_ascii_lowercase().starts_with("bearer ") || SECRET_PREFIXES.iter().any(|p| t.starts_with(p))
}

fn find_secret(v: &Value) -> bool {
    match v {
        Value::String(s) => looks_like_secret(s),
        Value::Array(a) => a.iter().any(find_secret),
        Value::Object(o) => o.values().any(find_secret),
        _ => false,
    }
}

fn validate(name: &str, def: &Value) -> Result<(), String> {
    if !def.is_object() {
        return Err(format!("{name}: a definição não é um objeto; não gravei"));
    }
    let has = |k: &str| def[k].as_str().is_some_and(|s| !s.is_empty());
    if has("url") && !has("type") {
        return Err(format!("{name}: `url` sem `type`; o Claude Code recusa. Acrescente \"type\": \"http\"; não gravei"));
    }
    if !has("url") && !has("command") {
        return Err(format!("{name}: precisa de `command` (stdio) ou `type` + `url` (http); não gravei"));
    }
    if find_secret(def) {
        return Err(format!("{name}: um valor parece token/segredo literal; use `${{VAR}}` (nunca commite segredo); não gravei"));
    }
    Ok(())
}

pub fn apply(root: &Path, owned: &mut Vec<Value>, accepted: &Accepted) -> Report {
    let map = read_json(&config::path(root));
    let Gate { kept: wanted, held, report: skipped } =
        accepted.gate(config::mcp_servers(root), |(n, _)| format!("mcp.{n}"), |(n, _)| owned.iter().any(|o| o == n.as_str()), &map);
    if wanted.is_empty() && owned.is_empty() {
        return skipped;
    }
    let file = root.join(MCP_FILE);
    let mut doc = match load_strict(&file) {
        Ok(d) => d,
        Err(e) => return vec![Err(e)],
    };
    let before = doc.clone();
    let (prev, mut out, mut now) = (std::mem::take(owned), skipped, Vec::<Value>::new());
    for old in prev.iter().filter_map(Value::as_str).filter(|o| !wanted.iter().any(|(n, _)| n == o) && !held.contains(&format!("mcp.{o}"))) {
        if doc.get_mut("mcpServers").and_then(Value::as_object_mut).is_some_and(|m| m.remove(old).is_some()) {
            out.push(Ok(format!("{old}: removido de {MCP_FILE} (saiu do mapa)")));
        }
    }
    for (name, def) in &wanted {
        let mine = prev.iter().any(|o| o == name.as_str());
        if let Err(e) = validate(name, def) {
            out.push(Err(e));
            if mine {
                now.push(json!(name));
            }
            continue;
        }
        if !doc["mcpServers"].is_object() {
            doc["mcpServers"] = json!({});
        }
        let servers = doc["mcpServers"].as_object_mut().expect("acabou de virar objeto");
        match servers.get(name) {
            Some(_) if !mine => {
                out.push(Ok(format!("{name}: não toquei, o servidor em {MCP_FILE} é do time (não está em `owned`)")));
                continue;
            }
            Some(cur) if cur == def => out.push(Ok(format!("{name}: sem mudança"))),
            Some(_) => {
                servers.insert(name.clone(), def.clone());
                out.push(Ok(format!("{name}: atualizado ({MCP_FILE})")));
            }
            None => {
                servers.insert(name.clone(), def.clone());
                out.push(Ok(format!("{name}: criado ({MCP_FILE})")));
            }
        }
        now.push(json!(name));
    }
    now.extend(prev.iter().filter(|o| o.as_str().is_some_and(|n| held.contains(&format!("mcp.{n}")))).cloned());
    *owned = now;
    if doc != before {
        if let Err(e) = write_atomic(&file, &doc) {
            out.push(Err(e));
        }
    }
    out
}
