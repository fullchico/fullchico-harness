//! Ganchos do Claude Code: cada um recebe o payload e devolve o JSON de saída, se houver.
use super::gate::project_gate;
use super::session::{self, Ctx, Pick};
use super::stage::{self, Stage};
use super::{approved, guard, outcome};
use crate::base::bridge::block;
use crate::base::rtk;
use crate::base::{marks, state};
use crate::config;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

fn cwd_of(payload: &Value) -> Option<PathBuf> {
    payload.get("cwd").and_then(|c| c.as_str()).map(PathBuf::from)
}

/// A sessão do payload; sem `session_id` vale a anônima (falha fechado, as mesmas regras de qualquer sessão).
fn session_id(payload: &Value) -> Option<&str> {
    Some(payload.get("session_id").and_then(|s| s.as_str()).filter(|s| !s.is_empty()).unwrap_or(session::ANONYMOUS))
}

/// Na entrega, dispara a fotografia da suíte da demanda (só na primeira vez; não espera).
fn ensure_baseline(cwd: &Path, stage: Stage, slug: Option<&str>) {
    if let (Stage::Delivery, Some(slug), Some(root)) = (stage, slug, marks::find_root(cwd)) {
        super::baseline::ensure(&root, slug);
    }
}

/// O aviso de demanda fracassada: o motor não a deixa avançar.
pub fn failed_text(slug: &str, reason: &str) -> String {
    format!("Ciclo Matt — etapa pulada: esta demanda é considerada fracasso — cancele com `fullchico cancel {slug}` e recomece limpo numa demanda nova ({slug}: {reason}). O motor não a deixa avançar de etapa.")
}

/// O fracasso marcado da demanda da sessão, se há (o motivo).
fn failure_of(cwd: &Path, slug: Option<&str>) -> Option<String> {
    state::failure_of(&marks::state_root(cwd)?, slug?)
}

/// O `Stop` confere só arquivos: lista tudo o que falta da etapa. O teto é de 3 bloqueios seguidos com o mesmo conjunto de
/// faltas (o contador zera quando o conjunto muda); no último a sessão para, mas a demanda é marcada como fracasso (nunca libera calado).
fn stop(payload: &Value) -> Option<Value> {
    if payload.get("background_tasks").and_then(|b| b.as_array()).is_some_and(|a| !a.is_empty()) {
        return None;
    }
    let cwd = cwd_of(payload)?;
    let (stage, slug) = session::resolve(&cwd, session_id(payload));
    ensure_baseline(&cwd, stage, slug.as_deref());
    // o portão das camadas barra a ação (PreToolUse), não a conversa: o Stop não o usa
    if let (Some(reason), Some(slug)) = (failure_of(&cwd, slug.as_deref()), slug.as_deref()) {
        return Some(json!({"systemMessage": failed_text(slug, &reason)}));
    }
    if stage.lets_stop() {
        return None;
    }
    if let Some(root) = marks::state_root(&cwd) {
        let active = payload.get("stop_hook_active").and_then(|a| a.as_bool()).unwrap_or(false);
        let key = format!("{}|{}", stage.name(), stage::missing_for(&cwd, slug.as_deref()).join("|"));
        let warning = format!("o ciclo parou na etapa {} sem avançar", stage.name());
        if state::stop_block(&root, session_id(payload).unwrap_or(""), &key, active, stage::MAX_STOP_BLOCKS, slug.as_deref(), &warning) {
            let slug = slug.as_deref()?;
            state::mark_failed(&root, slug, &warning);
            return Some(json!({"systemMessage": failed_text(slug, &warning)}));
        }
    }
    Some(block(stage::stop_text(&cwd, stage, slug.as_deref())))
}

/// Uma nota `.md` gravada na memória do projeto durante o fechamento cumpre o passo `memory`.
fn note_memory_write(ctx: &Ctx, file: &str) {
    if !crate::base::memory::is_note(&ctx.root, &ctx.cwd.join(file)) {
        return;
    }
    if let Some(d) = session::demand_of(&ctx.root, Some(&ctx.session)) {
        if session::stage_of(&ctx.root, &state::load(&ctx.root), &d) == Stage::Closing {
            state::follow(&ctx.root, &d.slug, stage::MEMORY);
        }
    }
}

