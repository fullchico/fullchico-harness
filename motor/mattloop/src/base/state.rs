//! Estado fora do Git: `<git-common-dir>/mattloop/state.json` (sessão -> demanda).
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::base::git;

#[derive(Serialize, Deserialize, Default)]
pub struct State {
    #[serde(default)]
    pub sessions: BTreeMap<String, String>,
    /// Skills já seguidas, por demanda.
    #[serde(default)]
    pub followed: BTreeMap<String, Vec<String>>,
    /// Skills cujo texto a sessão leu (pela ponte ou pela ferramenta Skill), por sessão.
    #[serde(default, alias = "read")]
    pub skills_read: BTreeMap<String, Vec<String>>,
    /// Estado do projeto antes do comando de terminal em curso, por sessão.
    #[serde(default)]
    pub terminal_before: BTreeMap<String, Before>,
    /// Subagentes em andamento (`agent_id`), por sessão principal.
    #[serde(default)]
    pub subagents: BTreeMap<String, Vec<String>>,
    /// Voltas de passo `block` que acharam problemas: demanda -> passo (`key`) -> voltas.
    #[serde(default)]
    pub rounds: BTreeMap<String, BTreeMap<String, u32>>,
    /// Último resumo de achados de cada passo `block`: demanda -> passo (`key`) -> resumo.
    #[serde(default)]
    pub last_findings: BTreeMap<String, BTreeMap<String, String>>,
    /// Achados que sobraram após o teto de voltas, por demanda: viram demanda sugerida ao dono.
    #[serde(default)]
    pub demands: BTreeMap<String, Vec<String>>,
    /// Bloqueios seguidos do `Stop` com `stop_hook_active`, por sessão: (etapa em que contam, quantos).
    #[serde(default)]
    pub stop_counts: BTreeMap<String, (String, u32)>,
    /// Demandas cuja fotografia da suíte já foi disparada (uma vez por demanda).
    #[serde(default)]
    pub baseline_started: BTreeSet<String>,
    /// A suíte no ponto de partida de cada demanda.
    #[serde(default)]
    pub baseline: BTreeMap<String, Baseline>,
    /// Sessões que já foram liberadas uma vez por falta da skill da etapa.
    #[serde(default)]
    pub missing_skill_released: BTreeSet<String>,
    /// Sessões abertas para uma skill de camada do plugin (flow, scan, registry, radar, dreams): não são de demanda.
    #[serde(default)]
    pub layer_sessions: BTreeSet<String>,
    /// Consolidação da memória do projeto (dreams).
    #[serde(default)]
    pub memory: Memory,
    /// Sessões que chamaram alguma ferramenta `mcp__graphify__*` (a principal ou um subagente dela).
    #[serde(default)]
    pub graph_calls: BTreeSet<String>,
    /// Avisos do portão já dados (`<sessão>:<chave>`): cada um aparece uma vez por sessão.
    #[serde(default)]
    pub notices: BTreeSet<String>,
    /// Sessões já lembradas, na entrevista, de consultar o grafo.
    #[serde(default)]
    pub graph_reminded: BTreeSet<String>,
    /// Pedidos recebidos em etapa de entrevista (sem demanda ligada), por sessão: o 1º traz o texto da entrevista, os seguintes são a resposta do dono.
    #[serde(default)]
    pub interview_prompts: BTreeMap<String, u32>,
    /// Demandas consideradas fracasso (etapa pulada, teto de bloqueios): demanda -> motivo.
    #[serde(default)]
    pub failed: BTreeMap<String, String>,
}

/// Contagem para o gatilho dos dreams: demandas fechadas desde o último e quais já foram counted (uma vez cada).
#[derive(Serialize, Deserialize, Default, Clone)]
pub struct Memory {
    #[serde(default)]
    pub closed_since_dream: u32,
    /// Data (`AAAA-MM-DD`) do último `dream-done`.
    #[serde(default)]
    pub last_dream: Option<String>,
    #[serde(default)]
    pub counted: BTreeSet<String>,
}

/// Conta um pedido da sessão feito em etapa de entrevista.
pub fn count_interview_prompt(root: &Path, session: &str) {
    if session.is_empty() {
        return;
    }
    update(root, |st| {
        *st.interview_prompts.entry(session.to_string()).or_insert(0) += 1;
        true
    });
}

