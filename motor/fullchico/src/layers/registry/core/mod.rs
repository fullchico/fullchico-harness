//! Núcleo do registro: o mapa (`map`), o aceite do dono (`acceptance`), o aplicar tudo-ou-nada (`apply`) e a conferência
//! (`check`). Cada categoria do mapa é um submódulo que cumpre o contrato `Submodule`; o núcleo só conhece a lista deles
//! (`submodules`), nunca a forma do que cada um guarda.
use serde_json::Value;
use std::path::Path;

pub mod acceptance;
pub mod apply;
pub mod check;
pub mod map;

use acceptance::Accepted;

/// O relato de um artefato no `apply`: uma linha por item, `Err` para o que foi recusado.
pub type Report = Vec<Result<String, String>>;

/// O que um submódulo fez no `apply`: o relato e quantos itens declarados ficaram sem aceite vigente.
pub struct Applied {
    pub report: Report,
    pub unaccepted: usize,
}

impl Applied {
    pub fn new(report: Report, unaccepted: usize) -> Self {
        Applied { report, unaccepted }
    }
}

/// Um achado do relatório de conferência: mesmo formato que o doctor mostra (`id`, `level`, `ok`, `title`, `detail`, `fix`).
pub type Item = Value;

/// O contrato de todo submódulo do registro (agentes, ganchos, guardrails, MCP, passos do loop). Os `name` dos métodos são o
/// id do item sem a categoria (`hooks.fmt` -> `fmt`; `guardrails.deny:Read(./.env)` -> `deny:Read(./.env)`).
pub trait Submodule {
    /// A categoria no mapa e no prefixo do id (`agents`, `hooks`, `guardrails`, `mcp`, `loop`).
    fn kind(&self) -> &'static str;
    /// O `name` tem o formato de id da categoria? (Só o que vem depois do ponto; o núcleo já conferiu que não é vazio.)
    fn valid_id(&self, _name: &str) -> bool {
        true
    }
    /// O conteúdo do item no mapa, como o dono o aceita (o que entra no hash do aceite); `Null` se o item não está no mapa.
    fn content_of(&self, map: &Value, name: &str) -> Value;
    /// Recusa o que o Claude Code não aceitaria ou o harness proíbe; o texto de `Err` é o motivo.
    fn validate(&self, root: &Path, map: &Value, name: &str) -> Result<(), String>;
    /// Cria o artefato nativo só com o aceite vigente; o que escreve no JSON nativo fica em `owned` de `map`.
    fn apply(&self, root: &Path, map: &mut Value, accepted: &Accepted) -> Applied;
    /// O que no mapa não bate com o nativo (`settings` é `.claude/settings.json` lido uma vez).
    fn check(&self, root: &Path, settings: &Value) -> Vec<Item>;
}

/// Os submódulos, na ordem do `apply` e do relatório.
pub fn submodules() -> [&'static dyn Submodule; 6] {
    [&super::gates::Gates, &super::agents::Agents, &super::hooks::Hooks, &super::guardrails::Guardrails, &super::mcp::Mcp, &super::skills::Skills]
}

/// O submódulo da categoria `kind`.
pub fn find(kind: &str) -> Option<&'static dyn Submodule> {
    submodules().into_iter().find(|s| s.kind() == kind)
}
