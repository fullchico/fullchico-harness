//! As chamadas ao `git` do motor, todas com prazo.
use crate::base::exec;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

const TIMEOUT: Duration = Duration::from_secs(10);

fn git(dir: &Path, args: &[&str]) -> Option<String> {
    exec::capture(dir, "git", args, TIMEOUT)
}

/// Uma linha do `git status --porcelain`: o código de estado (`xy`) e o caminho.
pub struct Change {
    pub xy: String,
    pub path: String,
}

/// Arquivos que o Git lista como mudados (os ignorados não aparecem).
pub fn status(root: &Path) -> Vec<Change> {
    let Some(text) = git(root, &["status", "--porcelain", "-z", "--untracked-files=all"]) else { return vec![] };
    let mut entries = text.split('\0').filter(|e| !e.is_empty());
    let mut changes = Vec::new();
    while let Some(e) = entries.next() {
        let (xy, path) = (e.get(..2).unwrap_or(""), e.get(3..).unwrap_or(""));
        if xy.contains('R') || xy.contains('C') {
            entries.next(); // o nome de origem da renomeação
        }
        changes.push(Change { xy: xy.to_string(), path: path.to_string() });
    }
    changes
}

/// O Git já rastreia algum arquivo em `dir` (relativa à raiz)?
pub fn tracks_any_in(root: &Path, dir: &Path) -> bool {
    let dir = if dir.as_os_str().is_empty() { "." } else { dir.to_str().unwrap_or(".") };
    git(root, &["ls-files", "--", dir]).is_some_and(|out| !out.trim().is_empty())
}

/// `<git-common-dir>` absoluto.
pub fn common_dir(root: &Path) -> Option<PathBuf> {
    let dir = PathBuf::from(git(root, &["rev-parse", "--git-common-dir"])?.trim());
    Some(if dir.is_absolute() { dir } else { root.join(dir) })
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

/// A branch atual (`None` com HEAD solto).
pub fn current_branch(root: &Path) -> Option<String> {
    let branch = git(root, &["rev-parse", "--abbrev-ref", "HEAD"])
        .or_else(|| git(root, &["symbolic-ref", "--short", "HEAD"]))?;
    let branch = branch.trim();
    (!branch.is_empty() && branch != "HEAD").then(|| branch.to_string())
}

/// O commit do `HEAD` (`None` sem commit).
pub fn head(root: &Path) -> Option<String> {
    git(root, &["rev-parse", "--verify", "-q", "HEAD"]).map(|h| h.trim().to_string()).filter(|h| !h.is_empty())
}

/// O hash curto do commit `rev`.
pub fn short(root: &Path, rev: &str) -> Option<String> {
    git(root, &["rev-parse", "--short", rev]).map(|h| h.trim().to_string()).filter(|h| !h.is_empty())
}

/// `a` é ancestral de `b`?
pub fn is_ancestor(root: &Path, a: &str, b: &str) -> bool {
    git(root, &["merge-base", "--is-ancestor", a, b]).is_some()
}

/// As pontas das branches locais (`refs/heads/*`): nome -> commit.
pub fn branch_tips(root: &Path) -> BTreeMap<String, String> {
    let text = git(root, &["for-each-ref", "--format=%(objectname) %(refname:short)", "refs/heads"]).unwrap_or_default();
    text.lines().filter_map(|l| l.split_once(' ')).map(|(sha, name)| (name.to_string(), sha.to_string())).collect()
}

/// `root` é um worktree ligado? Devolve a raiz do worktree principal.
pub fn main_worktree(root: &Path) -> Option<PathBuf> {
    let common = common_dir(root)?;
    let main = common.parent().filter(|_| common.file_name().is_some_and(|n| n == ".git"))?;
    let same = matches!((main.canonicalize(), root.canonicalize()), (Ok(a), Ok(b)) if a == b);
    (!same).then(|| main.to_path_buf())
}

/// Arquivos que os commits alcançáveis de `tip` e não de `not` mudaram (cada um contra o primeiro pai;
/// os apagados não entram).
pub fn files_of_new_commits(root: &Path, tip: &str, not: &[&str]) -> Vec<String> {
    let mut args = vec!["rev-list", "--max-count=200", tip, "--not"];
    args.extend_from_slice(not);
    let Some(list) = git(root, &args) else { return vec![] };
    let mut files = BTreeSet::new();
    for c in list.lines() {
        let parent = git(root, &["rev-parse", "--verify", "-q", &format!("{c}^1")]).map(|p| p.trim().to_string());
        let mut cmd = vec!["diff-tree", "-r", "--name-only", "-z", "--diff-filter=d", "--no-commit-id"];
        match parent.as_deref() {
            Some(p) => cmd.extend([p, c]),
            None => cmd.extend(["--root", c]),
        }
        files.extend(git(root, &cmd).unwrap_or_default().split('\0').filter(|p| !p.is_empty()).map(str::to_string));
    }
    files.into_iter().collect()
}

/// A árvore vazia (o "antes" de um repositório sem commit); o Git só a conhece depois de gravada.
fn empty_tree(root: &Path) -> Option<String> {
    git(root, &["hash-object", "-w", "-t", "tree", "--stdin"]).map(|h| h.trim().to_string())
}

/// Arquivos que existem no `HEAD` e mudaram desde `from` (`None` = sem commit antes); os apagados não entram.
pub fn changed_since(root: &Path, from: Option<&str>) -> Vec<String> {
    let Some(from) = from.map(str::to_string).or_else(|| empty_tree(root)) else { return vec![] };
    git(root, &["diff", "--name-only", "-z", "--diff-filter=d", &from, "HEAD"])
        .map(|out| out.split('\0').filter(|p| !p.is_empty()).map(str::to_string).collect())
        .unwrap_or_default()
}

/// Cria em `path` um worktree solto (detached) no commit `rev`.
pub fn worktree_add_detached(root: &Path, path: &Path, rev: &str) -> bool {
    git(root, &["worktree", "add", "--detach", "--force", &path.to_string_lossy(), rev]).is_some()
}

/// Remove o worktree `path` (e o que sobrar dele, mesmo se o git recusar).
pub fn worktree_remove(root: &Path, path: &Path) {
    let _ = git(root, &["worktree", "remove", "--force", &path.to_string_lossy()]);
    let _ = std::fs::remove_dir_all(path);
    let _ = git(root, &["worktree", "prune"]);
}

/// A branch padrão: a que o `origin/HEAD` aponta; sem remoto, `main` ou `master` se existirem.
pub fn default_branch(root: &Path) -> Option<String> {
    if let Some(r) = git(root, &["symbolic-ref", "--short", "refs/remotes/origin/HEAD"]) {
        let name = r.trim().trim_start_matches("origin/");
        if !name.is_empty() {
            return Some(name.to_string());
        }
    }
    ["main", "master"].into_iter().find(|b| git(root, &["rev-parse", "--verify", "-q", &format!("refs/heads/{b}")]).is_some()).map(str::to_string)
}

/// `git checkout <branch>` sem forçar; `false` se o Git recusou.
pub fn checkout(root: &Path, branch: &str) -> bool {
    git(root, &["checkout", "-q", branch]).is_some()
}

/// Os worktrees ligados (sem o principal): caminho de cada um.
pub fn linked_worktrees(root: &Path) -> Vec<PathBuf> {
    let text = git(root, &["worktree", "list", "--porcelain"]).unwrap_or_default();
    text.lines().filter_map(|l| l.strip_prefix("worktree ")).skip(1).map(PathBuf::from).collect()
}

/// `git worktree remove` sem `--force`: `false` se o Git recusou (por exemplo, mudança local).
pub fn worktree_remove_plain(root: &Path, path: &Path) -> bool {
    git(root, &["worktree", "remove", &path.to_string_lossy()]).is_some()
}

/// A base da integração: `origin/HEAD` se existir, senão `main`, senão `master` (nome da ref).
pub fn base_ref(root: &Path) -> Option<String> {
    if let Some(r) = git(root, &["symbolic-ref", "--short", "refs/remotes/origin/HEAD"]).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
        return Some(r);
    }
    ["main", "master"].into_iter().find(|b| git(root, &["rev-parse", "--verify", "-q", &format!("refs/heads/{b}")]).is_some()).map(str::to_string)
}

