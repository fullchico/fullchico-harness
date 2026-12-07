//! A decisão do dono sobre o processo concorrente: o `flow.json` gravado, de qualquer `head`.
//! O commit que o próprio fluxo faz muda o `head`, mas a decisão continua valendo; por isso aqui não se compara o `head`.
use super::{git, json::read_json, memory};
use std::path::Path;

/// A data (`AAAA-MM-DD`) em que o fluxo foi gravado, se houver `flow.json` legível.
pub fn decided_on(root: &Path) -> Option<String> {
    let v = read_json(&git::common_dir(root)?.join("fullchico/flow.json"));
    v.is_object().then(|| memory::date_of(v["generated_at"].as_u64().unwrap_or(0)))
}

/// As camadas 3–5 que um projeto passa antes de qualquer demanda, na ordem, com o contrato que cada uma grava.
pub const LAYERS: [&str; 3] = ["flow", "scan", "registry"];

/// A primeira camada (3–5) sem contrato gravado (de qualquer `head`). `None` com todas passadas, ou fora de um
/// repositório Git (não há onde o contrato ficar, então nada a exigir).
pub fn missing_layer(root: &Path) -> Option<&'static str> {
    let dir = git::common_dir(root)?.join("fullchico");
    LAYERS.into_iter().find(|n| !dir.join(format!("{n}.json")).is_file())
}

/// Alguma camada (3–5) já tem contrato gravado?
pub fn any_layer_done(root: &Path) -> bool {
    git::common_dir(root).is_some_and(|d| LAYERS.iter().any(|n| d.join("fullchico").join(format!("{n}.json")).is_file()))
}
