//! Análise do projeto: o contrato `analysis.json` que `skills context` lê.
use crate::base::finding::Finding;
use crate::base::json::write_atomic;
use crate::base::git;
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

pub fn contract_path(root: &Path) -> Option<PathBuf> {
    git::common_dir(root).map(|d| d.join("fullchico/analysis.json"))
}

/// O contrato gravado, se existir e for legível.
pub fn load(root: &Path) -> Option<Value> {
    let v: Value = serde_json::from_str(&std::fs::read_to_string(contract_path(root)?).ok()?).ok()?;
    v.is_object().then_some(v)
}

/// `{stack, signals}` a partir dos achados de sinais.
pub fn signals_of(findings: &[Finding]) -> Value {
    let (mut stack, mut sig) = ("desconhecida", vec![]);
    for f in findings {
        if f.id == "project.stack" && f.ok {
            stack = "js";
        } else if let Some(n) = f.id.strip_prefix("project.signal.") {
            sig.push(n.to_string());
        }
    }
    json!({"stack": stack, "signals": sig})
}

/// Monta o contrato e o grava de forma atômica fora do git. Devolve o documento e onde foi gravado.
pub fn write(root: &Path, findings: &[Finding]) -> (Value, Option<PathBuf>) {
    let pkg = std::fs::read_to_string(root.join("package.json")).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok());
    let (mut workspaces, mut scripts) = (vec![], Map::new());
    for (label, p) in pkg.iter().flat_map(|p| super::signals::workspace_packages(root, p)) {
        scripts.insert(label.clone(), p["scripts"].clone());
        workspaces.push(label);
    }
    let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let doc = json!({
        "version": 1, "generated_at": at, "head": git::head(root), "root": root.to_string_lossy(),
        "findings": findings, "signals": signals_of(findings),
        "workspaces": workspaces, "scripts": scripts,
    });
    let path = contract_path(root).filter(|p| write_atomic(p, &doc).is_ok());
    (doc, path)
}
