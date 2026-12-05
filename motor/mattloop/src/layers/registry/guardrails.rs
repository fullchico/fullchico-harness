//! `apply` dos guardrails: `guardrails.allow|ask|deny` do mapa vira regra em `permissions` de `.claude/settings.json`.
use super::{acceptance::{Accepted, Gate}, Report};
use crate::base::json::{load_strict, read_json, write_atomic};
use crate::config::{self, PERMISSION_LISTS, SETTINGS};
use serde_json::{json, Value};
use std::path::Path;

const TOOLS: [&str; 14] = [
    "Bash", "Read", "Edit", "Write", "MultiEdit", "NotebookEdit", "Glob", "Grep", "WebFetch", "WebSearch", "Agent", "Task", "Skill",
    "TodoWrite",
];

/// Sintaxe do checklist: `Ferramenta(especificador)`, `Ferramenta` pura, ou `mcp__servidor[__ferramenta]` sem parênteses.
fn valid_rule(rule: &str) -> Result<(), String> {
    if rule.trim().is_empty() || rule != rule.trim() {
        return Err("regra vazia ou com espaço nas pontas".into());
    }
    if let Some(mcp) = rule.strip_prefix("mcp__") {
        return if !mcp.is_empty() && !rule.contains(['(', ')']) { Ok(()) } else { Err("regra MCP é `mcp__<servidor>__<ferramenta>`, sem parênteses".into()) };
    }
    let (tool, rest) = rule.split_once('(').map_or((rule, None), |(t, r)| (t, Some(r)));
    if !TOOLS.contains(&tool) {
        return Err(format!("ferramenta `{tool}` desconhecida (use {})", TOOLS.join(", ")));
    }
    match rest {
        None => Ok(()),
        Some(r) if r.len() > 1 && r.ends_with(')') => Ok(()),
        Some(_) => Err("a regra precisa terminar em `)` e ter um especificador".into()),
    }
}

pub fn apply(root: &Path, owned: &mut Vec<Value>, accepted: &Accepted) -> Report {
    let map = read_json(&config::path(root));
    let Gate { kept: wanted, held, report: skipped } = accepted.gate(
        config::guardrails(root),
        |(l, r)| format!("guardrails.{}", config::rule_key(l, r)),
        |(l, r)| owned.iter().any(|o| o == config::rule_key(l, r).as_str()),
        &map,
    );
    if wanted.is_empty() && owned.is_empty() {
        return skipped;
    }
    let file = root.join(SETTINGS);
    let mut doc = match load_strict(&file) {
        Ok(d) => d,
        Err(e) => return vec![Err(e)],
    };
    let before = doc.clone();
    let (prev, mut out, mut now) = (std::mem::take(owned), skipped, Vec::<Value>::new());
    for old in &prev {
        let key = old.as_str().unwrap_or_default();
        if held.contains(&format!("guardrails.{key}")) {
            now.push(old.clone());
            continue;
        }
        let Some((list, rule)) = key.split_once(':') else { continue };
        if wanted.iter().any(|(l, r)| config::rule_key(l, r) == key) {
            continue;
        }
        let arr = doc.get_mut("permissions").and_then(|p| p.get_mut(list)).and_then(Value::as_array_mut);
        if let Some(arr) = arr.filter(|a| a.iter().any(|r| r == rule)) {
            arr.retain(|r| r != rule);
            out.push(Ok(format!("{rule}: removido de permissions.{list} (saiu do mapa)")));
        }
    }
    for (list, rule) in &wanted {
        let key = config::rule_key(list, rule);
        let mine = prev.iter().any(|o| o == key.as_str());
        let check = if PERMISSION_LISTS.contains(&list.as_str()) { valid_rule(rule) } else { Err(format!("lista `{list}` desconhecida (use allow, ask ou deny)")) };
        if let Err(why) = check {
            out.push(Err(format!("{list}: `{rule}` recusada: {why}; não gravei")));
            if mine {
                now.push(json!(key));
            }
            continue;
        }
        if config::has_rule(&doc, list, rule) {
            out.push(Ok(if mine { format!("{rule}: sem mudança") } else { format!("{rule}: não toquei, a regra em permissions.{list} é do time (não está em `owned`)") }));
            if mine {
                now.push(json!(key));
            }
            continue;
        }
        if !doc["permissions"].is_object() {
            doc["permissions"] = json!({});
        }
        if !doc["permissions"][list.as_str()].is_array() {
            doc["permissions"][list.as_str()] = json!([]);
        }
        doc["permissions"][list.as_str()].as_array_mut().expect("acabou de virar array").push(json!(rule));
        out.push(Ok(format!("{rule}: criado em permissions.{list}")));
        now.push(json!(key));
    }
    *owned = now;
    if doc != before {
        if let Err(e) = write_atomic(&file, &doc) {
            out.push(Err(e));
        }
    }
    out
}
