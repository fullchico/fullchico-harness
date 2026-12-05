//! Qual demanda é a da sessão, e em que etapa ela está.
use super::delivery;
use crate::base::marks::{self, Demand};
use super::stage::{self, Stage};
use crate::base::state::{self, State};
use serde_json::Value;
use std::path::{Path, PathBuf};

/// A sessão de um payload sem `session_id`: vale como uma sessão qualquer (falha fechado, nunca libera por falta do id).
pub const ANONYMOUS: &str = "anonymous";

/// Onde e por quem um gancho roda: a raiz do projeto, o diretório da chamada e a sessão.
pub struct Ctx {
    pub root: PathBuf,
    pub cwd: PathBuf,
    pub session: String,
}

impl Ctx {
    pub fn from_payload(payload: &Value) -> Option<Ctx> {
        let cwd = PathBuf::from(payload.get("cwd")?.as_str()?);
        let session = payload.get("session_id").and_then(Value::as_str).filter(|s| !s.is_empty()).unwrap_or(ANONYMOUS).to_string();
        // sem tracker a raiz é a do repositório Git: o portão das camadas também vale antes do `/fc:flow`
        let root = marks::state_root(&cwd)?;
        Some(Ctx { root, cwd, session })
    }
}

pub enum Pick {
    /// A demanda da sessão (vinculada, ou a única candidata).
    Chosen(Demand),
    /// Sessão sem vínculo e mais de uma demanda candidata.
    Candidates(Vec<String>),
    Nothing,
}

pub fn stage_of(root: &Path, st: &State, d: &Demand) -> Stage {
    let followed = st.followed.get(&d.slug).map(Vec::as_slice).unwrap_or(&[]);
    let counted = st.memory.counted.contains(&d.slug);
    let stage = stage::compute(
        Some(d),
        followed,
        || delivery::missing(root, &d.slug).is_empty() && delivery::refusal(root, &d.slug).is_none(),
        || super::retro::problem(root, &d.slug).is_none(),
        || stage::steps(root),
        || crate::base::memory::enabled(root),
        // a demanda já contada como fechada não volta ao fechamento por causa do gatilho
        || !counted && stage::dreams_reason(root, st).is_some(),
    );
    if stage == Stage::End && !counted {
        state::count_closed(root, &d.slug);
    }
    stage
}

/// Sessão vinculada: a sua demanda. Sem vínculo: a única demanda com spec e ainda não terminada
/// (a sessão se vincula a ela); com mais de uma, as candidatas. Várias sessões podem seguir a mesma demanda.
pub fn pick(root: &Path, session: Option<&str>) -> Pick {
    let st = state::load(root);
    if session.is_some_and(|s| st.layer_sessions.contains(s)) {
        return Pick::Nothing;
    }
    let all = marks::demands(root);
    if let Some(slug) = session.and_then(|s| st.sessions.get(s)) {
        return all.into_iter().find(|d| &d.slug == slug).map_or(Pick::Nothing, Pick::Chosen);
    }
    let mut open: Vec<Demand> =
        all.into_iter().filter(|d| d.has_spec && stage_of(root, &st, d) != Stage::End).collect();
    match open.len() {
        0 => Pick::Nothing,
        1 => {
            let d = open.remove(0);
            if let Some(s) = session {
                state::bind(root, s, &d.slug);
            }
            Pick::Chosen(d)
        }
        _ => Pick::Candidates(open.into_iter().map(|d| d.slug).collect()),
    }
}

/// Demanda da sessão, quando há uma só.
pub fn demand_of(root: &Path, session: Option<&str>) -> Option<Demand> {
    match pick(root, session) {
        Pick::Chosen(d) => Some(d),
        _ => None,
    }
}

/// Etapa e demanda (slug) da sessão em `cwd`.
pub fn resolve(cwd: &Path, session: Option<&str>) -> (Stage, Option<String>) {
    let Some(root) = marks::find_root(cwd) else { return (Stage::Interview, None) };
    match demand_of(&root, session) {
        Some(d) => (stage_of(&root, &state::load(&root), &d), Some(d.slug)),
        None => (Stage::Interview, None),
    }
}
