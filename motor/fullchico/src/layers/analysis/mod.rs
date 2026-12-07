//! Análise (camada 2): levantamento do projeto — stack, sinais, scripts, processo concorrente, referências e grafo. Escreve o
//! contrato `analysis.json` (em `<git-common-dir>/fullchico/`), a linha `graphify-out/` em `.git/info/exclude` e o grafo
//! `graphify-out/`. A saúde do harness (plugins, regras do `install`, restos da v5) é do `doctor`, que não importa este módulo.
mod analysis;
mod process;
mod project;
mod refs;
mod signals;

use crate::base::finding::{exit_code, render, run_all, Collector, Finding};
use crate::base::paths::shown;
use crate::base::git;

// Função pública mínima que as outras camadas usam (elas não importam o miolo daqui).
pub(crate) use analysis::{central_labels, load, signals_of};
pub(crate) use project::matt_setup_done;
pub(crate) use signals::collect as collect_signals;

use serde_json::Value;
use std::path::Path;

/// Os coletores, em ordem. Todos são do projeto: nada aqui olha a instalação do harness.
const COLLECTORS: &[Collector] = &[project::collect, signals::collect, process::collect, refs::collect];

fn render_analysis(doc: &Value, path: Option<&Path>, dir: &Path, no_graph: bool) -> String {
    let mut out = String::from("Análise\n");
    match path {
        Some(p) => out.push_str(&format!("  gravada em {}\n", shown(dir, p))),
        None => out.push_str("  não consegui gravar o contrato\n"),
    }
    let g = &doc["graph"];
    if g.is_null() {
        out.push_str(if no_graph { "  grafo: pulado (--no-graph ou `fullchico plugin off graphify`)\n" } else { "  grafo: indisponível (veja os achados de graphify)\n" });
    } else {
        out.push_str(&format!("  grafo: {} nós, {} arestas\n", g["nodes"], g["edges"]));
        let top: Vec<String> = g["central"]
            .as_array()
            .into_iter()
            .flatten()
            .take(5)
            .map(|c| format!("{} ({})", c["label"].as_str().unwrap_or(""), c["degree"]))
            .collect();
        out.push_str(&format!("  mais centrais: {}\n", if top.is_empty() { "nenhum".into() } else { top.join(", ") }));
        out.push_str(&format!("  ciclos: {}\n", g["cycles"].as_array().map_or(0, Vec::len)));
    }
    out
}

/// `fullchico analyze [pasta] [--no-graph] [--json]`; devolve o código de saída (1 se algum obrigatório falhou).
pub fn run(args: &[String]) -> i32 {
    let json = args.iter().any(|a| a == "--json");
    let dir = args.iter().find(|a| !a.starts_with("--")).map(Into::into).unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
    let mut findings: Vec<Finding> = run_all(COLLECTORS, &dir);
    let no_graph = args.iter().any(|a| a == "--no-graph") || crate::base::belt::switched_off(&dir, crate::base::belt::GRAPHIFY_SWITCH);
    let mut section = String::new();
    if let Some(root) = git::toplevel(&dir) {
        let graph = if no_graph {
            None
        } else {
            let (g, extra) = analysis::graph(&root);
            findings.extend(extra);
            g
        };
        let (doc, path) = analysis::write(&root, &findings, graph);
        section = render_analysis(&doc, path.as_deref(), &dir, no_graph);
    }
    let mut text = if json { serde_json::to_string_pretty(&findings).unwrap_or_default() } else { render(&findings) };
    if !json {
        text.push_str(&section);
    }
    println!("{}", text.trim_end());
    exit_code(&findings)
}
