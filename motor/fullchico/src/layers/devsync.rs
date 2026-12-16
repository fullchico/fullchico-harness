//! `fullchico dev-sync <projeto>`: liga um projeto ao `fullchico` vivo deste repositório, sem publicar.
//! Para marketplace local o Claude Code lê o plugin direto da pasta de origem (provado em 2026-12-03), então o
//! marketplace fixo `fullchico-local` em `~/.claude/fullchico-local` tem um link `fullchico` para `plugins/fullchico` daqui; o projeto instala
//! `fullchico@fullchico-local` (escopo de projeto), trocando outra instalação de `fullchico` que tenha. Quem compila é `tools/build-fullchico`.
use crate::base::exec;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::Duration;

const PLUGIN: &str = "fullchico";
const MARKET: &str = "fullchico-local";
/// O marketplace do modo dev: aponta para o repositório do binário que rodou `dev-sync --dev`.
const DEV_MARKET: &str = "fullchico-dev";
const V5: [&str; 2] = ["tr@fullchico", "memory@fullchico"];
const DEPENDENCY_MARKETS: [&str; 2] = ["claude-plugins-official", "ponytail"];
const CLAUDE_TIMEOUT: Duration = Duration::from_secs(120);

/// O repositório do harness: o primeiro ancestral do binário com `plugins/fullchico/core-versions.json`.
pub(crate) fn source() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?.canonicalize().ok()?;
    exe.ancestors().find(|a| a.join("plugins").join(PLUGIN).join("core-versions.json").is_file()).map(Path::to_path_buf)
}

fn claude(cwd: &Path, args: &[&str]) -> Result<String, String> {
    let out = std::process::Command::new("claude").args(args).current_dir(cwd).output().map_err(|e| format!("não rodei `claude`: {e}"))?;
    let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)).trim().to_string();
    if out.status.success() { Ok(text) } else { Err(text) }
}

/// `~/.claude/<market>` com o link para o plugin daqui, registrado no Claude. Devolve a pasta para onde o link aponta:
/// o link estável que já aponta para um plugin válido não é movido (rodar o binário dev não arrasta os outros projetos).
fn ensure_market(src: &Path, market: &str) -> Result<PathBuf, String> {
    let home = PathBuf::from(std::env::var_os("HOME").ok_or("sem HOME")?).join(".claude").join(market);
    std::fs::create_dir_all(home.join(".claude-plugin")).map_err(|e| e.to_string())?;
    let link = home.join(PLUGIN);
    if let Ok(meta) = link.symlink_metadata() {
        if !meta.file_type().is_symlink() {
            return Err(format!("{} existe e não é um link; não apago: tire à mão e rode de novo", link.display()));
        }
    }
    let mut target = src.join("plugins").join(PLUGIN);
    if market == MARKET && link.join("core-versions.json").is_file() {
        target = std::fs::read_link(&link).map_err(|e| e.to_string())?;
    } else {
        if link.symlink_metadata().is_ok() {
            std::fs::remove_file(&link).map_err(|e| e.to_string())?;
        }
        std::os::unix::fs::symlink(&target, &link).map_err(|e| e.to_string())?;
    }
    let manifest = json!({
        "name": market,
        "owner": {"name": "FullChico"},
        "description": "FullChico Harness (fullchico) em desenvolvimento: lê direto do repositório local.",
        "plugins": [{"name": PLUGIN, "source": format!("./{PLUGIN}"), "description": "FullChico Harness (fullchico) — desenvolvimento local."}],
        "allowCrossMarketplaceDependenciesOn": DEPENDENCY_MARKETS,
    });
    let text = serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())? + "\n";
    std::fs::write(home.join(".claude-plugin/marketplace.json"), text).map_err(|e| e.to_string())?;
    let home_s = home.to_string_lossy().into_owned();
    claude(&home, &["plugin", "marketplace", "update", market])
        .or_else(|_| claude(&home, &["plugin", "marketplace", "add", &home_s]))
        .map(|_| target)
        .map_err(|e| format!("não registrei o marketplace {market}: {e}"))
}

