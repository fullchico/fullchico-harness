//! Etapa do ciclo, decidida só por arquivos (spec, tickets, branch, evidência, retro, memória) e o texto que o modelo recebe.
//! A etapa é a primeira cujo conjunto de faltas não está vazio; o texto lista tudo o que falta de uma vez e aponta para `/fullchico:cycle`.
use super::{delivery, evidence, retro};
use crate::base::state::State;
use crate::base::{bridge, marks};
use crate::config;
use std::path::Path;

#[derive(PartialEq, Clone, Copy, Debug)]
pub enum Stage {
    Interview,
    Tickets,
    Delivery,
    Closing,
    End,
}

impl Stage {
    pub fn name(self) -> &'static str {
        match self {
            Stage::Interview => "interview",
            Stage::Tickets => "tickets",
            Stage::Delivery => "delivery",
            Stage::Closing => "closing",
            Stage::End => "end",
        }
    }
    /// Na entrevista a conversa é com o dono, e no fim nada falta: o Stop libera.
    pub fn lets_stop(self) -> bool {
        matches!(self, Stage::Interview | Stage::End)
    }
}

/// Um passo do loop do projeto: o arquivo `<id>.md` da demanda é a evidência de que ele foi feito.
pub struct Step {
    pub id: String,
    pub stage: Stage,
    pub enforce: bool,
    /// Passo de agente com `on_findings: block`: só vale com `VERDICT: ok` na evidência.
    pub blocks: bool,
    /// O `run.agent` do passo: só um subagente desse tipo escreve a evidência (`None` = passo de skill ou padrão: qualquer subagente).
    pub agent: Option<String>,
}

/// O passo padrão quando o mapa não tem `loop`: o audit no fechamento (só vale com a skill instalada).
const AUDIT: &str = "ponytail-audit";

/// Os passos do loop do projeto: os do mapa (`loop`), ou, sem `loop` no mapa, o audit se a skill está instalada.
pub fn steps(root: &Path) -> Vec<Step> {
    let Some(map) = config::loop_steps(root) else {
        return match bridge::skill_path(root, AUDIT) {
            Some(_) => vec![Step { id: "audit".into(), stage: Stage::Closing, enforce: true, blocks: false, agent: None }],
            None => vec![],
        };
    };
    map.into_iter()
        .filter_map(|s| {
            let stage = match s.stage.as_str() {
                // gate de início: roda com a spec pronta, antes dos tickets
                "spec" => Stage::Tickets,
                "delivery" => Stage::Delivery,
                "closing" => Stage::Closing,
                _ => return None,
            };
            let blocks = s.on_findings == "block" && matches!(s.run, config::Run::Agent(_));
            let agent = match s.run {
                config::Run::Agent(a) => Some(a),
                config::Run::Skill(_) => None,
            };
            Some(Step { id: s.id, stage, enforce: s.enforce, blocks, agent })
        })
        .collect()
}

/// Máximo de bloqueios seguidos do `Stop` (com `stop_hook_active`) no mesmo conjunto de faltas; no último a demanda é marcada como fracasso.
pub const MAX_STOP_BLOCKS: u32 = 3;

/// Marca do passo embutido `memory` do fechamento (a retro gravou na memória do projeto, ou `memory none`).
pub const MEMORY: &str = "memory";

/// Marca do passo embutido `dreams` do fechamento (a consolidação da memória; só exigido quando o gatilho bate).
pub const DREAMS: &str = "dreams";

/// Demandas fechadas desde o último dream que disparam o passo `dreams`.
pub const DREAMS_EVERY: u32 = 5;

/// Por que o passo `dreams` é exigido agora (contador ou tamanho do índice); `None` se o gatilho não bateu.
pub fn dreams_reason(root: &Path, st: &State) -> Option<String> {
    if st.memory.closed_since_dream >= DREAMS_EVERY {
        return Some(format!("{} demandas fechadas desde o último dream", st.memory.closed_since_dream));
    }
    crate::base::memory::index_heavy(root)
}