/// O ancestral comum de `a` e `b`.
pub fn merge_base(root: &Path, a: &str, b: &str) -> Option<String> {
    git(root, &["merge-base", a, b]).map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

/// De onde a branch local `branch` saiu (o commit da sua criação no reflog), se o reflog existe.
pub fn branch_origin(root: &Path, branch: &str) -> Option<String> {
    let log = git(root, &["reflog", "show", "--format=%H", &format!("refs/heads/{branch}")])?;
    log.lines().last().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

/// Quantos commits `tip` tem que `from` não tem.
pub fn count_between(root: &Path, from: &str, tip: &str) -> usize {
    git(root, &["rev-list", "--count", &format!("{from}..{tip}")]).and_then(|s| s.trim().parse().ok()).unwrap_or(0)
}

/// Arquivos que o diff `from..tip` toca (inclusive apagados).
pub fn diff_files(root: &Path, from: &str, tip: &str) -> Vec<String> {
    git(root, &["diff", "--name-only", "-z", from, tip])
        .map(|out| out.split('\0').filter(|p| !p.is_empty()).map(str::to_string).collect())
        .unwrap_or_default()
}

/// Mensagens completas e arquivos tocados pelos commits de `from..tip`.
pub fn messages_and_files(root: &Path, from: &str, tip: &str) -> (String, Vec<String>) {
    let range = format!("{from}..{tip}");
    let msgs = git(root, &["log", "--format=%B%x00", &range]).unwrap_or_default();
    let files = git(root, &["log", "--name-only", "--format=", "-z", &range]).unwrap_or_default();
    (msgs, files.split(|c| c == '\0' || c == '\n').filter(|p| !p.is_empty()).map(str::to_string).collect())
}
