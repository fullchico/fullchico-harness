//! Expansão dos imports `@<caminho>` de um CLAUDE.md.
use std::path::Path;

/// O texto do CLAUDE.md mais o dos arquivos importados com `@<caminho>` (um nível, relativo à raiz).
pub(crate) fn with_imports(root: &Path, text: &str) -> String {
    let mut all = text.to_string();
    for word in text.split_whitespace().filter_map(|w| w.strip_prefix('@')) {
        let rel = word.trim_end_matches(|c: char| matches!(c, ',' | '.' | ';' | ')'));
        if let Ok(extra) = std::fs::read_to_string(root.join(rel)) {
            all.push('\n');
            all.push_str(&extra);
        }
    }
    all
}
