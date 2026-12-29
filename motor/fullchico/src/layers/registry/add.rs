//! `fullchico add <hook|gate|guardrail|agent|mcp|skill> ...`: uma peça do harness num comando só. Põe a peça no mapa, valida (nada é
//! gravado se o submódulo recusar), registra o aceite (a entrevista com o dono é o aceite) e materializa nos arquivos nativos.
use super::core::{acceptance, apply, find, map};
use serde_json::{json, Value};
use std::io::Read;
use std::path::Path;

const USAGE: &str = "uso: fullchico add hook|gate|agent|mcp|skill|handoff <nome>  (JSON no stdin)\n     fullchico add guardrail <deny|ask|allow> <regra>";

pub fn run(root: &Path, args: &[String]) -> i32 {
    let (kind, id, put): (&str, String, Box<dyn Fn(&mut Value)>) = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["guardrail", list, rule] => {
            let (list, rule) = (list.to_string(), rule.to_string());
            (
                "guardrails",
                format!("guardrails.{list}:{rule}"),
                Box::new(move |doc: &mut Value| {
                    if !doc["guardrails"][&list].is_array() {
                        doc["guardrails"][&list] = json!([]);
                    }
                    let l = doc["guardrails"][&list].as_array_mut().expect("lista criada acima");
                    if !l.iter().any(|r| r == &rule) {
                        l.push(json!(rule));
                    }
                }),
            )
        }
        [k @ ("hook" | "gate" | "agent" | "mcp" | "skill" | "handoff"), name] => {
            let mut text = String::new();
            let _ = std::io::stdin().read_to_string(&mut text);
            let mut content: Value = match serde_json::from_str(&text) {
                Ok(v) => v,
                Err(e) => {
                    eprintln!("JSON inválido no stdin: {e}");
                    return 2;
                }
            };
            if k == "handoff" {
                let Some(object) = content.as_object_mut() else {
                    eprintln!("handoff exige um objeto JSON");
                    return 2;
                };
                let Some(agent) = object.remove("agent") else {
                    eprintln!("handoff exige o campo agent");
                    return 2;
                };
                object.insert("source".into(), json!("local"));
                object.insert("handoff".into(), agent);
            }
            if k == "gate" {
                content = match super::gates::compile(name, &content) {
                    Ok(hook) => hook,
                    Err(why) => {
                        eprintln!("{name}: {why}; não gravei");
                        return 1;
                    }
                };
            }
            let kind = match k {
                "hook" | "gate" => "hooks",
                "agent" => "agents",
                "mcp" => "mcp",
                _ => "skills",
            };
            let name = if k == "gate" { format!("{}{name}", super::gates::PREFIX) } else { name.to_string() };
            (
                kind,
                format!("{kind}.{name}"),
                Box::new(move |doc: &mut Value| {
                    if !doc[kind].is_object() {
                        doc[kind] = json!({});
                    }
                    doc[kind][&name] = content.clone();
                }),
            )
        }
        _ => {
            eprintln!("{USAGE}");
            return 2;
        }
    };
    let Some(sub) = find(kind) else { return 2 };
    let name = id.split_once('.').map(|(_, n)| n.to_string()).unwrap_or_default();
    if name.is_empty() || name != name.trim() || !sub.valid_id(&name) {
        eprintln!("nome fora do formato: {id}");
        return 2;
    }
    let mut doc = match map::load(root) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    put(&mut doc);
    if let Err(why) = sub.validate(root, &doc, &name) {
        eprintln!("{why}");
        return 1;
    }
    let content = sub.content_of(&doc, &name);
    let decision = match acceptance::decisions(&json!({"decisions": [{"id": id, "answer": "yes", "content": content}]})) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("{e}");
            return 2;
        }
    };
    if let Err(e) = map::write(root, &doc).and_then(|_| acceptance::save(root, decision).map(|_| ())) {
        eprintln!("{e}");
        return 1;
    }
    apply::run(root)
}