/// Marca a demanda `slug` como fracasso (a primeira marca fica; o motivo não é sobrescrito).
pub fn mark_failed(root: &Path, slug: &str, reason: &str) {
    update(root, |st| {
        let new = !st.failed.contains_key(slug);
        if new {
            st.failed.insert(slug.to_string(), reason.to_string());
        }
        new
    });
}

/// O motivo do fracasso da demanda `slug`, se ela está marcada.
pub fn failure_of(root: &Path, slug: &str) -> Option<String> {
    load(root).failed.get(slug).cloned()
}

/// Registra que `session` chamou o MCP do grafo.
pub fn mark_graph_call(root: &Path, session: &str) {
    update(root, |st| st.graph_calls.insert(session.to_string()));
}

/// A sessão já chamou o MCP do grafo?
pub fn graph_called(root: &Path, session: &str) -> bool {
    load(root).graph_calls.contains(session)
}

/// Reserva o lembrete do grafo da sessão: `true` só na primeira vez.
pub fn claim_graph_reminder(root: &Path, session: &str) -> bool {
    let mut first = false;
    update(root, |st| {
        first = st.graph_reminded.insert(session.to_string());
        first
    });
    first
}

/// Reserva o aviso `key` da sessão: `true` só na primeira vez.
pub fn claim_notice(root: &Path, session: &str, key: &str) -> bool {
    let mut first = false;
    update(root, |st| {
        first = st.notices.insert(format!("{session}:{key}"));
        first
    });
    first
}

/// A sessão já fez ao menos um pedido em etapa de entrevista (o que traz o texto da entrevista)?
pub fn interview_started(root: &Path, session: &str) -> bool {
    load(root).interview_prompts.get(session).is_some_and(|n| *n >= 1)
}

/// Conta a demanda `slug` como fechada, uma vez só (idempotente).
pub fn count_closed(root: &Path, slug: &str) {
    update(root, |st| {
        let new = st.memory.counted.insert(slug.to_string());
        if new {
            st.memory.closed_since_dream += 1;
        }
        new
    });
}

/// O `dream-done`: zera o contador e grava a data do dream.
pub fn dream_done(root: &Path, date: &str) {
    update(root, |st| {
        st.memory.closed_since_dream = 0;
        st.memory.last_dream = Some(date.to_string());
        true
    });
}

/// A suíte no commit de partida da demanda: `ok`, o resumo das falhas (≤600 caracteres) ou o erro que impediu de rodar.
#[derive(Serialize, Deserialize, Default, Clone)]
pub struct Baseline {
    #[serde(default)]
    pub ok: bool,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub error: Option<String>,
}

/// O projeto antes de um comando de terminal: impressões do código sujo e os resultados de etapa de `docs/specs/`.
#[derive(Serialize, Deserialize, Default)]
pub struct Before {
    /// Código sujo (caminho -> impressão).
    #[serde(default)]
    pub code: BTreeMap<String, String>,
    /// Resultados de etapa que já existiam em `docs/specs/` (caminhos relativos à raiz).
    #[serde(default, alias = "scratch")]
    pub specs: BTreeSet<String>,
    /// O `HEAD` antes do comando (`None` fora de um repositório ou sem commit).
    #[serde(default)]
    pub head: Option<String>,
    /// As pontas das branches locais antes do comando (nome -> commit).
    #[serde(default)]
    pub branches: BTreeMap<String, String>,
}

fn state_file(root: &Path) -> Option<PathBuf> {
    Some(git::common_dir(root)?.join("mattloop/state.json"))
}

