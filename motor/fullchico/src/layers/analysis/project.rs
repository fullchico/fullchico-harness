//! Configuração e instruções que o projeto já tem (levantamento, não saúde do harness): setup do Matt, ganchos e agentes
//! próprios, skills guardadas só na máquina. Só lê.
use crate::base::finding::{Finding, Level};
use crate::base::git;
use crate::base::json::{home, read_json};
use crate::base::skills::{front_block, front_field};
use serde_json::Value;
use std::path::Path;

/// Setup do Matt feito: `docs/agents/issue-tracker.md` e o bloco `## Agent skills` no `CLAUDE.md` ou no `AGENTS.md`
/// (o setup do Matt edita o que já existe).
pub(crate) fn matt_setup_done(dir: &Path) -> bool {
    let has_block = |f: &str| std::fs::read_to_string(dir.join(f)).is_ok_and(|t| t.lines().any(|l| l.trim() == "## Agent skills"));
    dir.join("docs/agents/issue-tracker.md").is_file() && (has_block("CLAUDE.md") || has_block("AGENTS.md"))
}

pub fn collect(dir: &Path) -> Vec<Finding> {
    if git::toplevel(dir).is_none() {
        return vec![Finding::new("project.not-git", Level::Info, false, "Pasta fora de um repositório Git",
            "a análise do projeto só vale dentro de um repositório", "Rode `git init` ou aponte para a raiz do projeto.")];
    }
    let settings = read_json(&dir.join(".claude/settings.json"));
    let setup = matt_setup_done(dir);
    let mut out = vec![Finding::new("project.matt-setup", Level::Required, setup, "Setup do Matt feito",
        if setup { "docs/agents/issue-tracker.md e bloco `## Agent skills`" } else { "falta docs/agents/issue-tracker.md ou o bloco `## Agent skills` no CLAUDE.md ou no AGENTS.md" },
        "Rode a skill setup-matt-pocock-skills.")];
    out.extend(own_config(dir, &settings));
    out.extend(local_skills(dir));
    out
}

/// Configuração que o projeto já tem: ganchos do settings e agentes sem `model:` (informativo, para a análise).
fn own_config(dir: &Path, settings: &Value) -> Vec<Finding> {
    let mut out = vec![];
    let mut by_event: Vec<(String, usize)> = vec![];
    for (event, entries) in settings["hooks"].as_object().into_iter().flatten() {
        let n: usize = entries.as_array().into_iter().flatten().map(|e| e["hooks"].as_array().map_or(1, Vec::len)).sum();
        by_event.push((event.clone(), n));
    }
    let total: usize = by_event.iter().map(|(_, n)| n).sum();
    if total > 0 {
        let events: Vec<String> = by_event.iter().map(|(e, n)| format!("{e} ({n})")).collect();
        out.push(Finding::new("project.own-hooks", Level::Info, true, &format!("Ganchos próprios do projeto: {total} ({})", events.join(", ")),
            &events.join(", "), ""));
    }
    let agents: Vec<(String, String)> = std::fs::read_dir(dir.join(".claude/agents"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "md"))
        .filter_map(|p| Some((p.file_stem()?.to_string_lossy().to_string(), std::fs::read_to_string(&p).unwrap_or_default())))
        .collect();
    let mut names: Vec<String> = agents.iter().filter(|(_, t)| frontmatter_model(t).is_none()).map(|(n, _)| n.clone()).collect();
    names.sort();
    let mut inherit: Vec<String> = agents.iter().filter(|(_, t)| frontmatter_model(t).as_deref() == Some("inherit")).map(|(n, _)| n.clone()).collect();
    inherit.sort();
    if settings["model"] == "opus" && !inherit.is_empty() {
        out.push(Finding::new("project.agent-inherits-opus", Level::Info, false,
            &format!("Agentes do projeto com `model: inherit` ({})", inherit.len()),
            &format!("{} herdaria Opus (modelo da sessão)", inherit.join(", ")),
            "Defina um `model:` fixo no frontmatter se não quiser o Opus no subagente."));
    }
    // com o padrão nativo dos subagentes definido, agente sem `model:` usa esse padrão, não o modelo da sessão
    let default_set = settings["env"]["CLAUDE_CODE_SUBAGENT_MODEL"].as_str().is_some_and(|m| !m.is_empty());
    if !names.is_empty() && !default_set {
        out.push(Finding::new("project.own-agents-no-model", Level::Info, false,
            &format!("Agentes do projeto sem `model:` ({})", names.len()), &names.join(", "),
            "Defina `model:` no frontmatter para o agente não herdar o modelo da sessão."));
    }
    out
}

/// O valor do `model:` do frontmatter, se há.
fn frontmatter_model(text: &str) -> Option<String> {
    front_field(&front_block(text)?, "model")
}

/// Skills em `~/.claude/skills/` cujo nome começa com o da pasta do projeto: outro clone não as encontra.
fn local_skills(dir: &Path) -> Vec<Finding> {
    let folder = dir.canonicalize().ok().and_then(|d| d.file_name().map(|n| n.to_string_lossy().to_string())).unwrap_or_default();
    let token = folder.split(['-', '_']).next().unwrap_or_default().to_string();
    let matches = |name: &str| {
        !folder.is_empty() && (name.starts_with(&folder) || (token.len() >= 4 && name.starts_with(&format!("{token}-"))))
    };
    let mut names: Vec<String> = std::fs::read_dir(home().join(".claude/skills"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| matches(n) && !dir.join(".claude/skills").join(n).exists())
        .collect();
    names.sort();
    if names.is_empty() {
        return vec![];
    }
    vec![Finding::new("project.local-skills", Level::Recommended, false, "Skills do projeto guardadas só na máquina",
        &format!("em ~/.claude/skills/: {}", names.join(", ")),
        "Traga para `.claude/skills/` do projeto (outro clone não a encontra).")]
}