fn post_tool_use(payload: &Value) -> Option<Value> {
    let ctx = Ctx::from_payload(payload)?;
    let input = payload.get("tool_input")?;
    match payload.get("tool_name")?.as_str()? {
        "Write" | "Edit" | "MultiEdit" => {
            note_memory_write(&ctx, input.get("file_path")?.as_str()?);
            let (slug, _) = guard::spec_target(&ctx.root, &ctx.cwd, input.get("file_path")?.as_str()?)?;
            state::bind(&ctx.root, &ctx.session, &slug);
            // gravar os tickets pode ter levado a demanda à entrega: a fotografia sai do ponto de partida, antes do código
            let (stage, slug) = session::resolve(&ctx.cwd, Some(&ctx.session));
            ensure_baseline(&ctx.cwd, stage, slug.as_deref());
        }
        "Bash" => return outcome::verify_command_result(payload),
        _ => {}
    }
    None
}

/// As skills de camada do plugin: trabalham o projeto, não são uma demanda do ciclo.
const LAYER_SKILLS: &[&str] = &["flow", "scan", "registry", "radar", "dreams"];

/// Comandos livres do portão: não são pedido de demanda (não contam, não avisam, não bloqueiam).
const FREE_COMMANDS: &[&str] = &["doctor", "help"];

fn command_of(prompt: &str) -> Option<&str> {
    let rest = prompt.trim_start().strip_prefix('/')?;
    let word = rest.split_whitespace().next().unwrap_or("");
    Some(word.strip_prefix("fullchico:").unwrap_or(word))
}

/// O pedido é um comando livre (as skills de camada, `/fullchico:doctor`, `/fullchico:help`)?
fn is_free_prompt(prompt: &str) -> bool {
    command_of(prompt).is_some_and(|c| LAYER_SKILLS.contains(&c) || FREE_COMMANDS.contains(&c))
}

/// O comando de terminal roda `fullchico install` ou `fullchico analyze` (a instalação do harness)?
fn is_install_command(command: &str) -> bool {
    let words: Vec<&str> = command.split_whitespace().map(|w| w.trim_matches(['"', '\''])).collect();
    words.windows(2).any(|w| (w[0] == "fullchico" || w[0].ends_with("/fullchico")) && matches!(w[1], "install" | "analyze"))
}

/// O pedido invoca uma skill de camada (`/fullchico:flow` ou `/flow`, com argumentos ou não)?
fn is_layer_prompt(prompt: &str) -> bool {
    let Some(rest) = prompt.trim_start().strip_prefix('/') else { return false };
    let word = rest.split_whitespace().next().unwrap_or("");
    let name = word.strip_prefix("fullchico:").unwrap_or(word);
    LAYER_SKILLS.contains(&name)
}

/// Turno de camada: o pedido deste prompt invoca uma skill de camada (a sessão fica marcada só para este turno), ou a instalação
/// do harness marcou o turno. O próximo prompt que não é comando de camada desmarca e o portão volta a valer.
/// No turno de camada o ciclo não vincula demanda, não injeta texto e o `Stop` libera.
fn layer_session(event: &str, payload: &Value) -> bool {
    let Some(root) = cwd_of(payload).and_then(|c| marks::state_root(&c)) else { return false };
    let Some(session) = session_id(payload) else { return false };
    if event == "UserPromptSubmit" {
        if payload.get("prompt").and_then(|p| p.as_str()).is_some_and(is_layer_prompt) {
            state::mark_layer(&root, session);
        } else {
            state::unmark_layer(&root, session);
        }
    }
    state::is_layer(&root, session)
}

