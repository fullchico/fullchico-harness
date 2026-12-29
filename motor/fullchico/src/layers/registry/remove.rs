//! `fullchico remove <hook|gate|agent|mcp|skill> <nome>` e `remove guardrail <lista> <regra>`: tira a peça do mapa e dos arquivos
//! nativos que o motor escreveu (o `apply` poda gancho, regra e MCP; o arquivo gerado do agente é apagado aqui). O que o dono
//! escreveu à mão e a skill instalada ficam como estão.
use super::core::{acceptance, apply, find, map};
use crate::config;
use serde_json::json;
use std::path::Path;

const USAGE: &str = "uso: fullchico remove hook|gate|agent|mcp|skill|handoff <nome>\n     fullchico remove guardrail <deny|ask|allow> <regra>";

pub fn run(root: &Path, args: &[String]) -> i32 {
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let (kind, name, guard): (&str, String, Option<(String, String)>) = match words[..] {
        ["guardrail", list, rule] => ("guardrails", format!("{list}:{rule}"), Some((list.to_string(), rule.to_string()))),
        [k @ ("hook" | "gate" | "agent" | "mcp" | "skill" | "handoff"), name] => (
            match k {
                "hook" | "gate" => "hooks",
                "agent" => "agents",
                "mcp" => "mcp",
                _ => "skills",
            },
            if k == "gate" { format!("{}{name}", super::gates::PREFIX) } else { name.to_string() },
            None,
        ),
        _ => {
            eprintln!("{USAGE}");
            return 2;
        }
    };
    let mut doc = match map::load(root) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    if kind == "agents" {
        let handoffs = doc["skills"].as_object().into_iter().flatten()
            .filter(|(_, definition)| definition["handoff"] == name.as_str())
            .map(|(skill, _)| skill.as_str()).collect::<Vec<_>>();
        if !handoffs.is_empty() {
            eprintln!("{name}: remova ou atualize os handoffs que usam o agente: {}", handoffs.join(", "));
            return 1;
        }
    }
    let found = match &guard {
        Some((list, rule)) => doc["guardrails"][list].as_array_mut().is_some_and(|l| {
            let n = l.len();
            l.retain(|r| r != rule);
            l.len() != n
        }),
        None => doc[kind].as_object_mut().is_some_and(|o| o.remove(&name).is_some()),
    };
    if !found {
        eprintln!("{kind}.{name} não está no mapa; nada a remover");
        return 1;
    }
    if find(kind).is_none() {
        return 2;
    }
    let decision = match acceptance::decisions(&json!({"decisions": [{"id": format!("{kind}.{name}"), "answer": "no"}]})) {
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
    if kind == "agents" {
        let file = root.join(format!(".claude/agents/{name}.md"));
        match std::fs::read_to_string(&file) {
            Ok(t) if t.contains(config::MARK) => match std::fs::remove_file(&file) {
                Ok(()) => println!("{name}: removido de .claude/agents/ (saiu do mapa)"),
                Err(e) => eprintln!("{name}: não consegui apagar {}: {e}", file.display()),
            },
            Ok(_) => println!("{name}: o arquivo em .claude/agents/ não é gerado pelo motor; não toquei"),
            Err(_) => {}
        }
    }
    if kind == "agents" {
        if let Err(err) = super::codex_contracts::remove_agent(root, &name) {
            eprintln!("{err}");
            return 1;
        }
    }
    if kind == "skills" {
        if let Err(err) = super::skills::remove_generated(root, &name) {
            eprintln!("{err}");
            return 1;
        }
    }
    apply::run(root)
}
