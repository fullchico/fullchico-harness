//! Análise do projeto: grafo do `graphify` (opcional) e o contrato `analysis.json` que o scan e o radar leem.
use crate::base::finding::{Finding, Level};
use crate::base::json::write_atomic;
use crate::base::{exec, git};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

const GRAPH_TIMEOUT: Duration = Duration::from_secs(600);
const CYCLES_TIMEOUT: Duration = Duration::from_secs(60);
const CENTRAL: usize = 15;
const MAX_CYCLES: usize = 20;
/// Pastas de ferramenta e geradas: seus arquivos não contam como centrais.
const NOISE: [&str; 9] = [".claude/", ".agents/", ".codex/", ".conductor/", "node_modules/", "dist/", "build/", "vendor/", "graphify-out/"];
const GRAPH_REL: &str = "graphify-out/graph.json";

pub fn contract_path(root: &Path) -> Option<PathBuf> {
    git::common_dir(root).map(|d| d.join("fullchico/analysis.json"))
}

/// O contrato gravado, se existir e for legível.
pub fn load(root: &Path) -> Option<Value> {
    let v: Value = serde_json::from_str(&std::fs::read_to_string(contract_path(root)?).ok()?).ok()?;
    v.is_object().then_some(v)
}

/// `{stack, signals}` a partir dos achados de sinais.
pub fn signals_of(findings: &[Finding]) -> Value {
    let (mut stack, mut sig) = ("desconhecida", vec![]);
    for f in findings {
        if f.id == "project.stack" && f.ok {
            stack = "js";
        } else if let Some(n) = f.id.strip_prefix("project.signal.") {
            sig.push(n.to_string());
        }
    }
    json!({"stack": stack, "signals": sig})
}

fn on_path(program: &str) -> bool {
    exec::on_path(program)
}

/// Garante `graphify-out/` no `.git/info/exclude` (local; nunca no `.gitignore` do projeto).
fn ensure_excluded(root: &Path) {
    let Some(file) = git::common_dir(root).map(|d| d.join("info/exclude")) else { return };
    let text = std::fs::read_to_string(&file).unwrap_or_default();
    if text.lines().any(|l| l.trim() == "graphify-out/") {
        return;
    }
    let sep = if text.is_empty() || text.ends_with('\n') { "" } else { "\n" };
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(&file, format!("{text}{sep}graphify-out/\n"));
}

fn node_id(v: &Value) -> String {
    v.as_str().map(String::from).unwrap_or_else(|| v.to_string())
}

/// Os `limit` nós de maior grau do `graph.json` (sem nós de pacote externo, sem `source_file`) e as contagens de nós e arestas.
fn rank(root: &Path, limit: usize) -> Option<(usize, usize, Vec<Value>)> {
    let g: Value = serde_json::from_str(&std::fs::read_to_string(root.join(GRAPH_REL)).ok()?).ok()?;
    let nodes = g["nodes"].as_array()?;
    let empty = vec![];
    let edges = g["links"].as_array().or_else(|| g["edges"].as_array()).unwrap_or(&empty);
    let mut degree: HashMap<String, usize> = HashMap::new();
    for e in edges {
        for end in ["source", "target"] {
            *degree.entry(node_id(&e[end])).or_default() += 1;
        }
    }
    let mut ranked: Vec<(usize, String, String)> = nodes
        .iter()
        .filter_map(|n| {
            let file = n["source_file"].as_str().filter(|f| !f.is_empty())?;
            let rel = file.trim_start_matches("./");
            if NOISE.iter().any(|p| rel.starts_with(p)) {
                return None;
            }
            let label = n["label"].as_str().map(String::from).unwrap_or_else(|| node_id(&n["id"]));
            Some((degree.get(&node_id(&n["id"])).copied().unwrap_or(0), label, file.to_string()))
        })
        .collect();
    ranked.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    let central = ranked.into_iter().take(limit).map(|(d, l, f)| json!({"label": l, "file": f, "degree": d})).collect();
    Some((nodes.len(), edges.len(), central))
}

/// Os rótulos dos `limit` nós mais centrais do grafo local (vazio sem grafo legível); não roda o `graphify`.
pub fn central_labels(root: &Path, limit: usize) -> Vec<String> {
    let central = rank(root, limit).map(|r| r.2).unwrap_or_default();
    central.iter().filter_map(|c| c["label"].as_str().map(String::from)).collect()
}

/// Resumo do `graph.json`: nós, arestas e os 15 nós de maior grau.
fn summarize(root: &Path) -> Option<Value> {
    let (nodes, edges, central) = rank(root, CENTRAL)?;
    let graph = root.join(GRAPH_REL);
    let cycles: Vec<String> = exec::capture(root, "graphify", &["cycles", "--graph", &graph.to_string_lossy()], CYCLES_TIMEOUT)
        // só as linhas de ciclo ("1. a -> b -> a"), sem o cabeçalho "Import cycles (N found):"
        .map(|t| t.lines().map(str::trim).filter(|l| l.split_once(". ").is_some_and(|(n, _)| n.parse::<u32>().is_ok())).take(MAX_CYCLES).map(String::from).collect())
        .unwrap_or_default();
    Some(json!({"path": GRAPH_REL, "nodes": nodes, "edges": edges, "central": central, "cycles": cycles}))
}

/// Roda o `graphify` (só código, sem LLM nem rede). Devolve o resumo e os achados de ausência/falha.
pub fn graph(root: &Path) -> (Option<Value>, Vec<Finding>) {
    if !on_path("graphify") {
        let f = Finding::new("machine.graphify", Level::Recommended, false, "graphify ausente", "Sem o grafo, a análise sai sem relações entre componentes.", "uv tool install graphifyy");
        return (None, vec![f]);
    }
    ensure_excluded(root);
    std::env::set_var("GRAPHIFY_BACKEND", "none");
    let ran = exec::capture(root, "graphify", &["update", &root.to_string_lossy()], GRAPH_TIMEOUT).is_some();
    match ran.then(|| summarize(root)).flatten() {
        Some(g) => (Some(g), vec![Finding::new("machine.graphify", Level::Recommended, true, "graphify instalado", "", "")]),
        None => {
            let f = Finding::new("machine.graphify", Level::Recommended, false, "graphify não gerou o grafo", "`graphify update` falhou, estourou o prazo ou não deixou graph.json.", "Rode `graphify update .` na raiz e veja o erro.");
            (None, vec![f])
        }
    }
}

/// Monta o contrato e o grava de forma atômica fora do git. Devolve o documento e onde foi gravado.
pub fn write(root: &Path, findings: &[Finding], graph: Option<Value>) -> (Value, Option<PathBuf>) {
    let pkg = std::fs::read_to_string(root.join("package.json")).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok());
    let (mut workspaces, mut scripts) = (vec![], Map::new());
    for (label, p) in pkg.iter().flat_map(|p| super::signals::workspace_packages(root, p)) {
        scripts.insert(label.clone(), p["scripts"].clone());
        workspaces.push(label);
    }
    let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let doc = json!({
        "version": 1, "generated_at": at, "head": git::head(root), "root": root.to_string_lossy(),
        "findings": findings, "signals": signals_of(findings),
        "workspaces": workspaces, "scripts": scripts, "graph": graph, "process": super::process::detect(root).to_json(),
    });
    let path = contract_path(root).filter(|p| write_atomic(p, &doc).is_ok());
    (doc, path)
}
