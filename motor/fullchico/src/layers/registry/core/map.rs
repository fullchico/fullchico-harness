//! O mapa do projeto (`.claude/fullchico-map.json`): leitura estrita e escrita atômica, que preserva as outras chaves.
use crate::base::json::{load_strict, write_atomic};
use crate::config;
use serde_json::{json, Value};
use std::path::Path;

/// O mapa como documento; JSON inválido ou fora de objeto é erro (nunca se grava por cima do que não se leu).
pub fn load(root: &Path) -> Result<Value, String> {
    load_strict(&config::path(root))
}

/// Grava o mapa inteiro, de forma atômica.
pub fn write(root: &Path, doc: &Value) -> Result<(), String> {
    write_atomic(&config::path(root), doc)
}

/// Troca `owned.<categoria>` no mapa; remove a chave vazia e o `owned` vazio.
pub fn set_owned(doc: &mut Value, category: &str, list: Vec<Value>) {
    if !list.is_empty() {
        if !doc["owned"].is_object() {
            doc["owned"] = json!({});
        }
        doc["owned"][category] = Value::Array(list);
    } else if let Some(o) = doc.get_mut("owned").and_then(Value::as_object_mut) {
        o.remove(category);
        if o.is_empty() {
            doc.as_object_mut().map(|d| d.remove("owned"));
        }
    }
}
