//! Fluxo (camada 3), ticket 01: monta a pauta de instalação do fluxo do Matt a partir do índice da análise
//! e grava o contrato `flow.json`. Só lê o projeto; quem entrevista e remove é a skill `flow`.
use super::analysis::matt_setup_done;
use super::contract::{self, item};
use serde_json::Value;
use std::path::Path;

const FILE: &str = "flow.json";
/// Ordem da pauta por tipo de sinal e o título de cada item.
const TYPES: [(&str, &str); 6] = [
    ("instructions", "Instruções de processo concorrente em CLAUDE.md/AGENTS.md"),
    ("commands", "Skills e comandos do processo concorrente"),
    ("hooks", "Ganchos que exigem o processo concorrente"),
    ("ci", "Passos de CI do processo concorrente"),
    ("artifacts", "Artefatos do processo concorrente"),
    ("plugins", "Plugins e servidores MCP do processo concorrente"),
];

pub fn agenda(root: &Path, a: &Value) -> Vec<Value> {
    let mut out = vec![];
    // Sem 2 tipos de sinal não é processo concorrente: não há pauta de remoção.
    let competing = a["process"]["competing"].as_bool().unwrap_or(false);
    let signals: Vec<&Value> = a["process"]["signals"].as_array().into_iter().flatten().filter(|_| competing).collect();
    for (kind, title) in TYPES {
        let of: Vec<String> = signals.iter().filter(|s| s["type"] == kind).map(|s| format!("{} ({})", s["path"].as_str().unwrap_or(""), s["excerpt"].as_str().unwrap_or(""))).collect();
        if of.is_empty() {
            continue;
        }
        let mut evidence = of.join("; ");
        if kind == "artifacts" {
            evidence.push_str(". Decisão: manter como histórico; há trabalho em andamento?");
        }
        out.push(item(&format!("process.{kind}"), "process", title, &evidence, None));
    }
    let claude_md = std::fs::read_to_string(root.join("CLAUDE.md")).unwrap_or_default();
    if !matt_setup_done(root, &claude_md) {
        out.push(item("setup", "setup", "Setup do Matt não feito", "Falta docs/agents/issue-tracker.md ou o bloco `## Agent skills` no CLAUDE.md.", Some("setup-matt-pocock-skills")));
    }
    out
}

/// `mattloop flow [pasta] [--json] [--save]`.
pub fn run(args: &[String]) -> i32 {
    let flag = |f: &str| args.iter().any(|a| a == f);
    let cx = match contract::context(args) {
        Ok(c) => c,
        Err(code) => return code,
    };
    let items = agenda(&cx.root, &cx.analysis);
    if flag("--save") {
        let ids: Vec<&str> = items.iter().filter_map(|i| i["id"].as_str()).collect();
        return contract::save(&cx, FILE, &ids, &["applied", "removed"], false);
    }
    contract::print(&cx, FILE, &items, flag("--json"), "nada a instalar");
    0
}
