//! Fotografia da suíte no ponto de partida da demanda: o que já falhava antes dela não é dela.
//! O gancho tem 10 s de prazo e a suíte pode levar minutos: o gancho só dispara um processo solto
//! (`fullchico baseline`), que roda a suíte num worktree temporário e grava o resultado no estado.
use crate::base::state::{self, Baseline};
use crate::base::{exec, git};
use crate::layers::contract;
use serde_json::Value;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

/// Prazo da suíte no processo solto.
const SUITE_TIMEOUT: Duration = Duration::from_secs(300);
const MAX_SUMMARY: usize = 600;

/// O projeto tem script de teste verdadeiro segundo o `analysis.json` do doctor (achado `project.script.test` ok)?
fn has_test_script(root: &Path) -> bool {
    let Some(doc) = contract::path(root, "analysis.json")
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
    else {
        return false;
    };
    doc["findings"].as_array().is_some_and(|f| f.iter().any(|x| x["id"] == "project.script.test" && x["ok"] == true))
        && doc["scripts"]["raiz"]["test"].is_string()
}

/// O gerenciador do projeto pelo lockfile.
fn manager(root: &Path) -> &'static str {
    let has = |f: &str| root.join(f).is_file();
    if has("pnpm-lock.yaml") {
        "pnpm"
    } else if has("yarn.lock") {
        "yarn"
    } else if has("bun.lock") || has("bun.lockb") {
        "bun"
    } else {
        "npm"
    }
}

/// Primeira vez que a demanda `slug` entra na execução: dispara (sem esperar) a fotografia da suíte no HEAD atual.
/// Sem script de teste, sem commit ou com a fotografia já disparada, não faz nada.
pub fn ensure(root: &Path, slug: &str) {
    if state::load(root).baseline_started.contains(slug) || !has_test_script(root) {
        return;
    }
    let Some(head) = git::head(root) else { return };
    if !state::claim_baseline(root, slug) {
        return;
    }
    let Ok(exe) = std::env::current_exe() else { return };
    let _ = Command::new(exe)
        .args(["baseline", &root.to_string_lossy(), slug, &head])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn();
}

/// As últimas linhas da saída, num texto de até `MAX_SUMMARY` caracteres (o fim, onde ficam as falhas).
fn summarize(out: &str) -> String {
    let lines: Vec<&str> = out.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let tail = lines[lines.len().saturating_sub(12)..].join(" | ");
    let n = tail.chars().count();
    if n <= MAX_SUMMARY {
        tail
    } else {
        format!("…{}", tail.chars().skip(n - MAX_SUMMARY + 1).collect::<String>())
    }
}

/// O processo solto: roda a suíte no `head` num worktree temporário (sempre removido) e grava a fotografia.
pub fn run(root: &Path, slug: &str, head: &str) {
    let Some(common) = git::common_dir(root) else { return };
    let dir = common.join("fullchico").join(format!("baseline-{slug}"));
    git::worktree_remove(root, &dir);
    let result = (|| {
        if !git::worktree_add_detached(root, &dir, head) {
            return Err("não consegui criar o worktree temporário".to_string());
        }
        // dependências não são versionadas: sem elas a suíte falharia por falta delas, não por falha real
        let modules = root.join("node_modules");
        if modules.is_dir() {
            let _ = std::os::unix::fs::symlink(&modules, dir.join("node_modules"));
        }
        let cmd = format!("{} run test 2>&1", manager(&dir));
        match exec::run(&dir, "sh", &["-c", &cmd], SUITE_TIMEOUT) {
            Some((ok, out)) => Ok(Baseline { ok, summary: if ok { String::new() } else { summarize(&out) }, error: None }),
            None => Err("a suíte não rodou ou estourou o prazo".to_string()),
        }
    })();
    git::worktree_remove(root, &dir);
    let b = result.unwrap_or_else(|e| Baseline { ok: false, summary: String::new(), error: Some(e) });
    state::set_baseline(root, slug, b);
}

/// O que o texto do ciclo diz sobre a fotografia: a suíte vermelha no ponto de partida, ou o aviso de que não houve fotografia.
pub fn note(root: &Path, slug: &str, stage_is_execution: bool) -> String {
    let st = state::load(root);
    match st.baseline.get(slug) {
        Some(b) if b.error.is_none() && !b.ok => " A suíte já falhava no ponto de partida (registrado como demanda sugerida, vai para a retro). \
Essas falhas não são desta demanda: a exigência de suíte verde vale para o que esta demanda criou ou mudou; não pergunte ao dono, \
não edite esses testes; marque os tickets como resolvidos quando o que eles pedem estiver feito."
            .to_string(),
        Some(Baseline { error: Some(e), .. }) if stage_is_execution => {
            format!(" Aviso: não consegui fotografar a suíte no ponto de partida ({e}); segue sem a fotografia.")
        }
        _ => String::new(),
    }
}
