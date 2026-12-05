//! Descoberta de `SKILL.md` e leitura do frontmatter.
use std::path::{Path, PathBuf};

/// As linhas do bloco `---` inicial (sem os delimitadores); `None` se o texto não abre com `---`.
/// Sem o `---` de fechamento, o bloco vai até o fim do texto.
pub(crate) fn front_block(text: &str) -> Option<Vec<&str>> {
    let mut lines = text.lines();
    if lines.next()?.trim() != "---" {
        return None;
    }
    Some(lines.take_while(|l| l.trim() != "---").collect())
}

/// O valor de `key:` no bloco (aspas removidas); `Some("")` se a chave existe sem valor.
pub(crate) fn front_field(block: &[&str], key: &str) -> Option<String> {
    block.iter().find_map(|l| {
        let v = l.strip_prefix(key)?.strip_prefix(':')?;
        Some(v.trim().trim_matches(|c| c == '"' || c == '\'').to_string())
    })
}

/// `name` e `description` do frontmatter (bloco `---` inicial), uma linha cada, com aspas opcionais.
pub(crate) fn frontmatter(text: &str) -> (Option<String>, String) {
    let Some(block) = front_block(text) else { return (None, String::new()) };
    let name = front_field(&block, "name");
    let mut desc = String::new();
    for (i, l) in block.iter().enumerate() {
        if let Some(v) = l.strip_prefix("description:") {
            desc = if matches!(v.trim(), ">" | ">-" | "|" | "|-") {
                // Bloco YAML: junta as linhas indentadas seguintes.
                let rest = block[i + 1..].iter().take_while(|n| n.starts_with(' ') || n.starts_with('\t'));
                rest.map(|n| n.trim()).collect::<Vec<_>>().join(" ")
            } else {
                front_field(&block[i..=i], "description").unwrap_or_default()
            };
        }
    }
    (name, desc)
}

pub(crate) fn find_skills(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut dirs: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    dirs.sort();
    for d in dirs {
        if d.join("SKILL.md").is_file() {
            out.push(d.join("SKILL.md"));
        } else {
            find_skills(&d, out);
        }
    }
}
