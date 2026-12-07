//! Gates: `loop` do mapa (os passos do ciclo). Quem os grava é `fullchico loop add`, com o aceite do dono; o `apply` não
//! materializa nada daqui. O núcleo só pergunta pelo conteúdo aceito de cada passo e pelos passos malformados.
use super::core::acceptance::Accepted;
use super::core::check::item;
use super::core::{Applied, Item, Submodule};
use crate::config;
use serde_json::Value;
use std::path::Path;

pub struct Gates;

impl Submodule for Gates {
    fn kind(&self) -> &'static str {
        "loop"
    }

    fn content_of(&self, map: &Value, name: &str) -> Value {
        map["loop"].as_array().into_iter().flatten().find(|s| s["id"] == name).cloned().unwrap_or(Value::Null)
    }

    fn validate(&self, _root: &Path, _map: &Value, _name: &str) -> Result<(), String> {
        Ok(()) // o passo é validado ao ser lido (`config::loop_errors`) e ao ser adicionado (`loop add`)
    }

    fn apply(&self, _root: &Path, _map: &mut Value, _accepted: &Accepted) -> Applied {
        Applied::new(vec![], 0)
    }

    fn check(&self, root: &Path, _settings: &Value) -> Vec<Item> {
        config::loop_errors(root)
            .into_iter()
            .map(|(id, why)| item(&format!("project.registry.loop.{id}.map"), &format!("Passo {id} do loop malformado"), &format!("{why}. Corrija em {}.", config::FILE)))
            .collect()
    }
}