/// A instalação do harness (`fullchico install`/`analyze` no terminal) é livre: a sessão vira de camada, não de demanda.
fn note_install(payload: &Value) {
    let is_install = payload.get("tool_name").and_then(Value::as_str) == Some("Bash")
        && payload["tool_input"]["command"].as_str().is_some_and(is_install_command);
    if let (true, Some(root), Some(session)) = (is_install, cwd_of(payload).and_then(|c| marks::state_root(&c)), session_id(payload)) {
        state::mark_layer(&root, session);
    }
}

/// Contexto do ciclo: as demandas candidatas, ou o texto da etapa.
fn context(payload: &Value, event: &str) -> Option<Value> {
    let cwd = cwd_of(payload)?;
    let session = session_id(payload);
    // pedido de demanda: o prompt que não é comando livre. É nele (e só uma vez por sessão e motivo) que o portão avisa.
    let request = event == "UserPromptSubmit" && !payload.get("prompt").and_then(Value::as_str).is_some_and(is_free_prompt);
    let notice = request.then(|| project_gate(&cwd)).flatten().and_then(|(root, gate)| {
        // sem repositório não há onde guardar o aviso: ele repete a cada pedido
        let first = match (&root, session) {
            (Some(root), Some(s)) => state::claim_notice(root, s, &gate.key()),
            _ => true,
        };
        first.then(|| gate.text())
    });
    // sem tracker não há etapa a guiar: só o aviso do portão
    if marks::find_root(&cwd).is_none() {
        return notice.map(|t| json!({"hookSpecificOutput": {"hookEventName": event, "additionalContext": t}}));
    }
    let candidates = match marks::find_root(&cwd).map(|r| session::pick(&r, session)) {
        Some(Pick::Candidates(names)) => Some(names),
        _ => None,
    };
    let text = match candidates {
        Some(names) => {
            // vários candidatos sem vínculo: o pedido conta, e o código da sessão principal fica barrado até ela se ligar
            if let (true, Some(root), Some(s)) = (request, marks::find_root(&cwd), session) {
                state::count_interview_prompt(&root, s);
            }
            format!(
            "Ciclo Matt — há mais de uma demanda em aberto: {}. Esta sessão ainda não está ligada a nenhuma; \
ela se liga à primeira demanda em que escrever em docs/specs/<demanda>/. Não escolho por você.",
            names.join(", ")
            )
        }
        None => {
            let (stage, slug) = session::resolve(&cwd, session);
            ensure_baseline(&cwd, stage, slug.as_deref());
            if request && stage == Stage::Interview && slug.is_none() {
                if let (Some(root), Some(s)) = (marks::find_root(&cwd), session) {
                    state::count_interview_prompt(&root, s);
                }
            }
            match failure_of(&cwd, slug.as_deref()) {
                Some(reason) => failed_text(slug.as_deref().unwrap_or(""), &reason),
                None => stage::text(&cwd, stage, slug.as_deref()),
            }
        }
    };
    let off = (event == "SessionStart")
        .then(|| marks::find_root(&cwd).filter(|r| !crate::base::memory::enabled(r)))
        .flatten()
        .map(|_| "Aviso: a memória nativa do Claude está desligada neste projeto; o fechamento não grava nem exige a memória.".to_string());
    let text = off.map_or(text.clone(), |w| format!("{w} {text}"));
    let text = notice.map_or(text.clone(), |n| format!("{n} {text}"));
    let warning = (event == "SessionStart").then(|| marks::find_root(&cwd).and_then(|r| config::map_warning(&r))).flatten();
    let text = warning.map_or(text.clone(), |w| format!("{w} {text}"));
    Some(json!({"hookSpecificOutput": {"hookEventName": event, "additionalContext": text}}))
}

/// O terminal da sessão principal é barrado antes só se grava código por forma reconhecida (`bash_write_guard`);
/// o resto confere-se pelo resultado depois (`outcome`). Os demais vão à guarda.
fn pre_tool_use(payload: &Value) -> Option<Value> {
    let tool = payload.get("tool_name")?.as_str()?;
    if payload.get("tool_input").is_some() && tool == "Bash" {
        return guard::bash_write_guard(payload).or_else(|| outcome::snapshot_before_command(payload));
    }
    guard::pre_tool_use(payload)
}

