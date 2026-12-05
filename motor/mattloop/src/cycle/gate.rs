//! O portão das camadas: o que impede começar uma demanda. Ele barra a ação (escrever código), não a conversa.
use crate::base::marks;
use std::path::{Path, PathBuf};

/// O que impede começar uma demanda: não há repositório Git, falta o tracker, ele aponta outro lugar, ou falta uma camada (3–5).
pub enum Gate {
    NoGit,
    NoTracker,
    Elsewhere,
    Layer(&'static str),
}

impl Gate {
    /// Chave do aviso (um por sessão e por motivo).
    pub fn key(&self) -> String {
        match self {
            Gate::NoGit => "no-git".into(),
            Gate::NoTracker => "no-tracker".into(),
            Gate::Elsewhere => "elsewhere".into(),
            Gate::Layer(l) => format!("layer-{l}"),
        }
    }

    /// O texto que manda passar pela camada antes da demanda.
    pub fn text(&self) -> String {
        match self {
            Gate::NoGit => "Ciclo Matt — este projeto ainda não é um repositório Git: rode `git init` e depois `/fc:flow` antes de começar a demanda (as camadas flow, scan e registry vêm nessa ordem).".into(),
            Gate::NoTracker => format!("Ciclo Matt — este projeto ainda não passou por flow: falta {}; rode `/fc:flow` antes de começar a demanda (as camadas flow, scan e registry vêm nessa ordem).", marks::TRACKER_FILE),
            Gate::Elsewhere => format!("Ciclo Matt — o {} declara o tracker em outro lugar que não {}/: rode `/fc:flow` para apontá-lo a {}/ antes de começar a demanda.", marks::TRACKER_FILE, marks::SPECS_DIR, marks::SPECS_DIR),
            Gate::Layer(l) => format!("Ciclo Matt — este projeto ainda não passou por {l}: rode `/fc:{l}` antes de começar a demanda (as camadas flow, scan e registry vêm nessa ordem)."),
        }
    }
}

/// O que bloqueia o projeto de `cwd` (e a raiz do estado, quando há), se algo bloqueia. Falha fechado: sem o tracker o portão fecha.
pub fn project_gate(cwd: &Path) -> Option<(Option<PathBuf>, Gate)> {
    let Some(root) = marks::state_root(cwd) else { return Some((None, Gate::NoGit)) };
    let gate = if !root.join(marks::TRACKER_FILE).is_file() {
        Gate::NoTracker
    } else if !marks::declares_specs(&root) {
        Gate::Elsewhere
    } else {
        Gate::Layer(crate::base::flow::missing_layer(&root)?)
    };
    Some((Some(root), gate))
}
