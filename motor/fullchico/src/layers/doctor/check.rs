//! Conferência do mapa contra o nativo: o doctor não confere o mapa (isso é do registro); só mostra os achados do
//! relatório que o `apply` gravou em `<git-common-dir>/fullchico/registry-check.json`, se houver.
use crate::base::finding::{Finding, Level};
use crate::base::git;
use serde_json::Value;
use std::path::Path;

fn level(s: &str) -> Level {
    match s {
        "required" => Level::Required,
        "info" => Level::Info,
        _ => Level::Recommended,
    }
}

pub fn collect(project: &Path) -> Vec<Finding> {
    let Some(text) = git::common_dir(project).and_then(|d| std::fs::read_to_string(d.join("fullchico/registry-check.json")).ok()) else { return vec![] };
    let doc: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    let s = |f: &Value, k: &str| f[k].as_str().unwrap_or("").to_string();
    doc["findings"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|f| f["ok"].as_bool() == Some(false) && f["id"].is_string())
        .map(|f| Finding::new(&s(f, "id"), level(f["level"].as_str().unwrap_or("")), false, &s(f, "title"), &s(f, "detail"), &s(f, "fix")))
        .collect()
}
