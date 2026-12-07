//! Agentes do projeto: cada `.claude/agents/*.md` contra o checklist oficial (frontmatter, `name`, `description`,
//! `model`). Só lê; os agentes do mapa contra os arquivos são da conferência do registro (`registry/check.rs`).
use crate::base::finding::{Finding, Level};
use crate::base::skills::{front_block, front_field};
use std::path::Path;

fn problem(stem: &str, what: &str, title: &str, detail: &str, fix: &str) -> Finding {
    Finding::new(&format!("project.agent.{stem}.{what}"), Level::Recommended, false, title, detail, fix)
}

fn model_ok(m: &str) -> bool {
    ["sonnet", "opus", "haiku", "fable", "inherit"].contains(&m) || m.starts_with("claude-")
}

/// Os problemas de um arquivo de agente contra o checklist, um achado por problema.
fn check(stem: &str, text: &str) -> Vec<Finding> {
    let Some(front) = front_block(text) else {
        return vec![problem(stem, "frontmatter", &format!("Agente {stem}: sem frontmatter na linha 1"),
            &format!(".claude/agents/{stem}.md não começa com `---`; o Claude Code não o carrega como agente."),
            "Abra o arquivo com `---`, `name` e `description`.")];
    };
    let mut out = vec![];
    match front_field(&front, "name") {
        None => out.push(problem(stem, "name", &format!("Agente {stem}: sem `name`"), "Sem `name` o arquivo vira documento, não agente.", "Acrescente `name:` ao frontmatter.")),
        Some(n) if n.is_empty() || n.len() > 256 || n.contains(':') || n.starts_with('-') => out.push(problem(
            stem, "name", &format!("Agente {stem}: `name` inválido"),
            &format!("`{n}`: precisa de 1 a 256 caracteres, sem `:` e sem começar com `-`."), "Corrija o `name` no frontmatter.")),
        Some(_) => {}
    }
    if front_field(&front, "description").is_none_or(|d| d.is_empty()) {
        out.push(problem(stem, "description", &format!("Agente {stem}: sem `description`"),
            "Sem `description` o Claude Code não sabe quando acionar o agente.", "Acrescente `description:` ao frontmatter."));
    }
    if let Some(m) = front_field(&front, "model").filter(|m| !model_ok(m)) {
        out.push(problem(stem, "model", &format!("Agente {stem}: `model` inválido"),
            &format!("`{m}`: aceitos sonnet, opus, haiku, fable, inherit ou um id `claude-*`."), "Corrija o `model` no frontmatter."));
    }
    out
}

pub fn collect(project: &Path) -> Vec<Finding> {
    let mut out = vec![];
    if let Ok(rd) = std::fs::read_dir(project.join(".claude/agents")) {
        let mut files: Vec<_> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "md")).collect();
        files.sort();
        for f in files {
            let (Some(stem), Ok(text)) = (f.file_stem().and_then(|s| s.to_str()), std::fs::read_to_string(&f)) else { continue };
            out.extend(check(stem, &text));
        }
    }
    out
}
