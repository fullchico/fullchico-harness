//! `apply` dos guardrails: `guardrails.allow|ask|deny` do mapa vira regra em `permissions` de `.claude/settings.json`.
use super::core::acceptance::{Accepted, Split};
use super::core::check::{diverge, why};
use super::core::{map::set_owned, Applied, Item, Submodule};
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

pub struct Guardrails;

impl Submodule for Guardrails {
    fn kind(&self) -> &'static str {
        "guardrails"
    }

    /// O nome é `<lista>:<regra>`, com as duas partes não vazias.
    fn valid_id(&self, name: &str) -> bool {
        name.split_once(':').is_some_and(|(list, rule)| !list.is_empty() && !rule.is_empty())
    }

    /// A regra é o próprio id: o conteúdo existe se a regra está na lista do mapa.
    fn content_of(&self, map: &Value, name: &str) -> Value {
        match name.split_once(':') {
            Some((list, rule)) if map["guardrails"][list].as_array().is_some_and(|l| l.iter().any(|r| r == rule)) => json!(rule),
            _ => Value::Null,
        }
    }

    fn validate(&self, _root: &Path, _map: &Value, name: &str) -> Result<(), String> {
        let (list, rule) = name.split_once(':').unwrap_or_default();
        if !PERMISSION_LISTS.contains(&list) {
            return Err(format!("{list}: `{rule}` recusada: lista `{list}` desconhecida (use allow, ask ou deny); não gravei"));
        }
        valid_rule(rule).map_err(|why| format!("{list}: `{rule}` recusada: {why}; não gravei"))
    }

    fn apply(&self, root: &Path, map: &mut Value, accepted: &Accepted) -> Applied {
        let mut owned = config::owned(root, "permissions");
        let applied = apply_owned(root, &mut owned, accepted);
        set_owned(map, "permissions", owned);
        applied
    }

    fn check(&self, project: &Path, settings: &Value) -> Vec<Item> {
        let owned = config::owned(project, "permissions");
        let lacking: Vec<String> = config::guardrails(project)
            .into_iter()
            .filter(|(l, r)| !config::has_rule(settings, l, r))
            .map(|(l, r)| format!("{l}: {r}"))
            .collect();
        if lacking.is_empty() {
            return vec![];
        }
        vec![diverge("guardrails", "Guardrails", &format!("{}: {} (em {SETTINGS}).", why(!owned.is_empty(), "permissions"), lacking.join("; ")))]
    }
}

fn apply_owned(root: &Path, owned: &mut Vec<Value>, accepted: &Accepted) -> Applied {
    let map = read_json(&config::path(root));
    let Split { kept: wanted, held, report: skipped } = accepted.split(
        config::guardrails(root),
        |(l, r)| format!("guardrails.{}", config::rule_key(l, r)),
        |(l, r)| owned.iter().any(|o| o == config::rule_key(l, r).as_str()),
        &map,
    );
    let unaccepted = skipped.len();
    if wanted.is_empty() && owned.is_empty() {
        return Applied::new(skipped, unaccepted);
    }
    let file = root.join(SETTINGS);
    let mut doc = match load_strict(&file) {
        Ok(d) => d,
        Err(e) => return Applied::new(vec![Err(e)], unaccepted),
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
        if let Err(e) = Guardrails.validate(root, &map, &key) {
            out.push(Err(e));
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
    Applied::new(out, unaccepted)
}
