//! As chamadas ao `git` do motor, todas com prazo.
use crate::base::exec;
use std::path::{Path, PathBuf};
use std::time::Duration;

const TIMEOUT: Duration = Duration::from_secs(10);

/// Roda o `git`; `None` se saiu com erro (ex.: não é repositório, ref inexistente) ou se estourou o prazo.
/// Um prazo estourado não é "não é repositório": sob carga um `git` barato pode demorar mais que o prazo,
/// então tenta de novo uma vez com prazo triplo e, se estourar de novo, avisa em stderr.
fn git(dir: &Path, args: &[&str]) -> Option<String> {
    for timeout in [TIMEOUT, TIMEOUT * 3] {
        if let Some((ok, out)) = exec::run(dir, "git", args, timeout) {
            return ok.then_some(out);
        }
    }
    eprintln!("fullchico: git {} estourou o prazo ({}s); resultado desconhecido, não é \"fora do repositório\"", args.first().copied().unwrap_or(""), (TIMEOUT * 3).as_secs());
    None
}

/// O arquivo `rel` está no Git e sem mudança pendente (o que um worktree novo recebe)?
pub fn committed_clean(root: &Path, rel: &str) -> bool {
    git(root, &["ls-files", "--error-unmatch", "--", rel]).is_some() && git(root, &["status", "--porcelain", "--", rel]).is_some_and(|o| o.trim().is_empty())
}

/// `<git-common-dir>` absoluto. Um gancho é um processo curto e o diretório comum de uma raiz não muda nele: a resposta fica
/// guardada por raiz (só o sucesso), e as dezenas de chamadas de um mesmo gancho viram um único `git rev-parse`.
pub fn common_dir(root: &Path) -> Option<PathBuf> {
    static CACHE: std::sync::Mutex<Vec<(PathBuf, PathBuf)>> = std::sync::Mutex::new(Vec::new());
    if let Some((_, dir)) = CACHE.lock().ok()?.iter().find(|(r, _)| r == root) {
        return Some(dir.clone());
    }
    let dir = PathBuf::from(git(root, &["rev-parse", "--git-common-dir"])?.trim());
    let dir = if dir.is_absolute() { dir } else { root.join(dir) };
    if let Ok(mut cache) = CACHE.lock() {
        cache.push((root.to_path_buf(), dir.clone()));
    }
    Some(dir)
}

/// Raiz do repositório Git de `cwd`.
pub fn toplevel(cwd: &Path) -> Option<PathBuf> {
    git(cwd, &["rev-parse", "--show-toplevel"]).map(|s| PathBuf::from(s.trim()))
}

/// O repositório tem algum remoto configurado?
pub fn has_remote(root: &Path) -> bool {
    git(root, &["remote"]).is_some_and(|r| !r.trim().is_empty())
}

/// Os arquivos do projeto: versionados mais os novos não ignorados.
pub fn files(root: &Path) -> Vec<String> {
    let text = git(root, &["ls-files", "--cached", "--others", "--exclude-standard"]).unwrap_or_default();
    text.lines().map(str::to_string).collect()
}

/// O commit do `HEAD` (`None` sem commit).
pub fn head(root: &Path) -> Option<String> {
    git(root, &["rev-parse", "--verify", "-q", "HEAD"]).map(|h| h.trim().to_string()).filter(|h| !h.is_empty())
}