/// Uma chamada a `mcp__graphify__*` (da sessão principal ou de um subagente) fica registrada na sessão.
fn note_graph_call(payload: &Value) {
    if !payload.get("tool_name").and_then(Value::as_str).is_some_and(|t| t.starts_with("mcp__graphify__")) {
        return;
    }
    if let (Some(root), Some(s)) = (cwd_of(payload).and_then(|c| marks::find_root(&c)), session_id(payload)) {
        state::mark_graph_call(&root, s);
    }
}

/// O comando de terminal que falhou (`PostToolUseFailure`) tem o mesmo tratamento do que passou.
fn is_bash_failure(event: &str, payload: &Value) -> bool {
    event == "PostToolUseFailure" && payload.get("tool_name").and_then(Value::as_str) == Some("Bash")
}

/// O que mudou fora do prompt do dono (o aceite do registro e os `loop` do mapa contra o último estado aprovado) e foi desfeito
/// agora. Vale em TODO gancho: a escrita atrasada, em segundo plano, de comando paralelo ou de comando que sai com erro é pega
/// no gancho seguinte, qualquer que seja. No `PostToolUse` de um comando aprovado pelo dono o disco vira o novo aprovado.
fn approved_notice(event: &str, payload: &Value) -> approved::Notice {
    if event == "rtk" {
        return approved::Notice::default();
    }
    let Some(root) = approved::root_of(payload) else { return approved::Notice::default() };
    if is_bash_failure(event, payload) || (event == "PostToolUse" && payload.get("tool_name").and_then(Value::as_str) == Some("Bash")) {
        let command = payload["tool_input"]["command"].as_str().unwrap_or_default();
        return approved::after_command(&root, command, outcome::approved_before(payload).as_ref());
    }
    approved::enforce(&root)
}

/// Junta o aviso do estado aprovado à saída do gancho: o que foi desfeito bloqueia nos ganchos que bloqueiam e vai como
/// contexto/mensagem nos demais; o que só se avisa (o Git mudou o `loop`) vai como mensagem e contexto, sem bloquear.
fn attach_notice(event: &str, out: Option<Value>, notice: approved::Notice) -> Option<Value> {
    let mut v = out.unwrap_or_else(|| json!({}));
    if let Some(info) = notice.info {
        let old = v["systemMessage"].as_str().map(|t| format!("\n{t}")).unwrap_or_default();
        v["systemMessage"] = json!(format!("{info}{old}"));
        if matches!(event, "UserPromptSubmit" | "SessionStart" | "PostToolUse" | "PostToolUseFailure" | "PreToolUse") {
            let old = v["hookSpecificOutput"]["additionalContext"].as_str().map(|t| format!(" {t}")).unwrap_or_default();
            v["hookSpecificOutput"]["hookEventName"] = json!(event);
            v["hookSpecificOutput"]["additionalContext"] = json!(format!("{info}{old}"));
        }
    }
    let Some(notice) = notice.undone else { return Some(v) };
    match event {
        "PostToolUse" | "PostToolUseFailure" | "Stop" => {
            let reason = match v["reason"].as_str() {
                Some(r) => format!("{notice}\n{r}"),
                None => notice,
            };
            v["decision"] = json!("block");
            v["reason"] = json!(reason);
        }
        _ => {
            v["systemMessage"] = json!(notice);
            if matches!(event, "UserPromptSubmit" | "SessionStart") {
                let old = v["hookSpecificOutput"]["additionalContext"].as_str().map(|t| format!(" {t}")).unwrap_or_default();
                v["hookSpecificOutput"] = json!({"hookEventName": event, "additionalContext": format!("{notice}{old}")});
            }
        }
    }
    Some(v)
}

