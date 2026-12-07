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

    /// O texto que manda passar pela camada antes da demanda (e não decidir nada do produto antes dela).
    pub fn text(&self) -> String {
        format!("{} Até lá não pergunte nem decida produto, escopo ou stack: isso é da entrevista do Matt na demanda; diga ao dono só o comando da preparação.", self.base())
    }

    fn base(&self) -> String {
        match self {
            Gate::NoGit => "Ciclo Matt — este projeto ainda não é um repositório Git: rode `git init` e depois `/fullchico:flow` antes de começar a demanda (a preparação do projeto é flow, scan e registry, nessa ordem).".into(),
            Gate::NoTracker => format!("Ciclo Matt — este projeto ainda não passou por flow: falta {}; rode `/fullchico:flow` antes de começar a demanda (a preparação do projeto é flow, scan e registry, nessa ordem).", marks::TRACKER_FILE),
            Gate::Elsewhere => format!("Ciclo Matt — o {} declara o tracker em outro lugar que não {}/: rode `/fullchico:flow` para apontá-lo a {}/ antes de começar a demanda.", marks::TRACKER_FILE, marks::SPECS_DIR, marks::SPECS_DIR),
            Gate::Layer(l) => format!("Ciclo Matt — este projeto ainda não passou por {l}: rode `/fullchico:{l}` antes de começar a demanda (a preparação do projeto é flow, scan e registry, nessa ordem)."),
        }
    }
}

/// Sem o plugin do Matt a entrevista, a spec e a entrega não têm quem as conduza: o código da sessão principal falha fechado.
pub const NO_MATT: &str = "Ciclo Matt — o Matt (mattpocock-skills) não está instalado: rode `fullchico doctor`/`fullchico setup .` antes de escrever código (a entrevista, a spec e a entrega são das skills dele).";

pub fn matt_missing() -> bool {
    !crate::base::bridge::plugin_installed(crate::base::bridge::MATT_PREFIX)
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
