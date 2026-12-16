//! Análise: stack, sinais e scripts do projeto. Escreve o contrato `analysis.json` (em `<git-common-dir>/fullchico/`),
//! que `fullchico skills context` lê.
mod analysis;
mod signals;

use crate::base::finding::{exit_code, render, run_all, Collector, Finding};
use crate::base::git;
use crate::base::paths::shown;

pub(crate) use analysis::load;

use std::path::Path;

const COLLECTORS: &[Collector] = &[signals::collect];

fn render_analysis(path: Option<&Path>, dir: &Path) -> String {
    match path {
        Some(p) => format!("Análise\n  gravada em {}\n", shown(dir, p)),
        None => "Análise\n  não consegui gravar o contrato\n".into(),
    }
}

/// `fullchico analyze [pasta] [--json]`; devolve o código de saída (1 se algum obrigatório falhou).
pub fn run(args: &[String]) -> i32 {
    let json = args.iter().any(|a| a == "--json");
    let dir = args.iter().find(|a| !a.starts_with("--")).map(Into::into).unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
    let findings: Vec<Finding> = run_all(COLLECTORS, &dir);
    let mut section = String::new();
    if let Some(root) = git::toplevel(&dir) {
        let (_, path) = analysis::write(&root, &findings);
        section = render_analysis(path.as_deref(), &dir);
    }
    let mut text = if json { serde_json::to_string_pretty(&findings).unwrap_or_default() } else { render(&findings) };
    if !json {
        text.push_str(&section);
    }
    println!("{}", text.trim_end());
    exit_code(&findings)
}