/// A etapa e o que falta nela.
pub struct Eval {
    pub stage: Stage,
    pub missing: Vec<String>,
}

/// A demanda tem ao menos um ticket com a linha `Status:`?
fn has_tickets(root: &Path, slug: &str) -> bool {
    let Ok(rd) = std::fs::read_dir(root.join(marks::SPECS_DIR).join(slug).join("issues")) else { return false };
    rd.flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "md"))
        .any(|e| std::fs::read_to_string(e.path()).is_ok_and(|t| marks::parse_status(&t).is_some()))
}

/// A evidência exigida dos passos do loop em `stage` (os dois revisores são da entrega, tratados à parte).
fn step_gaps(root: &Path, slug: &str, stage: Stage) -> Vec<String> {
    steps(root)
        .iter()
        .filter(|s| s.enforce && s.stage == stage && !evidence::is_review(&s.id))
        .flat_map(|s| evidence::gaps(root, slug, &s.id))
        .collect()
}

/// O que falta nos gates de início (`spec`) da demanda.
pub fn spec_gate_gaps(root: &Path, slug: &str) -> Vec<String> {
    step_gaps(root, slug, Stage::Tickets)
}

fn delivery_gaps(root: &Path, slug: &str) -> Vec<String> {
    let mut gaps: Vec<String> = delivery::refusal(root, slug).into_iter().collect();
    gaps.extend(delivery::missing(root, slug));
    for (id, _) in evidence::REVIEWS {
        gaps.extend(evidence::gaps(root, slug, id));
    }
    gaps.extend(step_gaps(root, slug, Stage::Delivery));
    gaps
}

fn closing_gaps(root: &Path, st: &State, slug: &str) -> Vec<String> {
    let mut gaps = step_gaps(root, slug, Stage::Closing);
    gaps.extend(retro::problem(root, slug));
    if crate::base::memory::enabled(root) {
        let followed = st.followed.get(slug).map(Vec::as_slice).unwrap_or(&[]);
        let has = |mark: &str| followed.iter().any(|f| f == mark);
        if !has(MEMORY) {
            gaps.push(format!(
                "memória do projeto: grave uma nota em {} (frontmatter name/description/type e uma linha no MEMORY.md) ou rode `fullchico memory none \"<motivo>\"`",
                crate::base::memory::dir(root).display()
            ));
        }
        if !has(DREAMS) && !st.memory.counted.contains(slug) {
            if let Some(why) = dreams_reason(root, st) {
                gaps.push(format!("dreams: consolide a memória ({why}) com `fullchico:dreams`, que termina com `fullchico memory dream-done`"));
            }
        }
    }
    gaps
}

/// A etapa da demanda `slug` (que já tem spec) e as faltas dela: a primeira etapa com faltas, na ordem do ciclo.
pub fn evaluate(root: &Path, st: &State, slug: &str) -> Eval {
    // fechada é fechada: depois do fim (contada uma vez), mudança de regra do harness não reabre a demanda
    if st.memory.counted.contains(slug) {
        return Eval { stage: Stage::End, missing: vec![] };
    }
    // os gates de início (`spec`) vêm antes dos tickets: a falta deles segura a etapa mesmo com tickets já escritos
    let mut missing = step_gaps(root, slug, Stage::Tickets);
    if !has_tickets(root, slug) {
        missing.push("tickets em issues/NN-slug.md com Status:".into());
    }
    if !missing.is_empty() {
        return Eval { stage: Stage::Tickets, missing };
    }
    let missing = delivery_gaps(root, slug);
    if !missing.is_empty() {
        return Eval { stage: Stage::Delivery, missing };
    }
    let missing = closing_gaps(root, st, slug);
    if !missing.is_empty() {
        return Eval { stage: Stage::Closing, missing };
    }
    Eval { stage: Stage::End, missing: vec![] }
}

