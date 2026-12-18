//! Gancho `guard`: o plugin protege a si mesmo. Num `PreToolUse`, se a ferramenta mexe num arquivo do próprio plugin
//! (`plugins/`, `motor/`, `tools/` e o `README.md` do repositório; sem repositório, a pasta do plugin), responde "pergunte ao
//! dono". Vale em toda sessão em que o plugin está ligado, em qualquer pasta, e viaja com o plugin.
//!
//! shortcut: no Bash é heurística (caminho do plugin no comando ou cwd dentro dele + verbo de escrita fora de aspas); um script
//! que abre o arquivo por dentro (`python -c`) não é visto. Vale subir o rigor se aparecer contorno.
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// A pasta do plugin: `CLAUDE_PLUGIN_ROOT` (o Claude Code a põe no ambiente do gancho) ou a do binário (`<plugin>/bin/fullchico`).
fn plugin_dir() -> Option<(PathBuf, Option<String>)> {
    let env = std::env::var("CLAUDE_PLUGIN_ROOT").ok().filter(|v| !v.is_empty());
    let raw = env.clone().map(PathBuf::from).or_else(|| std::env::current_exe().ok()?.parent()?.parent().map(Path::to_path_buf))?;
    Some((raw.canonicalize().ok()?, env))
}

/// O que o plugin protege: dentro de um repositório, `plugins/`, `motor/`, `tools/` e `README.md`; fora dele, a própria pasta.
fn protected(dir: &Path) -> Vec<PathBuf> {
    match dir.ancestors().find(|a| a.join(".git").exists()) {
        Some(root) => ["plugins", "motor", "tools", "README.md"].iter().map(|p| root.join(p)).collect(),
        None => vec![dir.to_path_buf()],
    }
}

/// O caminho como o disco o vê: resolve links; arquivo que ainda não existe resolve pela pasta onde nasceria.
fn real(path: &Path) -> PathBuf {
    if let Ok(p) = path.canonicalize() {
        return p;
    }
    match (path.parent().and_then(|d| d.canonicalize().ok()), path.file_name()) {
        (Some(d), Some(n)) => d.join(n),
        _ => path.to_path_buf(),
    }
}

fn inside(path: &Path, roots: &[PathBuf]) -> bool {
    roots.iter().any(|r| path.starts_with(r))
}

/// O comando sem o que está entre aspas (mensagem de commit, texto de `echo` não são verbos nem redirecionamento).
fn unquoted(cmd: &str) -> String {
    let (mut out, mut q) = (String::new(), None);
    for c in cmd.chars() {
        match (q, c) {
            (None, '\'' | '"') => q = Some(c),
            (Some(k), c) if c == k => q = None,
            (None, c) => out.push(c),
            _ => {}
        }
    }
    out
}

/// O comando escreve ou apaga arquivo (redirecionamento fora de aspas, `sed -i`, `mv`, `cp`, `rm`, `git checkout` etc.)?
fn writes(cmd: &str) -> bool {
    let c = unquoted(cmd);
    let c = ["2>&1", "1>&2", ">&2", "&>/dev/null", "2>/dev/null", "> /dev/null", ">/dev/null"].iter().fold(c, |c, h| c.replace(h, " "));
    if c.contains('>') {
        return true;
    }
    let words: Vec<&str> = c.split(|ch: char| ch.is_whitespace() || ";|&()".contains(ch)).filter(|w| !w.is_empty()).collect();
    words.iter().enumerate().any(|(i, w)| {
        let rest = &words[i + 1..];
        match w.rsplit('/').next().unwrap_or(w) {
            "tee" | "mv" | "cp" | "rm" | "rmdir" | "touch" | "chmod" | "truncate" | "dd" | "ln" => true,
            "sed" => rest.iter().any(|a| a.starts_with("-i") || *a == "--in-place"),
            "perl" | "ruby" => rest.iter().any(|a| a.starts_with("-pi") || a.starts_with("-i")),
            _ => false,
        }
    })
}

