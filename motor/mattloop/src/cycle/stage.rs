//! Etapa do ciclo, tabela única por etapa e o texto que o modelo recebe.
use crate::base::{bridge, marks::Demand};
use crate::config::{self, Run};
use std::collections::BTreeMap;
use std::path::Path;

/// Skills do ciclo do Matt.
#[derive(PartialEq, Clone, Copy, Debug)]
pub enum CycleSkill {
    ToSpec,
    ToTickets,
    ImplementSpec,
    Pr,
    Retro,
    GrillWithDocs,
    CodeReview,
}

impl CycleSkill {
    pub fn name(self) -> &'static str {
        match self {
            CycleSkill::ToSpec => "to-spec",
            CycleSkill::ToTickets => "to-tickets",
            CycleSkill::ImplementSpec => "implement-spec",
            CycleSkill::Pr => "pr",
            CycleSkill::Retro => "retro",
            CycleSkill::GrillWithDocs => "grill-with-docs",
            CycleSkill::CodeReview => "code-review",
        }
    }

    /// Skills cuja leitura da etapa atual conta como seguida (nas demais, a própria etapa muda; o
    /// `implement-spec` é seguido pelo disparo de implementadores (Agent), não pela leitura).
    pub fn is_followable(self) -> bool {
        matches!(self, CycleSkill::Retro)
    }

    /// Skills do ciclo cuja leitura (ponte, Read, terminal ou ferramenta Skill) é registrada.
    pub const TRACKED: [CycleSkill; 7] = [
        CycleSkill::ToSpec,
        CycleSkill::ToTickets,
        CycleSkill::ImplementSpec,
        CycleSkill::Pr,
        CycleSkill::Retro,
        CycleSkill::GrillWithDocs,
        CycleSkill::CodeReview,
    ];

    /// Skill chamada pela ferramenta Skill: nome exato ou com o prefixo do plugin do Matt.
    /// A leitura da skill é consultada por algum gancho (`guard` e `outcome` exigem `to-spec` e `to-tickets`)?
    /// Só essas vão para `skills_read`; as demais só alimentam o seguimento.
    pub fn read_is_checked(self) -> bool {
        matches!(self, CycleSkill::ToSpec | CycleSkill::ToTickets)
    }

    pub fn from_tool_name(name: &str) -> Option<CycleSkill> {
        let bare = name.strip_prefix("mattpocock-skills:").unwrap_or(name);
        CycleSkill::TRACKED.into_iter().find(|s| s.name() == bare)
    }
}

#[derive(PartialEq, Clone, Copy, Debug)]
pub enum Stage {
    Interview,
    Tickets,
    Execution,
    Delivery,
    Closing,
    End,
}

/// Uma linha da tabela: nome, skill e se a sessão pode parar (etapa do dono, ou ciclo acabado).
struct Row {
    name: &'static str,
    skill: Option<CycleSkill>,
    lets_stop: bool,
}

/// Mesma ordem do enum `Stage`.
const TABLE: [Row; 6] = [
    Row { name: "interview", skill: Some(CycleSkill::ToSpec), lets_stop: true },
    Row { name: "tickets", skill: Some(CycleSkill::ToTickets), lets_stop: false },
    Row { name: "execution", skill: Some(CycleSkill::ImplementSpec), lets_stop: false },
    Row { name: "delivery", skill: Some(CycleSkill::Pr), lets_stop: false },
    Row { name: "closing", skill: Some(CycleSkill::Retro), lets_stop: false },
    Row { name: "done", skill: None, lets_stop: true },
];

impl Stage {
    fn row(self) -> &'static Row {
        &TABLE[self as usize]
    }
    pub fn name(self) -> &'static str {
        self.row().name
    }
    pub fn skill(self) -> Option<CycleSkill> {
        self.row().skill
    }
    pub fn lets_stop(self) -> bool {
        self.row().lets_stop
    }
    /// A leitura/chamada de `skill` nesta etapa conta como seguimento. Os passos do loop têm o seu próprio (`Step`).
    pub fn follows(self, skill: CycleSkill) -> bool {
        skill.is_followable() && self.skill() == Some(skill)
    }

    fn from_map(name: &str) -> Option<Stage> {
        match name {
            "delivery" => Some(Stage::Delivery),
            "closing" => Some(Stage::Closing),
            _ => None,
        }
    }
}