/// As demandas abertas e a etapa de cada uma: com spec, ligadas a uma sessão do ciclo (a pasta antiga que o ciclo
/// nunca tocou, de um projeto existente, não conta), não canceladas e não no fim.
pub fn open_demands(root: &Path) -> Vec<(String, Stage)> {
    let st = crate::base::state::load(root);
    marks::demands(root)
        .into_iter()
        .filter(|d| !st.cancelled.contains(&d.slug) && st.sessions.values().any(|s| *s == d.slug))
        .map(|d| { let stage = evaluate(root, &st, &d.slug).stage; (d.slug, stage) })
        .filter(|(_, stage)| *stage != Stage::End)
        .collect()
}

/// O que falta na demanda `slug` da raiz que contém `cwd` (vazio sem raiz ou sem demanda).
pub fn missing_for(cwd: &Path, slug: Option<&str>) -> Vec<String> {
    let (Some(root), Some(slug)) = (marks::find_root(cwd), slug) else { return vec![] };
    evaluate(&root, &crate::base::state::load(&root), slug).missing
}

/// Os achados que ficaram (o Stop repetido, a suíte vermelha na partida), para o dono ver como demanda sugerida (vazio se não há).
pub fn suggested_note(cwd: &Path, slug: Option<&str>) -> String {
    let found = marks::find_root(cwd)
        .zip(slug)
        .and_then(|(r, s)| crate::base::state::load(&r).demands.get(s).cloned())
        .unwrap_or_default();
    if found.is_empty() {
        return String::new();
    }
    format!(" Achados que ficaram, a apresentar ao dono como demanda sugerida: {}", found.join(" | "))
}

/// O trecho que informa que o grafo existe: é mais uma ferramenta de pesquisa, nunca obrigação.
pub const GRAPH_NOTE: &str = "O grafo do projeto está disponível pelo MCP `graphify` para relações e impacto (ex.: `affected` e `get_neighbors`); é mais uma ferramenta de pesquisa, ao lado do grep e da leitura: use quando ajudar.";

/// O texto curto do Stop: etapa, tudo o que falta de uma vez e o ponteiro para a skill do ciclo.
pub fn stop_text(cwd: &Path, stage: Stage, slug: Option<&str>) -> String {
    let how = format!("Como fazer: siga /fullchico:cycle (etapa {}).", stage.name());
    match (stage, slug) {
        (Stage::Interview, _) | (_, None) => format!("Ciclo — etapa {}. {how}", stage.name()),
        (Stage::End, Some(s)) => format!("Ciclo — demanda {s}, etapa end. Nada falta.{}", suggested_note(cwd, slug)),
        (_, Some(s)) => format!("Ciclo — demanda {s}, etapa {}. Falta: {}. {how}", stage.name(), missing_for(cwd, slug).join("; ")),
    }
}

/// O texto do contexto (início de sessão, pedido, `next`): o do Stop mais o grafo e a fotografia da suíte, quando valem.
pub fn text(cwd: &Path, stage: Stage, slug: Option<&str>) -> String {
    let mut base = stop_text(cwd, stage, slug);
    let root = marks::find_root(cwd);
    if matches!(stage, Stage::Interview | Stage::Delivery) && root.as_deref().is_some_and(crate::base::belt::graph_rail) {
        base = format!("{base} {GRAPH_NOTE}");
    }
    // projeto novo: a 1ª entrega já existe, então o scan e o registry adiados passam a fazer sentido (sugestão, não falta)
    if matches!(stage, Stage::Closing | Stage::End)
        && root.as_deref().is_some_and(|r| ["scan", "registry"].iter().any(|l| crate::layers::newproject::deferred(r, l)))
    {
        base = format!("{base} Projeto novo: agora que há stack, sugira ao dono rodar `/fullchico:scan` e `/fullchico:registry` (não trava; ele decide quando).");
    }
    match (root, slug, stage) {
        (Some(root), Some(slug), Stage::Delivery) => format!("{base}{}", super::baseline::note(&root, slug, true)),
        _ => base,
    }
}
