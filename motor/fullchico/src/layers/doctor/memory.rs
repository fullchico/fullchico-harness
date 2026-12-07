//! Saúde da memória do projeto: ligada, `MEMORY.md` dentro do limite e a data do último dream. Só lê.
use crate::base::finding::{Finding, Level};
use crate::base::{memory, state};
use std::path::Path;

pub fn collect(project: &Path) -> Vec<Finding> {
    if crate::base::git::common_dir(project).is_none() {
        return vec![]; // fora de um repositório não há projeto a checar
    }
    let on = memory::enabled(project);
    let mut out = vec![Finding::new(
        "project.memory-enabled",
        Level::Recommended,
        on,
        "Memória nativa do Claude ligada",
        "a memória do projeto está desligada (autoMemoryEnabled ou CLAUDE_CODE_DISABLE_AUTO_MEMORY); a retro não grava nela",
        "Ligue com `autoMemoryEnabled: true` nos settings, ou tire CLAUDE_CODE_DISABLE_AUTO_MEMORY.",
    )];
    if !on {
        return out;
    }
    let heavy = memory::index_heavy(project);
    out.push(Finding::new(
        "project.memory-index",
        Level::Recommended,
        heavy.is_none(),
        &match memory::index_size(project) {
            Some((l, b)) => format!("MEMORY.md dentro do limite ({l} linhas, {b} bytes)"),
            None => "MEMORY.md ainda não existe".to_string(),
        },
        heavy.as_deref().unwrap_or(""),
        "Rode a skill `dreams` (fullchico:dreams) para consolidar a memória e enxugar o índice.",
    ));
    let st = state::load(project).memory;
    out.push(Finding::new(
        "project.memory-dream",
        Level::Info,
        true,
        &format!(
            "Último dream: {} ({} demandas fechadas desde então)",
            st.last_dream.as_deref().unwrap_or("nunca"),
            st.closed_since_dream
        ),
        "",
        "",
    ));
    out
}
