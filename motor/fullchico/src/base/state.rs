//! Estado fora do Git: `<git-common-dir>/fullchico/state.json` (sessão -> demanda).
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
    /// Marcas já cumpridas por demanda (os passos embutidos `memory` e `dreams`).
    #[serde(default)]
    pub followed: BTreeMap<String, Vec<String>>,
    /// Estado do projeto antes do comando de terminal em curso, por sessão.
    #[serde(default)]
    pub terminal_before: BTreeMap<String, Before>,
    /// Subagentes em andamento (`agent_id`), por sessão principal.
    #[serde(default)]
    pub subagents: BTreeMap<String, Vec<String>>,
    /// Achados que sobraram (Stop repetido, suíte vermelha na partida), por demanda: viram demanda sugerida ao dono.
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
    /// Pedidos recebidos em etapa de entrevista (sem demanda ligada), por sessão: o 1º traz o texto da entrevista, os seguintes são a resposta do dono.
    #[serde(default)]
    pub interview_prompts: BTreeMap<String, u32>,
    /// Demandas consideradas fracasso (etapa pulada, teto de bloqueios): demanda -> motivo.
    #[serde(default)]
    pub failed: BTreeMap<String, String>,
    /// Demandas em fracasso canceladas pelo `fullchico cancel`: a pasta fica (histórico), mas não trava as novas.
    #[serde(default)]
    pub cancelled: BTreeSet<String>,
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

/// Cancela a demanda `slug`, que precisa estar em fracasso: solta as sessões ligadas a ela (e os contadores delas).
pub fn cancel(root: &Path, slug: &str) -> Result<(), String> {
    if !load(root).failed.contains_key(slug) {
        return Err(format!("a demanda {slug} não está em fracasso; só demanda em fracasso é cancelada"));
    }
    update(root, |st| {
        let bound: Vec<String> = st.sessions.iter().filter(|(_, d)| *d == slug).map(|(s, _)| s.clone()).collect();
        for s in &bound {
            st.sessions.remove(s);
            st.stop_counts.remove(s);
        }
        st.cancelled.insert(slug.to_string());
        true
    });
    Ok(())
}

/// O motivo do fracasso da demanda `slug`, se ela está marcada.
pub fn failure_of(root: &Path, slug: &str) -> Option<String> {
    load(root).failed.get(slug).cloned()
}

/// Registra que `session` chamou o MCP do grafo.
pub fn mark_graph_call(root: &Path, session: &str) {
    update(root, |st| st.graph_calls.insert(session.to_string()));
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
    /// Os arquivos de evidência (os dois `review-*.md` e `<passo>.md`) antes do comando: caminho -> hash do conteúdo.
    #[serde(default)]
    pub evidence: BTreeMap<String, String>,
    /// O texto desses arquivos de evidência antes do comando (para desfazer a escrita do agente errado).
    #[serde(default)]
    pub evidence_text: BTreeMap<String, String>,
    /// O aceite do dono (`<git-common-dir>/fullchico/registry.json`) antes do comando; `None` = a fotografia não foi tirada.
    #[serde(default)]
    pub accept: Option<AcceptPrint>,
    /// O último estado aprovado (`cycle::approved`) como estava antes do comando: se o comando o apagar, ele volta daqui.
    #[serde(default)]
    pub approved: Option<crate::cycle::approved::Photo>,
}

/// O conteúdo do aceite do dono antes de um comando de terminal (`None` = o arquivo não existia).
#[derive(Serialize, Deserialize, Default)]
pub struct AcceptPrint {
    pub bytes: Option<Vec<u8>>,
}

fn state_file(root: &Path) -> Option<PathBuf> {
    Some(git::common_dir(root)?.join("fullchico/state.json"))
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

const STALE_AFTER: Duration = Duration::from_secs(10);

/// Tenta pegar a trava em tentativas curtas, esperando até a idade em que uma trava abandonada é quebrada
/// (um dono vivo sob carga pode segurá-la por mais de 1 s; gravar sem ela perde a escrita do outro);
/// `false` se não conseguiu.
fn take_lock(lock: &Path) -> bool {
    for _ in 0..(STALE_AFTER.as_millis() / 15 + 60) {
        if fs::OpenOptions::new().write(true).create_new(true).open(lock).is_ok() {
            return true;
        }
        // trava deixada por um processo que morreu
        let stale = fs::metadata(lock)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|age| age > STALE_AFTER);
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

/// Conta um bloqueio do `Stop` de `session` para o conjunto de faltas `stage` (etapa e faltas juntas). Sem `active` (`stop_hook_active`), ou com o
/// conjunto diferente do contado, zera a contagem. Sem `session` (vazio) não conta nada. Na `cap`-ésima vez seguida no mesmo conjunto zera,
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