pub fn load(root: &Path) -> State {
    state_file(root)
        .and_then(|f| fs::read_to_string(f).ok())
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

/// Lê, muda e grava o estado sob a trava; `change` devolve `false` quando nada mudou.
/// Com a trava ocupada por mais de ~1 s, grava assim mesmo (a última escrita vence) em vez de perder.
fn update(root: &Path, change: impl FnOnce(&mut State) -> bool) {
    let Some(f) = state_file(root) else { return };
    let Some(dir) = f.parent() else { return };
    if fs::create_dir_all(dir).is_err() {
        return;
    }
    let lock = dir.join("state.json.lock");
    let held = take_lock(&lock);
    let mut st = load(root);
    if change(&mut st) {
        save(&f, dir, &st);
    }
    if held {
        let _ = fs::remove_file(&lock);
    }
}

/// Tenta pegar a trava por ~1 s, em tentativas curtas; `false` se não conseguiu.
fn take_lock(lock: &Path) -> bool {
    for _ in 0..66 {
        if fs::OpenOptions::new().write(true).create_new(true).open(lock).is_ok() {
            return true;
        }
        // trava deixada por um processo que morreu
        let stale = fs::metadata(lock)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|age| age > Duration::from_secs(10));
        if stale {
            let _ = fs::remove_file(lock);
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    false
}

/// Acrescenta `item` à lista se ainda não está; `true` se acrescentou.
fn push_unique(list: &mut Vec<String>, item: &str) -> bool {
    let new = !list.iter().any(|s| s == item);
    if new {
        list.push(item.to_string());
    }
    new
}

/// Marca `skill` como seguida na demanda `slug`.
/// Demanda em fracasso não avança: nada é marcado nela.
pub fn follow(root: &Path, slug: &str, skill: &str) {
    update(root, |st| {
        if st.failed.contains_key(slug) {
            return false;
        }
        push_unique(st.followed.entry(slug.to_string()).or_default(), skill)
    });
}

/// Um passo `block` achou problemas na demanda `slug`: conta a volta; na volta `cap` o passo conta como seguido
/// e os achados (`summary`) vão para as demandas sugeridas. Devolve (volta, fechou o passo).
pub fn record_findings(root: &Path, slug: &str, key: &str, summary: &str, cap: u32) -> (u32, bool) {
    let mut out = (0, false);
    update(root, |st| {
        let n = st.rounds.entry(slug.to_string()).or_default().entry(key.to_string()).or_insert(0);
        *n += 1;
        out = (*n, *n >= cap);
        st.last_findings.entry(slug.to_string()).or_default().insert(key.to_string(), summary.to_string());
        if out.1 {
            push_unique(st.followed.entry(slug.to_string()).or_default(), key);
            push_unique(st.demands.entry(slug.to_string()).or_default(), summary);
        }
        true
    });
    out
}

/// Fecha o passo `block` `key` da demanda `slug` fora do teto de voltas (o teto do Stop o forçou): marca-o seguido e
/// leva o último resumo de achados (ou `fallback`, se não há) para as demandas sugeridas, sem duplicar.
pub fn close_step(root: &Path, slug: &str, key: &str, fallback: &str) {
    update(root, |st| {
        let summary = st.last_findings.get(slug).and_then(|m| m.get(key)).cloned().unwrap_or_else(|| fallback.to_string());
        push_unique(st.followed.entry(slug.to_string()).or_default(), key);
        push_unique(st.demands.entry(slug.to_string()).or_default(), &summary);
        true
    });
}

/// Reserva a fotografia da suíte da demanda `slug`: `true` só na primeira vez.
pub fn claim_baseline(root: &Path, slug: &str) -> bool {
    let mut first = false;
    update(root, |st| {
        first = st.baseline_started.insert(slug.to_string());
        first
    });
    first
}

/// Grava a fotografia da demanda; suíte vermelha vira demanda sugerida.
pub fn set_baseline(root: &Path, slug: &str, b: Baseline) {
    update(root, |st| {
        if b.error.is_none() && !b.ok {
            push_unique(st.demands.entry(slug.to_string()).or_default(), &format!("a suíte já falhava antes da demanda: {}", b.summary));
        }
        st.baseline.insert(slug.to_string(), b);
        true
    });
}

/// A suíte da demanda já falhava no ponto de partida?
pub fn baseline_red(root: &Path, slug: &str) -> bool {
    load(root).baseline.get(slug).is_some_and(|b| b.error.is_none() && !b.ok)
}

/// Conta um bloqueio do `Stop` de `session` na etapa `stage`. Sem `active` (`stop_hook_active`), ou com a etapa diferente da
/// contada, zera a contagem. Sem `session` (vazio) não conta nada. Na `cap`-ésima vez seguida na mesma etapa zera,
/// grava `warning` nas demandas de `slug` (se houver) e devolve `true`: libere.
pub fn stop_block(root: &Path, session: &str, stage: &str, active: bool, cap: u32, slug: Option<&str>, warning: &str) -> bool {
    let mut release = false;
    if session.is_empty() {
        return false;
    }
    update(root, |st| {
        let same = st.stop_counts.get(session).is_some_and(|(s, _)| s == stage);
        if !active || !same {
            st.stop_counts.remove(session);
        }
        if !active {
            return true;
        }
        let n = &mut st.stop_counts.entry(session.to_string()).or_insert((stage.to_string(), 0)).1;
        *n += 1;
        if *n >= cap {
            st.stop_counts.remove(session);
            if let Some(slug) = slug {
                push_unique(st.demands.entry(slug.to_string()).or_default(), warning);
            }
            release = true;
        }
        true
    });
    release
}

/// A primeira liberação de `session` por falta da skill da etapa? (`true` só na primeira vez; sem sessão, sempre.)
pub fn release_missing_skill_once(root: &Path, session: &str) -> bool {
    if session.is_empty() {
        return true;
    }
    // sem onde guardar o estado (fora do Git) a liberação não se repete: libera
    if state_file(root).is_none() {
        return true;
    }
    let mut first = false;
    update(root, |st| {
        first = st.missing_skill_released.insert(session.to_string());
        first
    });
    first
}

/// Registra que `session` leu o texto de `skill`.
pub fn mark_read(root: &Path, session: &str, skill: &str) {
    update(root, |st| {
        push_unique(st.skills_read.entry(session.to_string()).or_default(), skill)
    });
}

/// `session` leu o texto de `skill`?
pub fn has_read(root: &Path, session: &str, skill: &str) -> bool {
    load(root).skills_read.get(session).is_some_and(|l| l.iter().any(|s| s == skill))
}

/// Vincula `session` a `slug` se ainda não tem vínculo. Nunca troca.
pub fn bind(root: &Path, session: &str, slug: &str) {
    update(root, |st| {
        if st.sessions.contains_key(session) {
            return false;
        }
        st.sessions.insert(session.to_string(), slug.to_string());
        true
    });
}

fn save(f: &Path, dir: &Path, st: &State) {
    let Ok(text) = serde_json::to_string_pretty(st) else { return };
    let tmp = dir.join(format!("state.json.tmp.{}", std::process::id()));
    if fs::write(&tmp, text).is_ok() && fs::rename(&tmp, f).is_err() {
        let _ = fs::remove_file(&tmp);
    }
}

/// A sessão foi aberta para uma skill de camada do plugin: não é demanda, então perde o vínculo que o
/// `SessionStart` (sem o pedido) tenha dado e o ciclo passa a ignorá-la.
pub fn mark_layer(root: &Path, session: &str) {
    update(root, |st| {
        let unbound = st.sessions.remove(session).is_some();
        st.layer_sessions.insert(session.to_string()) || unbound
    });
}

/// O comando de camada vale só para o seu turno: o próximo prompt que não é de camada devolve a sessão ao portão.
pub fn unmark_layer(root: &Path, session: &str) {
    update(root, |st| st.layer_sessions.remove(session));
}

pub fn is_layer(root: &Path, session: &str) -> bool {
    load(root).layer_sessions.contains(session)
}

/// Um subagente da sessão começou.
pub fn subagent_start(root: &Path, session: &str, agent: &str) {
    update(root, |st| push_unique(st.subagents.entry(session.to_string()).or_default(), agent));
}

/// Um subagente da sessão terminou.
pub fn subagent_stop(root: &Path, session: &str, agent: &str) {
    update(root, |st| {
        let Some(list) = st.subagents.get_mut(session) else { return false };
        list.retain(|a| a != agent);
        if list.is_empty() {
            st.subagents.remove(session);
        }
        true
    });
}

/// A sessão tem subagente em andamento?
pub fn has_subagents(root: &Path, session: &str) -> bool {
    load(root).subagents.get(session).is_some_and(|l| !l.is_empty())
}

/// Guarda o estado de `session` antes do comando de terminal.
pub fn set_before(root: &Path, session: &str, before: Before) {
    update(root, |st| {
        st.terminal_before.insert(session.to_string(), before);
        true
    });
}

/// Pega (e apaga) o estado guardado por `set_before`.
pub fn take_before(root: &Path, session: &str) -> Option<Before> {
    let mut taken = None;
    update(root, |st| {
        taken = st.terminal_before.remove(session);
        taken.is_some()
    });
    taken
}
