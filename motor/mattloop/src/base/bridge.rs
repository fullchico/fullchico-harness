//! Ponte: acha o SKILL.md da skill do Matt na versão instalada.
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

const MATT_PLUGIN_PREFIX: &str = "mattpocock-skills@";
const PONYTAIL_PLUGIN_PREFIX: &str = "ponytail@";
/// Plugins da v5 (e o que saiu do cinto): o doctor os lista como resto e o radar os marca fora do cinto.
pub(crate) const V5_PLUGINS: [&str; 3] = ["tr@", "memory@", "superpowers@"];

pub(crate) fn plugins_file() -> Option<PathBuf> {
    std::env::var_os("MATTLOOP_PLUGINS_FILE")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".claude/plugins/installed_plugins.json")))
}

pub fn version_key(v: &str) -> Vec<u64> {
    v.split('.').map(|p| p.parse().unwrap_or(0)).collect()
}

#[derive(Deserialize)]
struct Install {
    #[serde(rename = "installPath")]
    install_path: PathBuf,
    #[serde(default)]
    version: String,
}

#[derive(Deserialize)]
struct Installed {
    plugins: HashMap<String, serde_json::Value>,
}

/// O SKILL.md da skill `name`: no plugin do Matt (qualquer chave `mattpocock-skills@...`) ou do ponytail (`ponytail@...`),
/// no projeto (`.claude/skills`) ou na casa do usuário (`~/.claude/skills`).
pub fn skill_path(from: &Path, name: &str) -> Option<PathBuf> {
    let project = crate::base::marks::find_root(from).unwrap_or_else(|| from.to_path_buf());
    from_plugin(name)
        .or_else(|| direct(&project.join(".claude/skills"), name))
        .or_else(|| direct(&PathBuf::from(std::env::var_os("HOME")?).join(".claude/skills"), name))
}

/// Algum plugin cuja chave começa com `prefix` (ex. `mattpocock-skills@`) está instalado?
pub fn plugin_installed(prefix: &str) -> bool {
    let Some(text) = plugins_file().and_then(|f| fs::read_to_string(f).ok()) else { return false };
    serde_json::from_str::<Installed>(&text).is_ok_and(|i| i.plugins.keys().any(|k| k.starts_with(prefix)))
}

pub const MATT_PREFIX: &str = MATT_PLUGIN_PREFIX;

/// Aviso ao modelo quando a skill exigida não está instalada: segue-se sem a leitura.
pub fn missing_skill_text(name: &str) -> String {
    format!("Ciclo Matt — não achei a skill {name} instalada (mattpocock-skills); seguindo sem a leitura.")
}

/// Chaves (`nome@marketplace`) de todos os plugins instalados.
pub fn installed_keys() -> Vec<String> {
    let Some(text) = plugins_file().and_then(|f| fs::read_to_string(f).ok()) else { return vec![] };
    serde_json::from_str::<Installed>(&text).map(|i| i.plugins.into_keys().collect()).unwrap_or_default()
}

/// Pasta de instalação (a versão mais nova) do plugin `key`.
pub fn install_path(key: &str) -> Option<PathBuf> {
    let text = fs::read_to_string(plugins_file()?).ok()?;
    let installed: Installed = serde_json::from_str(&text).ok()?;
    let v = installed.plugins.get(key)?.clone();
    serde_json::from_value::<Vec<Install>>(v).ok()?.into_iter().max_by_key(|i| version_key(&i.version)).map(|i| i.install_path)
}

fn direct(dir: &Path, name: &str) -> Option<PathBuf> {
    Some(dir.join(name).join("SKILL.md")).filter(|p| p.is_file())
}

fn from_plugin(name: &str) -> Option<PathBuf> {
    let text = fs::read_to_string(plugins_file()?).ok()?;
    let installed: Installed = serde_json::from_str(&text).ok()?;
    [MATT_PLUGIN_PREFIX, PONYTAIL_PLUGIN_PREFIX].into_iter().find_map(|prefix| {
        let best = installed
            .plugins
            .iter()
            .filter(|(k, _)| k.starts_with(prefix))
            .filter_map(|(_, v)| serde_json::from_value::<Vec<Install>>(v.clone()).ok())
            .flatten()
            .max_by_key(|i| version_key(&i.version))?;
        find(&best.install_path.join("skills"), name)
    })
}

fn find(dir: &Path, name: &str) -> Option<PathBuf> {
    for e in fs::read_dir(dir).ok()?.flatten() {
        let p = e.path();
        if p.is_dir() {
            if p.file_name()?.to_str()? == name && p.join("SKILL.md").is_file() {
                return Some(p.join("SKILL.md"));
            }
            if let Some(f) = find(&p, name) {
                return Some(f);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    #[test]
    fn versions_compare_numerically() {
        assert!(super::version_key("1.10.0") > super::version_key("1.9.2"));
    }
}

/// O JSON de bloqueio de um gancho (`Stop` e `PostToolUse`).
pub fn block(reason: impl Into<String>) -> Value {
    json!({"decision": "block", "reason": reason.into()})
}
