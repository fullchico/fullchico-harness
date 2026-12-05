//! Guardrail de exposição: o que entra em `docs/` vai ao repositório (e ao GitHub, pelo PR). Caminho absoluto de máquina,
//! e-mail, chave ou token e valor do `.env` não entram: o `PreToolUse` nega a escrita (Write, Edit, MultiEdit, NotebookEdit)
//! e, depois de um comando de terminal, o `PostToolUse` confere os arquivos de `docs/` que mudaram.
use crate::base::git;
use serde_json::Value;
use std::path::{Path, PathBuf};

/// Valores do `.env` com menos caracteres que isto não contam (`true`, `3000`, `dev`).
const MIN_ENV_VALUE: usize = 8;

/// Só as variáveis do `.env` com um destes trechos no nome (sem diferenciar maiúsculas) guardam segredo.
const SECRET_NAMES: [&str; 7] = ["KEY", "TOKEN", "SECRET", "PASS", "PASSWORD", "DSN", "PRIVATE"];

fn word_char(c: char) -> bool {
    c.is_ascii_alphanumeric()
}

/// `prefix` seguido de ao menos `min` caracteres de `charset`, e sem letra ou dígito colado antes (`risk-x` não é `sk-`).
fn token(text: &str, prefix: &str, min: usize, charset: impl Fn(char) -> bool) -> bool {
    text.match_indices(prefix).any(|(i, _)| {
        let before_ok = text[..i].chars().next_back().is_none_or(|c| !word_char(c));
        let run = text[i + prefix.len()..].chars().take_while(|c| charset(*c)).count();
        before_ok && run >= min
    })
}

fn key_token(text: &str) -> Option<&'static str> {
    let alnum_dash = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    let alnum = |c: char| c.is_ascii_alphanumeric();
    if token(text, "sk-", 16, alnum_dash) {
        return Some("chave de API (sk-)");
    }
    if token(text, "ghp_", 20, alnum) || token(text, "gho_", 20, alnum) {
        return Some("token do GitHub");
    }
    if token(text, "github_pat_", 20, alnum_dash) {
        return Some("token do GitHub (github_pat_)");
    }
    if token(text, "AKIA", 16, |c| c.is_ascii_uppercase() || c.is_ascii_digit()) {
        return Some("chave da AWS (AKIA)");
    }
    if token(text, "xoxb-", 10, alnum_dash) || token(text, "xoxp-", 10, alnum_dash) {
        return Some("token do Slack");
    }
    if has_jwt(text) {
        return Some("JWT");
    }
    text.lines()
        .any(|l| l.contains("-----BEGIN") && l.contains("PRIVATE KEY-----"))
        .then_some("chave privada")
}

/// `eyJ<...>.eyJ<...>.<...>`: três partes base64url, as duas primeiras começando em `eyJ` (cabeçalho e carga de um JWT).
fn has_jwt(text: &str) -> bool {
    let b64 = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    text.match_indices("eyJ").any(|(i, _)| {
        if text[..i].chars().next_back().is_some_and(|c| word_char(c) || c == '.') {
            return false;
        }
        let rest = &text[i..];
        let head = rest.chars().take_while(|c| b64(*c)).count();
        let Some(after) = rest[head..].strip_prefix('.') else { return false };
        if !after.starts_with("eyJ") {
            return false;
        }
        let body = after.chars().take_while(|c| b64(*c)).count();
        let Some(sig) = after[body..].strip_prefix('.') else { return false };
        sig.chars().take_while(|c| b64(*c)).count() > 0
    })
}

/// `/Users/<x>/`, `/home/<x>/` ou `C:\Users\`: o caminho de uma máquina, não do projeto.
fn machine_path(text: &str) -> bool {
    // o caminho precisa começar solto no texto: `src/Users/x/` é relativo, `file:///Users/x/` não importa aqui
    let loose = |before: Option<char>| before.is_none_or(|c| !(c.is_alphanumeric() || "./_-~\\".contains(c)));
    for root in ["/Users/", "/home/"] {
        for (i, _) in text.match_indices(root) {
            let rest = &text[i + root.len()..];
            let name = rest.chars().take_while(|c| !c.is_whitespace() && !"/\"'`)<>".contains(*c)).count();
            // `/Users/<nome>` é a pasta pessoal do macOS, vale sem a barra final; `/home/<x>` só com ela (`/home/profile` é rota)
            let ends_ok = root == "/Users/" || rest[name..].starts_with('/');
            if loose(text[..i].chars().next_back()) && name > 0 && ends_ok {
                return true;
            }
        }
    }
    let flat = text.replace("\\\\", "\\").to_lowercase();
    [":\\users\\", ":/users/"]
        .iter()
        .any(|p| flat.match_indices(p).any(|(i, _)| flat[..i].chars().next_back().is_some_and(|c| c.is_ascii_alphabetic())))
}

/// `fulano@dominio.com`: texto antes e depois do `@`, e o domínio com ponto e final alfabético. `fulano@dominio` e `@types/node` não casam.
fn has_email(text: &str) -> bool {
    let local_char = |c: char| c.is_ascii_alphanumeric() || "._%+-".contains(c);
    text.match_indices('@').any(|(i, _)| {
        let local = text[..i].chars().rev().take_while(|c| local_char(*c)).count();
        let domain: String = text[i + 1..].chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '.').collect();
        let domain = domain.trim_end_matches(['.', '-']);
        let labels: Vec<&str> = domain.split('.').collect();
        let tld_ok = labels.last().is_some_and(|t| t.len() >= 2 && t.chars().all(|c| c.is_ascii_alphabetic()));
        let ssh_git = local == 3 && &text[i - 3..i] == "git"; // `git@github.com:dono/repo.git` é remoto SSH, não e-mail
        local > 0 && !ssh_git && labels.len() >= 2 && labels.iter().all(|l| !l.is_empty()) && tld_ok
    })
}

