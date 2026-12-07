//! As chamadas ao `git` do motor, todas com prazo.
use crate::base::exec;
use std::collections::{BTreeMap, BTreeSet};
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

/// O arquivo `rel` está no Git e sem mudança pendente (o que um worktree novo de implementador recebe)?
pub fn committed_clean(root: &Path, rel: &str) -> bool {
    git(root, &["ls-files", "--error-unmatch", "--", rel]).is_some() && git(root, &["status", "--porcelain", "--", rel]).is_some_and(|o| o.trim().is_empty())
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

/// O `HEAD` lido direto dos arquivos do `<git-common-dir>` (sem processo): a branch atual ou o commit solto; `None` se não
/// dá para resolver (quem chama volta ao `git`).
pub fn common_head(common: &Path) -> Option<String> {
    let head = std::fs::read_to_string(common.join("HEAD")).ok()?;
    let head = head.trim();
    let Some(reference) = head.strip_prefix("ref: ") else { return (head.len() == 40).then(|| head.to_string()) };
    if let Ok(sha) = std::fs::read_to_string(common.join(reference)) {
        return Some(sha.trim().to_string()).filter(|s| s.len() == 40);
    }
    let packed = std::fs::read_to_string(common.join("packed-refs")).ok()?;
    packed.lines().find_map(|l| l.strip_suffix(reference).and_then(|s| s.strip_suffix(' ')).map(str::to_string)).filter(|s| s.len() == 40)
}

/// O conteúdo de `path` em `rev` (`git show rev:path`); `None` se não existe lá.
pub fn show(root: &Path, rev: &str, path: &str) -> Option<String> {
    git(root, &["show", &format!("{rev}:{path}")])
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

/// O que as camadas e o setup escrevem no projeto (o contrato que o worktree dos implementadores precisa ver).
const LAYER_PATHS: [&str; 9] = ["CLAUDE.md", "AGENTS.md", "GLOSSARY.md", "docs/agents", "docs/adr", ".claude", ".mcp.json", ".agents", "skills-lock.json"];

/// O caminho é dos que as camadas e o setup escrevem (configuração e contrato, não código do projeto)?
pub fn is_layer_path(path: &str) -> bool {
    LAYER_PATHS.iter().any(|p| path == *p || path.starts_with(&format!("{p}/")))
}

/// Commita só os arquivos mudados da camada `layer` (fora `settings.local.json` e `.claude/worktrees/`), sem levar o que
/// o dono tinha no índice. `Ok(None)`: nada a commitar; `Ok(Some(sha))`: o commit feito.
pub fn commit_layer(root: &Path, layer: &str) -> Result<Option<String>, String> {
    let mut args = vec!["status", "--porcelain", "-uall", "--no-renames", "--"];
    args.extend(LAYER_PATHS);
    let listed = git(root, &args).ok_or("git status falhou")?;
    let files: Vec<String> = listed
        .lines()
        .filter_map(|l| l.get(3..).map(|p| p.trim_matches('"').to_string()))
        .filter(|p| !p.ends_with("settings.local.json") && !p.starts_with(".claude/worktrees/"))
        // em `.agents/` só o texto da skill entra no commit da preparação; script lá é código de demanda
        .filter(|p| !p.starts_with(".agents/") || p.ends_with(".md"))
        .collect();
    if files.is_empty() {
        return Ok(None);
    }
    let mut add = vec!["add", "--"];
    add.extend(files.iter().map(String::as_str));
    git(root, &add).ok_or("git add falhou")?;
    let message = format!("chore(fullchico): preparação {layer}");
    let mut commit = vec!["commit", "-q", "-m", &message, "--"];
    commit.extend(files.iter().map(String::as_str));
    match exec::run(root, "git", &commit, TIMEOUT * 3) {
        Some((true, _)) => Ok(head(root)),
        Some((false, out)) => Err(format!("git commit falhou: {}", out.trim())),
        None => Err("git commit estourou o prazo".into()),
    }
}

/// Commita a camada e conta ao dono; devolve `false` se o commit falhou (a camada fica sem valer no worktree).
pub fn commit_layer_reporting(root: &Path, layer: &str) -> bool {
    match commit_layer(root, layer) {
        Ok(Some(sha)) => {
            println!("commit {} (preparação {layer})", &sha[..sha.len().min(7)]);
            true
        }
        Ok(None) => true,
        Err(e) => {
            eprintln!("a preparação {layer} não foi commitada ({e}); commite os arquivos dela antes da demanda");
            false
        }
    }
}
