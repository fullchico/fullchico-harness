//! Achado: o formato comum do que `doctor` (saúde do harness) e `analise` (levantamento do projeto) listam.
//! Os dois comandos só compartilham este tipo e a saída em texto; nenhum importa o outro.
use serde::Serialize;
use std::path::Path;

#[derive(Clone, Copy, Serialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Required,
    Recommended,
    Info,
}

/// Um achado. O prefixo do `id` (`machine.` ou `project.`) define o grupo na saída em texto.
#[derive(Serialize)]
pub struct Finding {
    pub id: String,
    pub level: Level,
    pub ok: bool,
    pub title: String,
    pub detail: String,
    pub fix: String,
}

impl Finding {
    pub fn new(id: &str, level: Level, ok: bool, title: &str, detail: &str, fix: &str) -> Self {
        let (title, detail, fix) = (title.to_string(), detail.to_string(), fix.to_string());
        Finding { id: id.to_string(), level, ok, title, detail, fix }
    }
}

pub type Collector = fn(&Path) -> Vec<Finding>;

/// Roda os coletores, em ordem.
pub fn run_all(collectors: &[Collector], dir: &Path) -> Vec<Finding> {
    collectors.iter().flat_map(|c| c(dir)).collect()
}

fn mark(f: &Finding) -> &'static str {
    match (f.ok, f.level) {
        (true, _) => "✓",
        (false, Level::Required) => "✗",
        (false, Level::Recommended) => "!",
        (false, Level::Info) => "·",
    }
}

pub fn render(findings: &[Finding]) -> String {
    let mut out = String::new();
    for (prefix, heading) in [("machine.", "Máquina"), ("project.", "Projeto")] {
        let group: Vec<_> = findings.iter().filter(|f| f.id.starts_with(prefix)).collect();
        if group.is_empty() {
            continue;
        }
        out.push_str(&format!("{heading}\n"));
        for f in group {
            out.push_str(&format!("  {} {}\n", mark(f), f.title));
            if !f.ok {
                for line in [&f.detail, &f.fix].into_iter().filter(|s| !s.is_empty()) {
                    out.push_str(&format!("      {line}\n"));
                }
            }
        }
    }
    out
}

/// 1 se algum achado obrigatório falhou.
pub fn exit_code(findings: &[Finding]) -> i32 {
    i32::from(findings.iter().any(|f| !f.ok && f.level == Level::Required))
}
