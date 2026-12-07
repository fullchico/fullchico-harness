//! Formato antigo (nomes em português, antes da padronização em inglês): o contrato local e o mapa antigos não são
//! lidos nem migrados; o doctor só aponta o arquivo e manda refazer a camada que o gerou. Só lê.
use crate::base::finding::{Finding, Level};
use crate::base::git;
use std::path::Path;

/// (arquivo antigo em `<git-common-dir>/fullchico/`, id do achado, camada a refazer).
const OLD_CONTRACTS: [(&str, &str, &str); 3] = [
    ("analise.json", "analyze", "análise (`fullchico analyze`)"),
    ("fluxo.json", "flow", "fluxo (`/fullchico:flow`)"),
    ("registro.json", "registry", "registro (`/fullchico:registry`)"),
];

pub fn collect(project: &Path) -> Vec<Finding> {
    let mut out = vec![];
    if let Some(dir) = git::common_dir(project).map(|d| d.join("fullchico")) {
        for (file, id, layer) in OLD_CONTRACTS {
            if dir.join(file).is_file() {
                out.push(Finding::new(
                    &format!("project.legacy-{id}"),
                    Level::Required,
                    false,
                    &format!("Formato antigo: {file}"),
                    &format!("existe fullchico/{file} (nome do formato antigo); o motor não o lê."),
                    &format!("formato antigo: refaça a preparação {layer}; o arquivo antigo pode ser apagado."),
                ));
            }
        }
    }
    if project.join(".claude/fullchico.json").is_file() {
        out.push(Finding::new(
            "project.legacy-map",
            Level::Required,
            false,
            "Formato antigo: .claude/fullchico.json",
            "existe .claude/fullchico.json (o mapa do formato antigo); o motor lê .claude/fullchico-map.json.",
            "formato antigo: refaça a preparação registro (`/fullchico:registry`), que grava o mapa novo em .claude/fullchico-map.json.",
        ));
    }
    out
}