/// Trata o gancho `event`: primeiro confere o último estado aprovado (aceite e gates), depois despacha.
pub fn handle(event: &str, payload: &Value) -> Option<Value> {
    let mut notice = approved_notice(event, payload);
    if let (Some(n), "PreToolUse") = (&notice.undone, event) {
        return Some(guard::deny_json(n.clone())); // o comando nem começa; o disco já voltou
    }
    // comando que falhou: o mesmo tratamento do que passou; o aviso vai também como contexto (a falha não lê `decision`)
    let failure = is_bash_failure(event, payload);
    let out = dispatch(if failure { "PostToolUse" } else { event }, payload);
    let out = if notice.undone.is_some() || notice.info.is_some() { attach_notice(event, out, std::mem::take(&mut notice)) } else { out };
    match (failure, out) {
        (true, Some(mut v)) => {
            let reason = v["reason"].as_str().map(str::to_string);
            if let Some(r) = reason {
                v["hookSpecificOutput"] = json!({"hookEventName": "PostToolUseFailure", "additionalContext": r});
            }
            Some(v)
        }
        (_, out) => out,
    }
}

/// Trata o gancho `event`; `SubagentStart`/`SubagentStop` só registram o subagente ativo da sessão,
/// e as demais chamadas de subagente não mudam nada.
fn dispatch(event: &str, payload: &Value) -> Option<Value> {
    // cafeína automática: o Claude está trabalhando (vale também para subagente)
    if matches!(event, "UserPromptSubmit" | "PostToolUse" | "PostToolUseFailure" | "SubagentStart" | "SubagentStop") {
        if let Some(cwd) = cwd_of(payload) {
            crate::base::awake::renew(&cwd);
        }
    }
    if event == "SubagentStart" || event == "SubagentStop" {
        let ctx = Ctx::from_payload(payload)?;
        let agent = payload.get("agent_id")?.as_str()?;
        if event == "SubagentStart" {
            state::subagent_start(&ctx.root, &ctx.session, agent);
        } else {
            state::subagent_stop(&ctx.root, &ctx.session, agent);
        }
        return None;
    }
    if event == "rtk" {
        return rtk::run(payload);
    }
    if event == "PreToolUse" {
        if let Some(deny) = guard::registry_guard(payload)
            .or_else(|| guard::exposure_guard(payload))
            .or_else(|| guard::evidence_agent_guard(payload))
            .or_else(|| guard::failed_pr_guard(payload))
            .or_else(|| guard::failed_code_guard(payload).filter(|_| payload.get("agent_id").is_some()))
            .or_else(|| guard::early_question_guard(payload))
        {
            // o comando do dono vai ao prompt de permissão: a fotografia de antes dele é tirada mesmo assim
            if payload.get("tool_name").and_then(Value::as_str) == Some("Bash") && deny.to_string().contains("\"permissionDecision\":\"ask\"") {
                outcome::snapshot_before_command(payload);
            }
            return Some(deny); // vale também para subagente
        }
    }
    if event == "PostToolUse" {
        note_graph_call(payload); // vale também para subagente
        outcome::note_step_agent_write(payload);
        if let Some(block) = guard::exposure_net(payload) {
            return Some(block); // a rede varre o arquivo do disco, de qualquer sessão
        }
    }
    if payload.get("agent_id").is_some() {
        // o terminal do subagente é livre para código, mas não para expor segredo em `docs/`
        if payload.get("tool_name").and_then(Value::as_str) == Some("Bash") {
            match event {
                "PreToolUse" => return outcome::snapshot_before_command(payload),
                "PostToolUse" => return outcome::verify_command_result(payload),
                _ => {}
            }
        }
        return None;
    }
    if event == "PostToolUse" {
        note_install(payload);
    }
    if matches!(event, "Stop" | "SessionStart" | "UserPromptSubmit") && layer_session(event, payload) {
        return None;
    }
    match event {
        "Stop" => stop(payload),
        "PostToolUse" => post_tool_use(payload),
        "PreToolUse" => pre_tool_use(payload),
        "SessionStart" | "UserPromptSubmit" => context(payload, event),
        _ => None,
    }
}