/// Valores literais de um arquivo `.env` (`CHAVE=valor`, com ou sem aspas e `export`), de 8+ caracteres.
fn env_values(file: &Path) -> Vec<String> {
    let Ok(text) = std::fs::read_to_string(file) else { return vec![] };
    text.lines()
        .filter_map(|l| {
            let l = l.trim();
            let l = l.strip_prefix("export ").unwrap_or(l);
            if l.starts_with('#') {
                return None;
            }
            let (name, v) = l.split_once('=')?;
            let upper = name.to_uppercase();
            if !SECRET_NAMES.iter().any(|n| upper.contains(n)) {
                return None;
            }
            let v = v.trim().trim_matches(['"', '\'']);
            (v.chars().count() >= MIN_ENV_VALUE).then(|| v.to_string())
        })
        .collect()
}

/// Os valores do `.env` do projeto (da raiz e, num worktree, do worktree principal onde o arquivo ignorado mora).
fn project_env(root: &Path) -> Vec<String> {
    let mut out = env_values(&root.join(".env"));
    if let Some(main) = git::main_worktree(root).filter(|m| m != root) {
        out.extend(env_values(&main.join(".env")));
    }
    out
}

/// O tipo do que `text` expõe, se expõe algo.
pub fn find(text: &str, root: &Path) -> Option<String> {
    if machine_path(text) {
        return Some("caminho absoluto de máquina".into());
    }
    if has_email(text) {
        return Some("e-mail".into());
    }
    if let Some(kind) = key_token(text) {
        return Some(kind.into());
    }
    project_env(root).iter().any(|v| text.contains(v.as_str())).then(|| "valor do .env".into())
}

pub fn denial(kind: &str) -> String {
    format!("Ciclo Matt — use caminho relativo à raiz do projeto; segredo e dado pessoal não entram em docs/ (achei: {kind}).")
}

/// A raiz do projeto de `cwd`: a do repositório Git, ou a do tracker; sem nenhum, o próprio `cwd`.
pub fn project_root(cwd: &Path) -> PathBuf {
    crate::base::marks::git_root(cwd).or_else(|| crate::base::marks::find_root(cwd)).unwrap_or_else(|| cwd.to_path_buf())
}

/// O arquivo (relativo à raiz) está em `docs/`?
pub fn in_docs(rel: &Path) -> bool {
    rel.components().next().is_some_and(|c| c.as_os_str().to_string_lossy().eq_ignore_ascii_case("docs"))
}

/// Arquivos de texto de `docs/` com mais que isto não são lidos.
const MAX_SCAN_BYTES: u64 = 2_000_000;

/// O que um arquivo de `docs/` (relativo à raiz) expõe, lendo-o do disco.
pub fn find_in_file(root: &Path, rel: &str) -> Option<String> {
    let full = root.join(rel);
    if std::fs::metadata(&full).ok()?.len() > MAX_SCAN_BYTES {
        return None;
    }
    find(&std::fs::read_to_string(full).ok()?, root)
}

/// O conteúdo final do arquivo `abs` depois da ferramenta: Write é o `content`; Edit e MultiEdit aplicam as trocas ao que está
/// no disco (a troca que não acha o trecho só acrescenta o texto novo); NotebookEdit soma o disco e a nova fonte.
pub fn final_text(tool: &str, input: &Value, abs: &Path) -> Option<String> {
    let disk = || std::fs::read_to_string(abs).unwrap_or_default();
    let apply = |text: String, old: &str, new: &str, all: bool| -> String {
        if !old.is_empty() && text.contains(old) {
            if all { text.replace(old, new) } else { text.replacen(old, new, 1) }
        } else {
            format!("{text}\n{new}")
        }
    };
    let s = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    match tool {
        "Write" => Some(s(input, "content")),
        "Edit" => Some(apply(disk(), &s(input, "old_string"), &s(input, "new_string"), input.get("replace_all").and_then(Value::as_bool) == Some(true))),
        "MultiEdit" => Some(input.get("edits")?.as_array()?.iter().fold(disk(), |t, e| {
            apply(t, &s(e, "old_string"), &s(e, "new_string"), e.get("replace_all").and_then(Value::as_bool) == Some(true))
        })),
        "NotebookEdit" => Some(format!("{}\n{}", disk(), s(input, "new_source"))),
        _ => None,
    }
}

/// Tudo o que `docs/` (qualquer caixa) do projeto expõe hoje: (arquivo relativo, tipo).
pub fn scan_docs(root: &Path) -> Vec<(String, String)> {
    fn walk(root: &Path, dir: &Path, out: &mut Vec<(String, String)>) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        let mut entries: Vec<_> = rd.flatten().collect();
        entries.sort_by_key(|e| e.file_name());
        for e in entries {
            let p = e.path();
            if p.is_dir() {
                walk(root, &p, out);
            } else if let Some(rel) = p.strip_prefix(root).ok().and_then(Path::to_str) {
                if let Some(kind) = find_in_file(root, rel) {
                    out.push((rel.to_string(), kind));
                }
            }
        }
    }
    let mut out = vec![];
    if let Ok(rd) = std::fs::read_dir(root) {
        let mut dirs: Vec<_> = rd.flatten().filter(|e| e.path().is_dir() && e.file_name().to_string_lossy().eq_ignore_ascii_case("docs")).collect();
        dirs.sort_by_key(|e| e.file_name());
        for d in dirs {
            walk(root, &d.path(), &mut out);
        }
    }
    out
}