/// Um passo do loop exigido (ou não) numa etapa: a skill ou o subagente que a sessão tem de acionar nela.
pub struct Step {
    pub id: String,
    pub stage: Stage,
    pub run: Run,
    pub enforce: bool,
    pub on_findings: String,
}

impl Step {
    /// A marca de seguimento na demanda: `<etapa>:<skill>` ou `<etapa>:agent:<nome>`.
    pub fn key(&self) -> String {
        let stage = self.stage.name();
        match &self.run {
            Run::Skill(n) => format!("{stage}:{n}"),
            Run::Agent(n) => format!("{stage}:agent:{n}"),
        }
    }
}

/// O passo padrão quando o mapa não tem `loop`: o audit no fechamento (só vale com a skill instalada).
const AUDIT: &str = "ponytail-audit";

/// Os passos do loop do projeto: os do mapa (`loop`), ou, sem `loop` no mapa, o audit se a skill está instalada.
pub fn steps(root: &Path) -> Vec<Step> {
    let Some(map) = config::loop_steps(root) else {
        return match bridge::skill_path(root, AUDIT) {
            Some(_) => vec![Step { id: "audit".into(), stage: Stage::Closing, run: Run::Skill(AUDIT.into()), enforce: true, on_findings: "suggest".into() }],
            None => vec![],
        };
    };
    map.into_iter()
        .filter_map(|s| {
            Some(Step { id: s.id, stage: Stage::from_map(&s.stage)?, run: s.run, enforce: s.enforce, on_findings: s.on_findings })
        })
        .collect()
}

/// Máximo de voltas de correção de um passo `block` por demanda.
pub const MAX_ROUNDS: u32 = 2;

/// Máximo de bloqueios seguidos do `Stop` (com `stop_hook_active`) por sessão; no último a sessão é liberada.
pub const MAX_STOP_BLOCKS: u32 = 3;

/// Marca de que o motor encerrou a execução da demanda (teto do Stop com a suíte já vermelha no ponto de partida).
pub const EXECUTION_CLOSED: &str = "execution-closed";

/// Marca do passo embutido `memory` do fechamento (a retro gravou na memória do projeto, ou `memory none`).
pub const MEMORY: &str = "memory";

/// Marca do passo embutido `dreams` do fechamento (a consolidação da memória; só exigido quando o gatilho bate).
pub const DREAMS: &str = "dreams";

/// Demandas fechadas desde o último dream que disparam o passo `dreams`.
pub const DREAMS_EVERY: u32 = 5;

/// Por que o passo `dreams` é exigido agora (contador ou tamanho do índice); `None` se o gatilho não bateu.
pub fn dreams_reason(root: &Path, st: &crate::base::state::State) -> Option<String> {
    if st.memory.closed_since_dream >= DREAMS_EVERY {
        return Some(format!("{} demandas fechadas desde o último dream", st.memory.closed_since_dream));
    }
    crate::base::memory::index_heavy(root)
}

/// Passos exigidos de `stage` que `followed` ainda não cobre.
fn pending<'a>(steps: &'a [Step], stage: Stage, followed: &[String]) -> Vec<&'a Step> {
    steps.iter().filter(|s| s.enforce && s.stage == stage && !followed.contains(&s.key())).collect()
}

/// `delivered` (spec provada, sem fracasso nem exposição em `docs/`) só é consultado na entrega (custa chamadas ao `git`).
/// `retro_ok` (o `retro.md` no formato) só é consultado depois da entrega.
/// `steps` só é consultado na entrega e no fechamento (lê o mapa e a ponte).
pub fn compute(
    d: Option<&Demand>,
    followed: &[String],
    delivered: impl FnOnce() -> bool,
    retro_ok: impl Fn() -> bool,
    steps: impl Fn() -> Vec<Step>,
    memory_on: impl Fn() -> bool,
    dreams_due: impl Fn() -> bool,
) -> Stage {
    let Some(d) = d.filter(|d| d.has_spec) else { return Stage::Interview };
    let done = |s: CycleSkill| followed.iter().any(|f| f == s.name());
    if !d.has_tickets() {
        Stage::Tickets
    } else if (d.has_open() || !done(CycleSkill::ImplementSpec)) && !followed.iter().any(|f| f == EXECUTION_CLOSED) {
        Stage::Execution
    } else if !delivered() || !pending(&steps(), Stage::Delivery, followed).is_empty() {
        Stage::Delivery
    } else if !(done(CycleSkill::Retro) && retro_ok())
        || !pending(&steps(), Stage::Closing, followed).is_empty()
        || (memory_on() && !followed.iter().any(|f| f == MEMORY))
        || (memory_on() && !followed.iter().any(|f| f == DREAMS) && dreams_due())
    {
        Stage::Closing
    } else {
        Stage::End
    }
}

