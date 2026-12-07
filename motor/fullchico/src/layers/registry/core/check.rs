//! Conferência do mapa contra o nativo: o `apply` e o `loop` gravam o relatório no contrato
//! `<git-common-dir>/fullchico/registry-check.json`; o doctor só o lê e mostra. Cada submódulo diz o que não bate (`Submodule::check`).
use super::{submodules, Item};
use crate::base::git;
use crate::base::json::{read_json, write_atomic};
use crate::config::{self, SETTINGS};
use serde_json::json;
use std::path::Path;

const FILE: &str = "registry-check.json";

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
fn report(project: &Path) -> Vec<Item> {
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

/// Grava o relatório no contrato (falha de gravação não derruba o comando).
pub fn write(project: &Path) {
    let Some(path) = git::common_dir(project).map(|d| d.join("fullchico").join(FILE)) else { return };
    let _ = write_atomic(&path, &json!({"version": 1, "findings": report(project)}));
}
