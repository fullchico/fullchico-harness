//! Scan (camada 3), ticket 01: monta a pauta a partir da análise do projeto e grava o contrato `scan.json`.
//! Só lê o projeto; quem entrevista e julga é a skill `scan`.
use super::contract::{self, item};
use crate::base::imports::with_imports;
use crate::base::json::read_json;
use crate::base::word::has_word;
use serde_json::Value;
use std::path::Path;

const LONG_CLAUDE: usize = 200;
const HIGH_DEGREE: u64 = 20;
const SCRIPTS: [&str; 4] = ["test", "typecheck", "lint", "dev"];

const FILE: &str = "scan.json";

/// Nomes de script `test`/`typecheck`/`lint`/`dev` presentes na análise.
fn script_names(a: &Value) -> Vec<&'static str> {
    let all: Vec<&Value> = a["scripts"].as_object().map(|m| m.values().collect()).unwrap_or_default();
    SCRIPTS.into_iter().filter(|n| all.iter().any(|s| s.get(*n).is_some_and(|v| !v.is_null()))).collect()
}

fn claude_items(root: &Path, a: &Value) -> Vec<Value> {
    let mut out = vec![];
    let names = script_names(a);
    // CLAUDE.md da raiz ou, na falta, o `.claude/CLAUDE.md`.
    let claude = std::fs::read_to_string(root.join("CLAUDE.md")).or_else(|_| std::fs::read_to_string(root.join(".claude/CLAUDE.md")));
    match claude {
        Err(_) => out.push(item("claude.missing", "claude", "CLAUDE.md ausente", "Não há CLAUDE.md na raiz.", None)),
        Ok(own) => {
            let text = with_imports(root, &own);
            if !names.is_empty() && !names.iter().any(|n| has_word(&text, n)) {
                out.push(item("claude.commands", "claude", "CLAUDE.md sem comandos de rodar/testar", &format!("Scripts do projeto: {}; nenhum aparece no texto.", names.join(", ")), None));
            }
            let lines = text.lines().count();
            if lines > LONG_CLAUDE {
                out.push(item("claude.long", "claude", "CLAUDE.md grande demais", &format!("{lines} linhas (limite {LONG_CLAUDE})."), None));
            }
            if root.join("AGENTS.md").is_file() && !text.contains("AGENTS.md") {
                out.push(item("claude.agents", "claude", "CLAUDE.md não cita o AGENTS.md", "AGENTS.md existe e o CLAUDE.md não o menciona.", None));
            }
        }
    }
    let settings = read_json(&root.join(".claude/settings.json"));
    let allow: Vec<&str> = settings["permissions"]["allow"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    let checks = names.iter().any(|n| matches!(*n, "test" | "typecheck" | "lint"));
    if checks && !allow.iter().any(|p| ["test", "typecheck", "tsc", "lint"].iter().any(|k| has_word(p, k))) {
        out.push(item("claude.permissions", "claude", "permissions.allow sem comando de teste/tipos", "O .claude/settings.json não libera nenhum comando de teste ou tipos.", None));
    }
    for f in a["findings"].as_array().into_iter().flatten().filter(|f| f["id"] == "project.broken-ref" && f["ok"] == false) {
        out.push(item("claude.broken-ref", "claude", "Referência quebrada em instruções do projeto", f["detail"].as_str().unwrap_or(""), None));
    }
    out
}

fn architecture_item(a: &Value) -> Option<Value> {
    let g = &a["graph"];
    let cycles: Vec<&str> = g["cycles"].as_array().into_iter().flatten().filter_map(Value::as_str).take(3).collect();
    let central: Vec<&Value> = g["central"].as_array().into_iter().flatten().filter(|c| c["degree"].as_u64().unwrap_or(0) >= HIGH_DEGREE).take(5).collect();
    if cycles.is_empty() && central.is_empty() {
        return None;
    }
    let mut ev = vec![];
    if !cycles.is_empty() {
        ev.push(format!("Ciclos: {}", cycles.join(" | ")));
    }
    if !central.is_empty() {
        let c: Vec<String> = central.iter().map(|c| format!("{} ({}, grau {})", c["label"].as_str().unwrap_or(""), c["file"].as_str().unwrap_or(""), c["degree"])).collect();
        ev.push(format!("Centrais: {}", c.join("; ")));
    }
    Some(item("architecture", "architecture", "Oportunidades de arquitetura", &ev.join(". "), Some("improve-codebase-architecture")))
}

/// A pauta, em ordem: claude, domain, architecture, demand (o setup do Matt vive no `flow`).
pub fn agenda(root: &Path, a: &Value) -> Vec<Value> {
    let mut out = vec![];
    out.extend(claude_items(root, a));
    let (glossary, adr) = (root.join("GLOSSARY.md").is_file(), root.join("docs/adr").is_dir());
    if !glossary || !adr {
        let mut miss = vec![];
        if !glossary {
            miss.push("GLOSSARY.md");
        }
        if !adr {
            miss.push("docs/adr/");
        }
        out.push(item("domain", "domain", "Domínio sem glossário/ADR", &format!("Falta: {}.", miss.join(", ")), Some("grill-with-docs")));
    }
    out.extend(architecture_item(a));
    for f in a["findings"].as_array().into_iter().flatten().filter(|f| f["ok"] == false) {
        let id = f["id"].as_str().unwrap_or("");
        if id.starts_with("project.script.fake.") || matches!(id, "project.ci" | "project.script.test" | "project.script.typecheck" | "project.script.lint") {
            let ev = format!("{} {}", f["detail"].as_str().unwrap_or(""), f["fix"].as_str().unwrap_or(""));
            out.push(item(&format!("demand.{id}"), "demand", f["title"].as_str().unwrap_or(id), ev.trim(), None));
        }
    }
    out
}

/// O contrato gravado, se existir, for legível e do `head` atual.
pub fn load_fresh(root: &Path) -> Option<Value> {
    contract::load_fresh(root, FILE)
}

/// `fullchico scan [pasta] [--json] [--save]`.
pub fn run(args: &[String]) -> i32 {
    let flag = |f: &str| args.iter().any(|a| a == f);
    let cx = match contract::context(args) {
        Ok(c) => c,
        Err(code) => return code,
    };
    if cx.analysis["process"]["competing"].as_bool().unwrap_or(false) && crate::base::flow::decided_on(&cx.root).is_none() {
        eprintln!("há processo concorrente sem flow.json atual: rode o fluxo primeiro (`fullchico flow`)");
    }
    let items = agenda(&cx.root, &cx.analysis);
    if flag("--save") {
        let ids: Vec<&str> = items.iter().filter_map(|i| i["id"].as_str()).collect();
        return contract::save(&cx, FILE, &ids, &["applied"], true);
    }
    contract::print(&cx, FILE, &items, flag("--json"), "nada a organizar");
    0
}