/// A skill é do Matt (a ponte avisa a origem certa quando ela falta)?
fn is_matt(name: &str) -> bool {
    CycleSkill::TRACKED.iter().any(|s| s.name() == name)
}

/// Cabeça + (trecho com o caminho da skill `name`, ou o aviso de que ela não está instalada).
fn guided(cwd: &Path, head: String, name: &str, found: impl FnOnce(&Path) -> String, missing_sep: &str) -> String {
    let origin = if is_matt(name) { " (mattpocock-skills)" } else { "" };
    match bridge::skill_path(cwd, name) {
        Some(p) => format!("{head}{}", found(&p)),
        None => format!("{head}{missing_sep}não achei a skill {name} instalada{origin}."),
    }
}

/// O trecho que manda ler a skill e segui-la à risca.
fn follow_found(p: &Path) -> String {
    format!(
        "; o texto dela está em {}. Leia o texto da skill antes, mesmo que ache que já sabe, e siga à risca, sem pedir nada ao dono; onde a skill pedir \
confirmação, use o que o dono decidiu na entrevista ou a recomendação da própria skill e deixe escrito.",
        p.display()
    )
}

/// O que falta numa etapa: uma skill, ou um subagente (com o que fazer com os achados dele).
enum Todo {
    Skill(String),
    /// A skill `retro` e o `retro.md`: a demanda e o que falta no arquivo (se a skill já foi chamada).
    Retro(String, Option<String>),
    /// A entrega: o que falta para a spec provar (tickets, branch `NNN-slug`, código, citações), e a recusa por fracasso ou exposição.
    Prove(Vec<String>),
    Refusal(String),
    /// O passo embutido `memory`, com o diretório da memória do projeto.
    Memory(String),
    /// O passo embutido `dreams`, com o motivo do gatilho.
    Dreams(String),
    /// Subagente: nome, passo, o que fazer com os achados e quantas voltas já acharam problemas.
    Agent(String, String, String, u32),
}

impl Todo {
    fn of(step: &Step, rounds: &BTreeMap<String, u32>) -> Todo {
        match &step.run {
            Run::Skill(n) => Todo::Skill(n.clone()),
            Run::Agent(n) => {
                Todo::Agent(n.clone(), step.id.clone(), step.on_findings.clone(), rounds.get(&step.key()).copied().unwrap_or(0))
            }
        }
    }
}

