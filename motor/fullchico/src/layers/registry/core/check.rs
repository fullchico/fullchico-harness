//! Conferência do mapa contra o nativo: cada submódulo diz o que não bate (`Submodule::check`); o doctor mostra o relatório.
use super::{submodules, Item};
use crate::base::json::read_json;
use crate::config::{self, SETTINGS};
use serde_json::json;
use std::path::Path;

/// Um achado de conferência (recomendado, `Rode fullchico apply`).
pub fn item(id: &str, title: &str, detail: &str) -> Item {
    json!({"id": id, "level": "recommended", "ok": false, "title": title, "detail": detail, "fix": "Rode `fullchico apply`."})
}

/// Um item do mapa que a validação do submódulo recusaria (o `apply` não o grava; só o mapa corrigido resolve).
pub fn refused(id: &str, what: &str, why: &str) -> Item {
    json!({"id": id, "level": "recommended", "ok": false, "title": what, "detail": why, "fix": "Corrija o item no mapa e rode `fullchico apply`."})
}

/// Um item do mapa que não bate com o nativo.
pub fn diverge(id: &str, what: &str, detail: &str) -> Item {
    item(&format!("project.registry.{id}.apply"), &format!("{what} do mapa não bate com o nativo"), detail)
}

/// Por que o item não bate: era nosso e foi alterado à mão, ou ainda não foi aplicado.
pub fn why(owned: bool, file: &str) -> String {
    if owned { format!("Estava em `owned` e foi alterado à mão (ou removido) em {file}.") } else { format!("Ainda não está em {file}.") }
}

/// O relatório do estado de agora: o mapa ilegível (núcleo) e o que cada submódulo diz que não bate.
pub fn report(project: &Path) -> Vec<Item> {
    let settings = read_json(&project.join(SETTINGS));
    let mut out = vec![];
    if let Some(w) = config::map_warning(project) {
        out.push(item("project.registry.map.readable", "Mapa ilegível", &w));
    }
    for sub in submodules() {
        out.extend(sub.check(project, &settings));
    }
    out
}
