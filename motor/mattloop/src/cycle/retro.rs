//! O resultado do fechamento: `docs/specs/<demanda>/retro.md`, com título e seções fixos (o motor confere a presença).
use std::path::Path;

/// Seções exigidas, na ordem do contrato.
pub const SECTIONS: [&str; 5] = ["Resumo", "O que deu errado e por quê", "Mudanças propostas", "Decisões", "O que funcionou"];

/// O título do arquivo da demanda `slug`.
pub fn title(slug: &str) -> String {
    format!("# Retro: {slug}")
}

/// O que falta no `retro.md` da demanda (`None` se está no formato).
pub fn problem(root: &Path, slug: &str) -> Option<String> {
    let file = format!("docs/specs/{slug}/retro.md");
    let Ok(text) = std::fs::read_to_string(root.join(&file)) else { return Some(format!("falta o arquivo {file}")) };
    let first = text.lines().find(|l| !l.trim().is_empty()).unwrap_or("").trim();
    if first != title(slug) {
        return Some(format!("{file}: o título deve ser `{}`", title(slug)));
    }
    let heads: Vec<String> = text.lines().map(|l| l.trim_start_matches('#').trim().to_lowercase()).collect();
    let missing: Vec<&str> =
        SECTIONS.iter().copied().filter(|s| !text.lines().zip(&heads).any(|(l, h)| l.trim_start().starts_with("##") && *h == s.to_lowercase())).collect();
    (!missing.is_empty()).then(|| format!("{file}: faltam as seções {}", missing.iter().map(|s| format!("`## {s}`")).collect::<Vec<_>>().join(", ")))
}

/// Como escrever o `retro.md` (o que o time aprendeu; o pessoal vai para a memória local).
pub fn instructions(slug: &str) -> String {
    let sections = SECTIONS.iter().map(|s| format!("`## {s}`")).collect::<Vec<_>>().join(", ");
    format!(
        "Grave o resultado do time em docs/specs/{slug}/retro.md, com o título `{}` e as seções {sections}; só caminhos relativos, sem dado pessoal nem de máquina (o guardrail barra a escrita); o que é pessoal vai para a memória local.",
        title(slug)
    )
}
