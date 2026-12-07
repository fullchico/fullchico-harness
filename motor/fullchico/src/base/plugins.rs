//! `enabledPlugins` dos settings: o que está ligado no projeto e no usuário.
use super::json::{home, read_json};
use serde_json::Value;

/// O que o settings diz de `prefix@*`: `Some(true)` se algum está ligado, `Some(false)` se só há desligados, `None` se não cita.
fn setting_of(settings: &Value, prefix: &str) -> Option<bool> {
    let m = settings["enabledPlugins"].as_object()?;
    let mut seen = None;
    for (_, v) in m.iter().filter(|(k, _)| k.starts_with(prefix)) {
        match v.as_bool() {
            Some(true) => return Some(true),
            Some(false) => seen = Some(false),
            None => {}
        }
    }
    seen
}

/// O plugin está ligado neste settings (sem olhar o do usuário)?
pub(crate) fn enabled_here(settings: &Value, prefix: &str) -> bool {
    setting_of(settings, prefix) == Some(true)
}

/// Plugin ativo no projeto: o settings do projeto manda (`false` desliga); sem menção, vale o do usuário (`~/.claude/settings.json`).
pub(crate) fn enabled(settings: &Value, prefix: &str) -> bool {
    setting_of(settings, prefix).or_else(|| setting_of(&read_json(&home().join(".claude/settings.json")), prefix)) == Some(true)
}

/// Plugins ligados (`chave`, `é do usuário`): os do projeto e os do usuário que o projeto não cita.
pub(crate) fn active_plugin_keys(project_settings: &Value) -> Vec<(String, bool)> {
    let on = |s: &Value| -> Vec<String> {
        s["enabledPlugins"].as_object().map(|m| m.iter().filter(|(_, v)| v.as_bool() == Some(true)).map(|(k, _)| k.clone()).collect()).unwrap_or_default()
    };
    let mut out: Vec<(String, bool)> = on(project_settings).into_iter().map(|k| (k, false)).collect();
    let user = read_json(&home().join(".claude/settings.json"));
    out.extend(on(&user).into_iter().filter(|k| project_settings["enabledPlugins"].get(k).is_none()).map(|k| (k, true)));
    out
}