/// O subcomando do git, pulando as opções que vêm antes dele (`-C <pasta>`, `-c <chave=valor>`, `--no-pager`).
fn git_subcommand<'a>(rest: &[&'a str]) -> Option<&'a str> {
    let mut it = rest.iter();
    while let Some(w) = it.next() {
        match *w {
            "-C" | "-c" => {
                it.next();
            }
            w if w.starts_with('-') => {}
            w => return Some(w),
        }
    }
    None
}

/// O comando é um `git` que reescreve a árvore de trabalho (`checkout`, `restore`, `reset`, `clean`, `apply`, `rebase`, `stash`)?
fn git_rewrites(cmd: &str) -> bool {
    let c = unquoted(cmd);
    let words: Vec<&str> = c.split(|ch: char| ch.is_whitespace() || ";|&()".contains(ch)).filter(|w| !w.is_empty()).collect();
    words.iter().enumerate().any(|(i, w)| {
        w.rsplit('/').next() == Some("git") && matches!(git_subcommand(&words[i + 1..]), Some("checkout" | "restore" | "reset" | "clean" | "apply" | "rebase" | "stash"))
    })
}

fn ask(what: &str) -> Value {
    json!({"hookSpecificOutput": {"hookEventName": "PreToolUse", "permissionDecision": "ask",
        "permissionDecisionReason": format!("Autoproteção do plugin fullchico: {what}. Só o dono autoriza (ajuste as skills pelo /fullchico:f).")}})
}

/// `PreToolUse`: `Some(pergunte ao dono)` se a ferramenta mexe no plugin; `None` deixa seguir.
pub(crate) fn run(payload: &Value) -> Option<Value> {
    let (dir, env_raw) = plugin_dir()?;
    let roots: Vec<PathBuf> = protected(&dir).iter().map(|r| real(r)).collect();
    let tool = payload.get("tool_name")?.as_str()?;
    let input = payload.get("tool_input")?;
    let cwd = payload.get("cwd").and_then(Value::as_str).map(PathBuf::from).unwrap_or_default();
    if !matches!(tool, "Edit" | "Write" | "MultiEdit" | "NotebookEdit" | "Bash") {
        return None;
    }
    if let Some(file) = ["file_path", "notebook_path"].iter().find_map(|k| input.get(*k).and_then(Value::as_str)) {
        let p = PathBuf::from(file);
        let abs = if p.is_absolute() { p } else { cwd.join(p) };
        return inside(&real(&abs), &roots).then(|| ask(&format!("{tool} em {file}")));
    }
    let cmd = input.get("command").and_then(Value::as_str).filter(|_| tool == "Bash")?;
    let home = std::env::var("HOME").unwrap_or_default();
    let raw_dir = env_raw.as_deref().map(PathBuf::from);
    let mut names: Vec<String> = roots.iter().map(|r| r.display().to_string()).collect();
    if let Some(raw) = &raw_dir {
        names.push(raw.display().to_string());
        names.extend(protected(raw).iter().map(|r| r.display().to_string()));
    }
    let repo_roots: Vec<PathBuf> = [Some(dir.clone()), raw_dir].into_iter().flatten().filter_map(|d| d.ancestors().find(|a| a.join(".git").exists()).map(Path::to_path_buf)).collect();
    let tilde = |n: &String| (!home.is_empty() && n.starts_with(&home)).then(|| format!("~{}", &n[home.len()..]));
    let mut repo_names: Vec<String> = repo_roots.iter().map(|r| r.display().to_string()).chain(repo_roots.iter().map(|r| real(r).display().to_string())).collect();
    names.extend(names.clone().iter().filter_map(tilde));
    repo_names.extend(repo_names.clone().iter().filter_map(tilde));
    let in_cwd = inside(&real(&cwd), &roots);
    let mentions = in_cwd || names.iter().any(|n| cmd.contains(n.as_str()));
    let repo_mentioned = repo_names.iter().any(|n| cmd.contains(n.as_str())) || repo_roots.iter().any(|r| real(&cwd).starts_with(real(r)));
    if (mentions && writes(cmd)) || (repo_mentioned && git_rewrites(cmd)) {
        return Some(ask("comando de terminal que escreve ou apaga arquivo do plugin"));
    }
    None
}
