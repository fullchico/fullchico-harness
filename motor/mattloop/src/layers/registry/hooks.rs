//! `apply` dos ganchos: `hooks.<id>` do mapa vira entrada em `.claude/settings.json` `hooks.<evento>[]`.
use super::{acceptance::{Accepted, Gate}, Report};
use crate::base::json::{load_strict, read_json, write_atomic};
use crate::config::{self, HookDef, HOOK_EVENTS, SETTINGS};
use serde_json::{json, Value};
use std::path::Path;

fn record(d: &HookDef) -> Value {
    let mut r = json!({"id": d.id, "event": d.event});
    if let Some(m) = &d.matcher {
        r["matcher"] = json!(m);
    }
    r["command"] = json!(d.command);
    r
}

fn identity(r: &Value) -> (String, Option<String>, String) {
    let s = |k: &str| r[k].as_str().map(String::from);
    (s("event").unwrap_or_default(), s("matcher"), s("command").unwrap_or_default())
}

/// Tira do nativo a entrada que escrevemos (evento, matcher, comando); `false` se não está mais lá.
fn remove_native(doc: &mut Value, (event, matcher, command): &(String, Option<String>, String)) -> bool {
    let Some(i) = config::hook_index(doc, event, matcher.as_deref(), command) else { return false };
    let list = doc["hooks"][event.as_str()].as_array_mut().expect("índice veio de um array");
    list.remove(i);
    if list.is_empty() {
        doc["hooks"].as_object_mut().map(|h| h.remove(event));
    }
    if doc["hooks"].as_object().is_some_and(|h| h.is_empty()) {
        doc.as_object_mut().map(|d| d.remove("hooks"));
    }
    true
}

fn validate(d: &HookDef) -> Result<(), String> {
    if !HOOK_EVENTS.contains(&d.event.as_str()) {
        return Err(format!("{}: evento `{}` inválido; não gravei. Eventos válidos: {}", d.id, d.event, HOOK_EVENTS.join(", ")));
    }
    if d.command.trim().is_empty() {
        return Err(format!("{}: sem `command` no mapa; não gravei", d.id));
    }
    Ok(())
}

pub fn apply(root: &Path, owned: &mut Vec<Value>, accepted: &Accepted) -> Report {
    let map = read_json(&config::path(root));
    let Gate { kept: defs, held, report: skipped } =
        accepted.gate(config::hooks(root), |d| format!("hooks.{}", d.id), |d| owned.iter().any(|o| o["id"] == d.id.as_str()), &map);
    let is_held = |o: &Value| held.contains(&format!("hooks.{}", o["id"].as_str().unwrap_or_default()));
    if defs.is_empty() && owned.is_empty() {
        return skipped;
    }
    let file = root.join(SETTINGS);
    let mut doc = match load_strict(&file) {
        Ok(d) => d,
        Err(e) => return vec![Err(e)],
    };
    let before = doc.clone();
    let (prev, mut out, mut now) = (std::mem::take(owned), skipped, Vec::<Value>::new());
    for old in prev.iter().filter(|o| !defs.iter().any(|d| o["id"] == d.id.as_str()) && !is_held(o)) {
        let id = old["id"].as_str().unwrap_or("?");
        out.push(Ok(if remove_native(&mut doc, &identity(old)) {
            format!("{id}: removido de {SETTINGS} (saiu do mapa)")
        } else {
            format!("{id}: saiu do mapa, mas a entrada já não está em {SETTINGS} (ou foi alterada à mão); não toquei")
        }));
    }
    for d in &defs {
        let mine = prev.iter().find(|o| o["id"] == d.id.as_str());
        if let Err(e) = validate(d) {
            out.push(Err(e));
            now.extend(mine.cloned());
            continue;
        }
        if let Some(old) = mine.filter(|o| identity(o) != identity(&record(d))) {
            remove_native(&mut doc, &identity(old));
        }
        let owner = mine.is_some_and(|o| identity(o) == identity(&record(d)));
        let entry = d.entry();
        let idx = config::hook_index(&doc, &d.event, d.matcher.as_deref(), &d.command);
        let same = idx.is_some_and(|i| doc["hooks"][d.event.as_str()][i] == entry);
        match (idx, same, owner) {
            (Some(_), _, false) => out.push(Ok(format!("{}: não toquei, a entrada em {SETTINGS} é do time (não está em `owned`)", d.id))),
            (Some(_), true, true) => out.push(Ok(format!("{}: sem mudança", d.id))),
            (Some(i), false, true) => {
                doc["hooks"][d.event.as_str()][i] = entry;
                out.push(Ok(format!("{}: atualizado ({SETTINGS})", d.id)));
            }
            (None, _, _) => {
                if !doc["hooks"].is_object() && !doc["hooks"].is_null() || !doc["hooks"][d.event.as_str()].is_array() && !doc["hooks"][d.event.as_str()].is_null() {
                    out.push(Err(format!("{}: `hooks` em {SETTINGS} não tem o formato esperado; não gravei", d.id)));
                    continue;
                }
                if !doc["hooks"].is_object() {
                    doc["hooks"] = json!({});
                }
                if !doc["hooks"][d.event.as_str()].is_array() {
                    doc["hooks"][d.event.as_str()] = json!([]);
                }
                doc["hooks"][d.event.as_str()].as_array_mut().expect("acabou de virar array").push(entry);
                out.push(Ok(format!("{}: criado ({SETTINGS})", d.id)));
            }
        }
        if owner || idx.is_none() {
            now.push(record(d));
        }
    }
    now.extend(prev.iter().filter(|o| is_held(o)).cloned());
    *owned = now;
    if doc != before {
        if let Err(e) = write_atomic(&file, &doc) {
            out.push(Err(e));
        }
    }
    out
}
