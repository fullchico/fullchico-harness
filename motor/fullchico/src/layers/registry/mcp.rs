//! `apply` do MCP: `mcp.<nome>` do mapa vira servidor em `.mcp.json` (`mcpServers`).
use super::core::acceptance::{Accepted, Split};
use super::core::check::{diverge, why};
use super::core::{map::set_owned, Applied, Item, Submodule};
use crate::base::json::{load_strict, read_json, write_atomic};
use crate::config::{self, MCP_FILE};
use serde_json::{json, Value};
use std::path::Path;

/// Prefixos comuns de segredo; valor com `${...}` é referência a variável e nunca é segredo.
const SECRET_PREFIXES: [&str; 9] = ["sk-", "ghp_", "gho_", "github_pat_", "xoxb-", "xoxp-", "AKIA", "AIza", "glpat-"];

pub(super) fn looks_like_secret(s: &str) -> bool {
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

pub struct Mcp;

impl Submodule for Mcp {
    fn kind(&self) -> &'static str {
        "mcp"
    }

    fn content_of(&self, map: &Value, name: &str) -> Value {
        map["mcp"][name].clone()
    }

    fn validate(&self, _root: &Path, map: &Value, name: &str) -> Result<(), String> {
        let def = &map["mcp"][name];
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

    fn apply(&self, root: &Path, map: &mut Value, accepted: &Accepted) -> Applied {
        let mut owned = config::owned(root, "mcp");
        let applied = apply_owned(root, &mut owned, accepted);
        set_owned(map, "mcp", owned);
        applied
    }

    fn check(&self, project: &Path, _settings: &Value) -> Vec<Item> {
        let (mut out, native, owned) = (vec![], read_json(&project.join(MCP_FILE)), config::owned(project, "mcp"));
        for (name, def) in config::mcp_servers(project) {
            let mine = owned.iter().any(|o| o == name.as_str());
            let cur = &native["mcpServers"][name.as_str()];
            if cur.is_null() || (mine && *cur != def) {
                out.push(diverge(&format!("mcp.{name}"), &format!("Servidor MCP {name}"), &why(mine, MCP_FILE)));
            }
        }
        out
    }
}

fn apply_owned(root: &Path, owned: &mut Vec<Value>, accepted: &Accepted) -> Applied {
    let map = read_json(&config::path(root));
    let Split { kept: wanted, held, report: skipped } =
        accepted.split(config::mcp_servers(root), |(n, _)| format!("mcp.{n}"), |(n, _)| owned.iter().any(|o| o == n.as_str()), &map);
    let unaccepted = skipped.len();
    if wanted.is_empty() && owned.is_empty() {
        return Applied::new(skipped, unaccepted);
    }
    let file = root.join(MCP_FILE);
    let mut doc = match load_strict(&file) {
        Ok(d) => d,
        Err(e) => return Applied::new(vec![Err(e)], unaccepted),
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
        if let Err(e) = Mcp.validate(root, &map, name) {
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
    Applied::new(out, unaccepted)
}
