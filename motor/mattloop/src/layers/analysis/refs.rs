//! Referências quebradas: links Markdown e menções `x.md` em CLAUDE.md, AGENTS.md e docs/agents/*.md
//! que apontam para arquivo local relativo inexistente. Só lê.
use crate::base::finding::{Finding, Level};
use std::path::Path;

pub fn collect(project: &Path) -> Vec<Finding> {
    let mut files: Vec<String> = ["CLAUDE.md", ".claude/CLAUDE.md", "AGENTS.md"].iter().map(|s| s.to_string()).collect();
    if let Ok(rd) = std::fs::read_dir(project.join("docs/agents")) {
        let mut names: Vec<String> = rd.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.ends_with(".md")).collect();
        names.sort();
        files.extend(names.into_iter().map(|n| format!("docs/agents/{n}")));
    }
    let mut broken = vec![];
    for f in files {
        let path = project.join(&f);
        let Ok(text) = std::fs::read_to_string(&path) else { continue };
        let base = path.parent().unwrap_or(project);
        for target in targets(&text) {
            if !base.join(&target).exists() && !project.join(&target).exists() {
                let expected = base.join(&target);
                let shown = expected.strip_prefix(project).map_or(target.clone(), |p| p.display().to_string());
                broken.push(format!("{f} cita {target} (esperado em {shown})"));
            }
        }
    }
    if broken.is_empty() {
        return vec![];
    }
    vec![Finding::new("project.broken-ref", Level::Recommended, false, "Referência quebrada em instruções do projeto",
        &broken.join("; "), "Crie o arquivo citado ou corrija o caminho.")]
}

/// Caminhos locais citados: links `](alvo)` e menções `` `x.md` `` só quando apontadas ("see", "ver", "veja",
/// "consulte" logo antes) — menção solta é exemplo de modelo (`map.md`, `NNNN-slug.md`), não referência.
fn targets(text: &str) -> Vec<String> {
    let mut raw: Vec<&str> = text.split("](").skip(1).map(link_target).collect();
    let parts: Vec<&str> = text.split('`').collect();
    for i in (1..parts.len()).step_by(2) {
        // A palavra imediatamente antes da menção, inteira ("overview" não é "ver").
        let pointed = crate::base::word::words(parts[i - 1]).last().is_some_and(|w| ["see", "ver", "veja", "consulte"].contains(&w.as_str()));
        if pointed && parts[i].ends_with(".md") {
            raw.push(parts[i]);
        }
    }
    let mut out: Vec<String> = vec![];
    for r in raw {
        let t = r.split(['#', '?']).next().unwrap_or("").trim();
        let local = !t.is_empty() && !t.contains("://") && !t.starts_with(['/', '~', '<', '$']) && !t.contains(char::is_whitespace) && !t.contains(['*', '{', '<']) && !t.starts_with("mailto:");
        if local && !out.iter().any(|o| o == t) {
            out.push(t.to_string());
        }
    }
    out
}

/// O alvo de um link: do início de `rest` até o `)` que fecha, aceitando parênteses balanceados (`a(1).md`).
fn link_target(rest: &str) -> &str {
    let mut depth = 0;
    for (i, c) in rest.char_indices() {
        match c {
            '(' => depth += 1,
            ')' if depth == 0 => return &rest[..i],
            ')' => depth -= 1,
            _ => {}
        }
    }
    rest
}
