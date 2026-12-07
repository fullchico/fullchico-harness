//! O núcleo travado: versões aprovadas dos cinco itens (`plugins/fullchico/core-versions.json`) e o que a máquina tem de cada um.
//! Só leitura. Atualizar o núcleo é mudar o arquivo de versões neste repositório.
use super::{bridge, exec};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Onde está o arquivo de versões: `FULLCHICO_CORE_VERSIONS` (testes), senão `CLAUDE_PLUGIN_ROOT`, senão ao lado do binário
/// (`plugins/fullchico/bin/fullchico` → `../core-versions.json`).
pub(crate) fn versions_file() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("FULLCHICO_CORE_VERSIONS") {
        return Some(p.into());
    }
    if let Some(root) = std::env::var_os("CLAUDE_PLUGIN_ROOT").filter(|r| !r.is_empty()) {
        return Some(PathBuf::from(root).join("core-versions.json"));
    }
    // o binário real (não o link no PATH): `plugins/fullchico/bin/fullchico` → `../core-versions.json`; fora do plugin
    // (compilado em `target/`), o do repositório acima
    let exe = std::env::current_exe().ok()?.canonicalize().ok()?;
    let beside = exe.parent()?.parent()?.join("core-versions.json");
    if beside.is_file() {
        return Some(beside);
    }
    exe.ancestors().map(|a| a.join("plugins/fullchico/core-versions.json")).find(|f| f.is_file()).or(Some(beside))
}

/// As versões travadas, ou o motivo de não ter lido (ausente, ilegível, vazio).
pub(crate) fn pinned() -> Result<BTreeMap<String, String>, String> {
    let file = versions_file().ok_or("não achei o arquivo de versões das ferramentas")?;
    let text = std::fs::read_to_string(&file).map_err(|e| format!("não li {}: {e}", file.display()))?;
    let map: BTreeMap<String, String> = serde_json::from_str(&text).map_err(|e| format!("{} ilegível: {e}", file.display()))?;
    if map.is_empty() {
        return Err(format!("{} está vazio", file.display()));
    }
    Ok(map)
}

#[derive(Deserialize)]
struct Entry {
    #[serde(default)]
    scope: String,
    #[serde(default)]
    version: String,
}

/// A versão do plugin `name@*` instalada no escopo `user` (a maior, se houver mais de uma). Instalação só por projeto não conta.
pub(crate) fn user_plugin_version(name: &str) -> Option<String> {
    let text = std::fs::read_to_string(bridge::plugins_file()?).ok()?;
    let doc: serde_json::Value = serde_json::from_str(&text).ok()?;
    let prefix = format!("{name}@");
    doc["plugins"].as_object()?.iter().filter(|(k, _)| k.starts_with(&prefix)).filter_map(|(_, v)| serde_json::from_value::<Vec<Entry>>(v.clone()).ok())
        .flatten().filter(|e| e.scope == "user").map(|e| e.version).max_by_key(|v| bridge::version_key(v))
}

/// O primeiro número `x.y.z` de um texto (`rtk 1.3.0`, `headroom, version 0.45.0`).
pub(crate) fn first_semver(text: &str) -> Option<String> {
    text.split(|c: char| !(c.is_ascii_digit() || c == '.')).map(|t| t.trim_matches('.')).find(|t| t.split('.').count() == 3 && t.split('.').all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))).map(str::to_string)
}

/// A versão do programa, lida de `<program> --version`. `None` = não está no PATH ou não respondeu.
pub(crate) fn program_version(cwd: &Path, program: &str) -> Option<String> {
    first_semver(&exec::capture(cwd, program, &["--version"], Duration::from_secs(5))?)
}
