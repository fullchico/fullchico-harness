//! Memória nativa do Claude por projeto (auto memory): onde fica e se está ligada.
use super::git;
use super::json::{home, read_json};
use serde_json::Value;
use std::path::{Path, PathBuf};

/// Os settings que valem, do mais forte ao mais fraco: local, projeto, usuário.
fn settings(root: &Path) -> Vec<Value> {
    vec![
        read_json(&root.join(".claude/settings.local.json")),
        read_json(&root.join(".claude/settings.json")),
        read_json(&home().join(".claude/settings.json")),
    ]
}

/// O nome da pasta do projeto: o caminho absoluto com tudo que não é alfanumérico trocado por `-`
/// (`/Users/x/www/gatos` vira `-Users-x-www-gatos`). A doc não diz como é derivado; é o que se observa.
pub(crate) fn slug(path: &Path) -> String {
    path.to_string_lossy().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect()
}

/// O checkout principal do repositório (pai do git-common-dir); sem Git, a própria raiz.
fn main_checkout(root: &Path) -> PathBuf {
    let main = git::common_dir(root)
        .filter(|c| c.file_name().is_some_and(|n| n == ".git"))
        .and_then(|c| c.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| root.to_path_buf());
    main.canonicalize().unwrap_or(main)
}

/// O diretório da memória do projeto: `autoMemoryDirectory` dos settings (`~/` expandido, relativo à raiz),
/// senão `~/.claude/projects/<slug>/memory`.
pub(crate) fn dir(root: &Path) -> PathBuf {
    let custom = settings(root).iter().find_map(|s| s["autoMemoryDirectory"].as_str().filter(|d| !d.is_empty()).map(str::to_string));
    match custom {
        Some(d) => match d.strip_prefix("~/") {
            Some(rest) => home().join(rest),
            None => root.join(d),
        },
        None => home().join(".claude/projects").join(slug(&main_checkout(root))).join("memory"),
    }
}

/// A memória está ligada? `CLAUDE_CODE_DISABLE_AUTO_MEMORY` e `autoMemoryEnabled: false` desligam.
pub(crate) fn enabled(root: &Path) -> bool {
    if std::env::var("CLAUDE_CODE_DISABLE_AUTO_MEMORY").is_ok_and(|v| matches!(v.trim(), "1" | "true")) {
        return false;
    }
    settings(root).iter().find_map(|s| s["autoMemoryEnabled"].as_bool()).unwrap_or(true)
}

/// `file` é uma nota `.md` dentro do diretório de memória?
pub(crate) fn is_note(root: &Path, file: &Path) -> bool {
    let d = dir(root);
    let canon = |p: &Path| p.parent().and_then(|x| x.canonicalize().ok()).zip(p.file_name().map(|n| n.to_owned())).map(|(a, n)| a.join(n));
    file.extension().is_some_and(|e| e == "md")
        && (file.starts_with(&d) || canon(file).zip(d.canonicalize().ok()).is_some_and(|(f, c)| f.starts_with(c)))
}

/// Limite do índice `MEMORY.md` que o Claude carrega (doc oficial): 200 linhas ou 25 KB.
const INDEX_LINES: usize = 200;
const INDEX_BYTES: usize = 25 * 1024;
/// 70% do limite (140 linhas ou 17.920 bytes): a partir daí o índice pede consolidação.
const DREAM_PERCENT: usize = 70;

/// O tamanho do índice `MEMORY.md` (linhas, bytes); `None` se ele não existe.
pub(crate) fn index_size(root: &Path) -> Option<(usize, usize)> {
    let text = std::fs::read(dir(root).join("MEMORY.md")).ok()?;
    Some((text.iter().filter(|b| **b == b'\n').count() + usize::from(text.last().is_some_and(|b| *b != b'\n')), text.len()))
}

/// O índice passou de 70% do limite? Devolve o motivo, em texto.
pub(crate) fn index_heavy(root: &Path) -> Option<String> {
    let (lines, bytes) = index_size(root)?;
    (lines * 100 >= INDEX_LINES * DREAM_PERCENT || bytes * 100 >= INDEX_BYTES * DREAM_PERCENT)
        .then(|| format!("o MEMORY.md está com {lines} linhas e {bytes} bytes (passou de 70% do limite de {INDEX_LINES} linhas ou 25 KB)"))
}

/// A data de hoje (UTC) como `AAAA-MM-DD`.
pub(crate) fn today() -> String {
    date_of(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()))
}

/// A data (UTC) de um instante em segundos desde a época, como `AAAA-MM-DD`.
pub(crate) fn date_of(secs: u64) -> String {
    let z = (secs / 86_400) as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn today_has_iso_shape() {
        let t = today();
        assert!(t.len() == 10 && t.as_bytes()[4] == b'-' && t.as_str() > "2026-01-01", "{t}");
    }

    #[test]
    fn slug_replaces_every_non_alphanumeric() {
        assert_eq!(slug(Path::new("/Users/x/www/gatos")), "-Users-x-www-gatos");
        assert_eq!(slug(Path::new("/Users/x/my.app_1")), "-Users-x-my-app-1");
    }
}