/// As chaves `enabledPlugins` ligadas nas settings do projeto.
fn project_plugins(project: &Path) -> Vec<String> {
    let mut on: Vec<String> = vec![];
    for name in ["settings.json", "settings.local.json"] {
        let Ok(text) = std::fs::read_to_string(project.join(".claude").join(name)) else { continue };
        let Ok(doc) = serde_json::from_str::<Value>(&text) else { continue };
        for (k, v) in doc["enabledPlugins"].as_object().into_iter().flatten() {
            if v.as_bool() == Some(true) && !on.contains(k) {
                on.push(k.clone());
            }
        }
    }
    on
}

/// Projeto inválido (erro de uso, saída 2) ou falha no caminho (saída 1).
pub(crate) enum SyncError {
    Usage(String),
    Failed(String),
}

impl std::fmt::Display for SyncError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            SyncError::Usage(m) | SyncError::Failed(m) => f.write_str(m),
        }
    }
}

/// Liga o projeto ao `fullchico` vivo; devolve as linhas do que fez (os avisos começam com `aviso:`).
pub(crate) fn sync(project: &Path, dev: bool) -> Result<Vec<String>, SyncError> {
    let project = project.canonicalize().map_err(|_| SyncError::Usage(format!("{} não existe", project.display())))?;
    if !project.join(".git").exists() {
        return Err(SyncError::Usage(format!("{} não é um repositório git", project.display())));
    }
    sync_valid(&project, if dev { DEV_MARKET } else { MARKET }).map_err(SyncError::Failed)
}

fn sync_valid(project: &Path, market: &str) -> Result<Vec<String>, String> {
    let project = project.to_path_buf();
    let src = source().ok_or("não achei o repositório do harness a partir do binário")?;
    let target = ensure_market(&src, market)?;
    let wanted = format!("{PLUGIN}@{market}");
    let mut lines = vec![];
    if target != src.join("plugins").join(PLUGIN) {
        lines.push(format!("aviso: o link estável continua em {}; para movê-lo, apague ~/.claude/{MARKET}/{PLUGIN} e rode de novo", target.display()));
    }
    for key in project_plugins(&project) {
        if key.split('@').next() == Some(PLUGIN) && key != wanted {
            lines.push(match claude(&project, &["plugin", "uninstall", &key, "--scope", "project"]) {
                Ok(_) => format!("trocado: {key} saiu do projeto"),
                Err(e) => format!("aviso: não tirei {key}: {e}"),
            });
        }
    }
    if !project_plugins(&project).contains(&wanted) {
        claude(&project, &["plugin", "install", &wanted, "--scope", "project"]).map_err(|e| format!("não instalei {wanted}: {e}"))?;
        lines.push(format!("instalado: {wanted} (escopo de projeto)"));
    }
    for key in project_plugins(&project).iter().filter(|k| V5.contains(&k.as_str())) {
        lines.push(format!("aviso: {key} ainda está ligado neste projeto; os ganchos da v5 rodam junto com o {PLUGIN}"));
    }
    let commit = exec::capture(&src, "git", &["rev-parse", "--short", "HEAD"], CLAUDE_TIMEOUT).unwrap_or_default();
    lines.push(format!("{} usa {wanted}, de {} (binário rodado no commit {}); abra uma sessão nova lá", project.display(), target.display(), commit.trim()));
    Ok(lines)
}

pub fn run(args: &[String]) -> i32 {
    let (dev, project) = match args {
        [flag, project] if flag == "--dev" => (true, project),
        [project] if !project.starts_with('-') => (false, project),
        _ => {
            eprintln!("uso: fullchico dev-sync [--dev] <pasta do projeto>");
            return 2;
        }
    };
    match sync(Path::new(project), dev) {
        Ok(lines) => {
            lines.iter().for_each(|l| println!("dev-sync: {l}"));
            0
        }
        Err(e) => {
            eprintln!("dev-sync: {e}");
            if matches!(e, SyncError::Usage(_)) { 2 } else { 1 }
        }
    }
}
