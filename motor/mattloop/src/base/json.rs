//! Leitura e gravação seguras de JSON e o HOME: infra comum, sem dependência de ninguém.
use serde_json::{json, Value};
use std::path::Path;

pub(crate) fn read_json(path: &Path) -> Value {
    std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null)
}

pub(crate) fn home() -> std::path::PathBuf {
    std::env::var_os("HOME").map(Into::into).unwrap_or_default()
}

/// Lê um JSON que pode não existir: ausente vira `{}`; existente e ilegível é erro (nunca sobrescrevemos).
pub(crate) fn load_strict(file: &Path) -> Result<Value, String> {
    match std::fs::read_to_string(file) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(json!({})),
        Err(e) => Err(format!("não consegui ler {}: {e}", file.display())),
        Ok(t) => match serde_json::from_str::<Value>(&t) {
            Ok(v) if v.is_object() => Ok(v),
            _ => Err(format!("{} não é um JSON de objeto válido; corrija antes (não vou sobrescrever)", file.display())),
        },
    }
}

/// Grava em arquivo temporário ao lado e troca por `rename` (atômico).
pub(crate) fn write_atomic(file: &Path, doc: &Value) -> Result<(), String> {
    let text = serde_json::to_string_pretty(doc).map_err(|e| e.to_string())? + "\n";
    let tmp = file.with_file_name(format!("{}.tmp.{}", file.file_name().and_then(|n| n.to_str()).unwrap_or("f"), std::process::id()));
    let dir = file.parent().ok_or("caminho sem pasta")?;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let mode = std::fs::metadata(file).ok().map(|m| m.permissions());
    std::fs::write(&tmp, text).and_then(|()| mode.map_or(Ok(()), |m| std::fs::set_permissions(&tmp, m))).and_then(|()| std::fs::rename(&tmp, file)).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("não consegui gravar {}: {e}", file.display())
    })
}