/// Texto da etapa citando só o que falta, na ordem; o primeiro item abre, os outros entram como "Também falta".
fn todo_text(cwd: &Path, slug: Option<&str>, stage_name: &str, todo: &[Todo]) -> String {
    todo.iter()
        .enumerate()
        .map(|(i, t)| {
            let intro = |what: String| {
                if i == 0 {
                    format!("Ciclo Matt — demanda {}, etapa {stage_name}. Próximo: {what}", slug.unwrap_or("-"))
                } else {
                    format!("Também falta: {what}")
                }
            };
            match t {
                Todo::Skill(n) => guided(cwd, intro(format!("siga a skill {n}")), n, follow_found, ", mas "),
                Todo::Retro(slug, None) => {
                    let head = guided(cwd, intro("siga a skill retro".into()), "retro", follow_found, ", mas ");
                    format!("{head} {}", super::retro::instructions(slug))
                }
                Todo::Retro(slug, Some(problem)) => {
                    intro(format!("o retro.md da demanda não fecha ({problem}). {}", super::retro::instructions(slug)))
                }
                Todo::Refusal(why) => intro(format!("a entrega está recusada: {why}.")),
                Todo::Prove(gaps) => {
                    let what = format!(
                        "a entrega não está provada pela spec, falta: {}. Integre a demanda numa branch local com `{}` no nome, com commits de código que citem cada ticket (o nome do arquivo sem .md) e tickets com Status de fechamento; abrir PR é o caminho para o GitHub, não a prova",
                        gaps.join("; "),
                        slug.unwrap_or("NNN-slug")
                    );
                    guided(cwd, intro(what), "pr", follow_found, ", mas ")
                }
                Todo::Memory(dir) => intro(format!(
                    "na retro, grave na memória do projeto ({dir}) o que esta demanda ensinou e que não está no código, no CLAUDE.md nem no \
glossário/ADR: uma nota por fato, frontmatter `name`/`description`/`type`, e uma linha no `MEMORY.md`. Atualize nota existente em vez de \
duplicar. Se nada valer, rode `mattloop memory none \"<motivo>\"`."
                )),
                Todo::Dreams(why) => intro(format!(
                    "consolide a memória do projeto ({why}): chame a skill `dreams` do plugin fc (ferramenta Skill, `fc:dreams`) e siga-a \
à risca, sem perguntar ao dono; ela termina com `mattloop memory dream-done`. Deixe o resumo do que mudou junto da retro."
                )),
                Todo::Agent(n, id, _, rounds) if *rounds > 0 => intro(format!(
                    "o passo {id} achou problemas: dispare um implementador (worktree) para corrigir os achados e um merger, como no \
code-review do Matt, e rode o passo {id} de novo (ferramenta Agent com subagent_type \"{n}\"; volta {rounds} de {MAX_ROUNDS})."
                )),
                Todo::Agent(n, _, on_findings, _) => {
                    let what = format!("dispare o subagente {n} (ferramenta Agent com subagent_type \"{n}\")");
                    let findings = if on_findings == "block" {
                        "Se ele achar problemas, corrija antes de concluir. Se a correção exigir decisão do dono, não pergunte: rode o passo de novo; no teto o achado vira demanda sugerida e o ciclo segue. O relato final dele deve terminar com `VERDICT: ok` ou `VERDICT: findings`; sem essa linha o passo não conta."
                    } else {
                        "Se ele achar problemas, traga-os como sugestão no resultado."
                    };
                    format!("{}; use o resultado dele, sem pedir nada ao dono. {findings}", intro(what))
                }
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// A raiz do projeto, os passos do loop e as marcas já seguidas da demanda.
fn loop_context(cwd: &Path, slug: Option<&str>) -> (Option<std::path::PathBuf>, Vec<Step>, Vec<String>, BTreeMap<String, u32>) {
    let root = crate::base::marks::find_root(cwd);
    let steps = root.as_deref().map(steps).unwrap_or_default();
    let st = root.as_deref().map(crate::base::state::load).unwrap_or_default();
    let followed = slug.and_then(|s| st.followed.get(s).cloned()).unwrap_or_default();
    let rounds = slug.and_then(|s| st.rounds.get(s).cloned()).unwrap_or_default();
    (root, steps, followed, rounds)
}

/// Fechamento: cita só o que falta seguir (`retro` e os passos exigidos do loop).
fn closing_text(cwd: &Path, slug: Option<&str>) -> String {
    let (_, steps, followed, rounds) = loop_context(cwd, slug);
    // ordem do fechamento: os passos do loop (o audit) → retro → memória → dreams
    let mut todo: Vec<Todo> = pending(&steps, Stage::Closing, &followed).into_iter().map(|s| Todo::of(s, &rounds)).collect();
    let root = crate::base::marks::find_root(cwd);
    let called = followed.iter().any(|f| f == CycleSkill::Retro.name());
    let problem = root.as_deref().zip(slug).and_then(|(r, s)| super::retro::problem(r, s));
    if !called || problem.is_some() {
        todo.push(Todo::Retro(slug.unwrap_or("-").into(), if called { problem } else { None }));
    }
    let mut off = String::new();
    if let Some(root) = root.as_deref() {
        if !crate::base::memory::enabled(root) {
            off = " Aviso: a memória nativa do Claude está desligada; o passo memory não é exigido.".into();
        } else if !followed.iter().any(|f| f == MEMORY) {
            todo.push(Todo::Memory(crate::base::memory::dir(root).display().to_string()));
        }
        if crate::base::memory::enabled(root) && !followed.iter().any(|f| f == DREAMS) {
            let st = crate::base::state::load(root);
            let counted = slug.is_some_and(|s| st.memory.counted.contains(s));
            if let Some(why) = dreams_reason(root, &st).filter(|_| !counted) {
                todo.push(Todo::Dreams(why));
            }
        }
    }
    format!("{}{off}{}", todo_text(cwd, slug, "closing", &todo), suggested_note(cwd, slug))
}

/// Os achados que ficaram após o teto de voltas, para o dono ver como demanda sugerida (vazio se não há).
pub fn suggested_note(cwd: &Path, slug: Option<&str>) -> String {
    let found = crate::base::marks::find_root(cwd)
        .zip(slug)
        .and_then(|(r, s)| crate::base::state::load(&r).demands.get(s).cloned())
        .unwrap_or_default();
    if found.is_empty() {
        return String::new();
    }
    format!(" Achados que ficaram após {MAX_ROUNDS} voltas, a apresentar ao dono como demanda sugerida: {}", found.join(" | "))
}

/// Entrega: a prova da spec (e sem recusa), e os passos exigidos do loop nesta etapa.
fn delivery_text(cwd: &Path, slug: Option<&str>) -> String {
    let (root, steps, followed, rounds) = loop_context(cwd, slug);
    let mut todo = vec![];
    if let Some(root) = root.as_deref() {
        if let Some(why) = slug.and_then(|s| super::delivery::refusal(root, s)) {
            todo.push(Todo::Refusal(why));
        }
        let gaps = slug.map(|s| super::delivery::missing(root, s)).unwrap_or_default();
        if !gaps.is_empty() {
            todo.push(Todo::Prove(gaps));
        }
    }
    todo.extend(pending(&steps, Stage::Delivery, &followed).into_iter().map(|s| Todo::of(s, &rounds)));
    if todo.is_empty() {
        return default_text(cwd, Stage::Delivery, slug, CycleSkill::Pr);
    }
    todo_text(cwd, slug, "delivery", &todo)
}

fn default_text(cwd: &Path, stage: Stage, slug: Option<&str>, skill: CycleSkill) -> String {
    guided(
        cwd,
        format!("Ciclo Matt — demanda {}, etapa {}. Próximo: siga a skill {}", slug.unwrap_or("-"), stage.name(), skill.name()),
        skill.name(),
        follow_found,
        ", mas ",
    )
}

/// O trecho que manda consultar o impacto no grafo antes de propor ou implementar.
pub const GRAPH_NOTE: &str = "O grafo do projeto está ligado: antes de propor ou implementar, consulte o impacto nele pelo MCP `graphify` (ex.: `affected` e `get_neighbors` nos arquivos e símbolos que a demanda toca) e use o que ele mostrar.";

pub fn text(cwd: &Path, stage: Stage, slug: Option<&str>) -> String {
    let mut base = stage_text(cwd, stage, slug);
    if matches!(stage, Stage::Interview | Stage::Execution) && crate::base::marks::find_root(cwd).is_some_and(|r| crate::base::belt::graph_rail(&r)) {
        base = format!("{base} {GRAPH_NOTE}");
    }
    match (crate::base::marks::find_root(cwd), slug, stage) {
        (Some(root), Some(slug), Stage::Execution | Stage::Delivery) => {
            format!("{base}{}", super::baseline::note(&root, slug, stage == Stage::Execution))
        }
        _ => base,
    }
}

fn stage_text(cwd: &Path, stage: Stage, slug: Option<&str>) -> String {
    let Some(skill) = stage.skill() else {
        return format!(
            "Ciclo Matt — demanda {}, etapa done. O ciclo terminou; nada a seguir.{}",
            slug.unwrap_or("-"),
            suggested_note(cwd, slug)
        );
    };
    match stage {
        Stage::Interview => {
            let tickets = bridge::skill_path(cwd, CycleSkill::ToTickets.name())
                .map(|p| format!(" Depois dela, escreva os tickets pela skill to-tickets, pelo texto em {}.", p.display()))
                .unwrap_or_default();
            format!("{}{tickets}", guided(
            cwd,
            "Ciclo Matt — etapa interview. Conduza com grill-with-docs; inclua na mesma entrevista os \
pontos de teste e a divisão em tickets. Quando o dono confirmar, leia o texto da skill antes, mesmo que ache que já sabe, e siga a skill to-spec"
                .to_string(),
            skill.name(),
            |p| format!(" pelo texto em {}.", p.display()),
            ", mas ",
        ))},
        Stage::Closing => closing_text(cwd, slug),
        Stage::Delivery => delivery_text(cwd, slug),
        _ => default_text(cwd, stage, slug, skill),
    }
}
