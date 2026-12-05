//! Ganchos do Claude Code: cada um recebe o payload e devolve o JSON de saída, se houver.
use super::gate::project_gate;
use super::session::{self, Ctx, Pick};
use super::stage::{self, CycleSkill, Stage};
use super::{guard, outcome};
use crate::base::bridge::block;
use crate::base::rtk;
use crate::base::{bridge, marks, state};
use crate::config::{self, Run};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

fn cwd_of(payload: &Value) -> Option<PathBuf> {
    payload.get("cwd").and_then(|c| c.as_str()).map(PathBuf::from)
}

/// A sessão do payload; sem `session_id` vale a anônima (falha fechado, as mesmas regras de qualquer sessão).
fn session_id(payload: &Value) -> Option<&str> {
    Some(payload.get("session_id").and_then(|s| s.as_str()).filter(|s| !s.is_empty()).unwrap_or(session::ANONYMOUS))
}

/// Na execução, dispara a fotografia da suíte da demanda (só na primeira vez; não espera).
fn ensure_baseline(cwd: &Path, stage: Stage, slug: Option<&str>) {
    if let (Stage::Execution, Some(slug), Some(root)) = (stage, slug, marks::find_root(cwd)) {
        super::baseline::ensure(&root, slug);
    }
}

/// O aviso de demanda fracassada: o motor não a deixa avançar.
pub fn failed_text(slug: &str, reason: &str) -> String {
    format!("Ciclo Matt — etapa pulada: esta demanda é considerada fracasso — cancele e recomece limpo ({slug}: {reason}). O motor não a deixa avançar de etapa.")
}

/// O fracasso marcado da demanda da sessão, se há (o motivo).
fn failure_of(cwd: &Path, slug: Option<&str>) -> Option<String> {
    state::failure_of(&marks::state_root(cwd)?, slug?)
}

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
    if stage == Stage::Interview {
        if let Some(text) = graph_reminder(&cwd, session_id(payload)) {
            return Some(block(text));
        }
    }
    if stage.lets_stop() {
        return None;
    }
    // sem a skill da etapa instalada o modelo não tem como avançar: libera avisando, mas só uma vez por sessão;
    // depois disso vale o bloqueio normal (e o teto de bloqueios seguidos)
    let root = marks::state_root(&cwd);
    let session = session_id(payload).unwrap_or("");
    if let Some(skill) = stage.skill().filter(|s| bridge::skill_path(&cwd, s.name()).is_none()) {
        if root.as_deref().is_none_or(|r| state::release_missing_skill_once(r, session)) {
            let name = skill.name();
            return Some(json!({"systemMessage": format!(
                "Ciclo Matt — a skill {name} (etapa {}) não está instalada; o ciclo segue sem ela. Instale o plugin mattpocock-skills para o ciclo completo.",
                stage.name()
            )}));
        }
    }
    // teto de bloqueios seguidos na mesma etapa: o Stop com `stop_hook_active` repetido sem a etapa avançar deixa a sessão parar
    // (não a prende em laço), mas marca a demanda como fracasso: nunca libera calado
    let (mut stage, mut slug) = (stage, slug);
    if let Some(root) = root {
        let active = payload.get("stop_hook_active").and_then(|a| a.as_bool()).unwrap_or(false);
        let warning = format!("o ciclo parou na etapa {} sem avançar", stage.name());
        if state::stop_block(&root, session, stage.name(), active, stage::MAX_STOP_BLOCKS, slug.as_deref(), &warning) {
            // passo `block` com volta registrada: o teto fecha o passo como no teto de voltas e o ciclo segue (não libera)
            let name = slug.as_deref().unwrap_or("");
            if let Some(step) = slug.as_deref().and_then(|s| stuck_blocking_step(&root, stage, s)) {
                state::close_step(&root, name, &step.key(), &format!("o passo {} ficou com achados sem correção", step.id));
            } else if stage == Stage::Execution && state::baseline_red(&root, name) {
                // a suíte já era vermelha no ponto de partida: o motor encerra a execução e o ciclo segue para a entrega
                state::follow(&root, name, CycleSkill::ImplementSpec.name());
                state::follow(&root, name, stage::EXECUTION_CLOSED);
            } else {
                let Some(slug) = slug.as_deref() else { return None };
                state::mark_failed(&root, slug, &warning);
                return Some(json!({"systemMessage": failed_text(slug, &warning)}));
            }
            (stage, slug) = session::resolve(&cwd, session_id(payload));
        }
    }
    let mut text = stage::text(&cwd, stage, slug.as_deref());
    if let Some(note) = audit_warning(&cwd, stage, slug.as_deref()) {
        text = format!("{text} {note}");
    }
    Some(block(text))
}

/// Na entrevista, com o grafo ligado e nenhuma consulta a ele na sessão, o lembrete (uma vez por sessão que já fez um pedido).
fn graph_reminder(cwd: &Path, session: Option<&str>) -> Option<String> {
    let (root, s) = (marks::find_root(cwd)?, session.filter(|s| !s.is_empty())?);
    let due = crate::base::belt::graph_rail(&root) && state::interview_started(&root, s) && !state::graph_called(&root, s);
    (due && state::claim_graph_reminder(&root, s)).then(|| format!("Ciclo Matt — etapa interview. {}", stage::GRAPH_NOTE))
}

/// O primeiro passo `block` exigido de `stage`, ainda não seguido, que já teve ao menos uma volta com achados.
fn stuck_blocking_step(root: &Path, stage: Stage, slug: &str) -> Option<stage::Step> {
    let st = state::load(root);
    let followed = st.followed.get(slug).cloned().unwrap_or_default();
    stage::steps(root).into_iter().find(|s| {
        s.enforce
            && s.stage == stage
            && s.on_findings == "block"
            && !followed.contains(&s.key())
            && st.rounds.get(slug).and_then(|r| r.get(&s.key())).is_some_and(|n| *n >= 1)
    })
}

/// No fechamento, sem `loop` no mapa e sem a skill do ponytail na ponte: o audit padrão não é exigido; avisa uma vez por demanda.
fn audit_warning(cwd: &Path, stage: Stage, slug: Option<&str>) -> Option<String> {
    let (root, slug) = (marks::find_root(cwd)?, slug?);
    let name = "ponytail-audit";
    if stage != Stage::Closing || config::loop_steps(&root).is_some() || bridge::skill_path(cwd, name).is_some() {
        return None;
    }
    let mark = "audit-warned";
    if state::load(&root).followed.get(slug).is_some_and(|f| f.iter().any(|x| x == mark)) {
        return None;
    }
    state::follow(&root, slug, mark);
    Some(format!("Aviso: não achei a skill {name} instalada (ponytail); o fechamento segue sem o audit."))
}

/// A demanda da sessão, se `skill` é de seguimento registrado na etapa atual dela.
fn followed_slug(root: &Path, session: &str, skill: CycleSkill) -> Option<String> {
    let d = session::demand_of(root, Some(session))?;
    session::stage_of(root, &state::load(root), &d).follows(skill).then_some(d.slug)
}

/// `file` é o SKILL.md da skill `name` na ponte?
fn is_skill_text(cwd: &Path, file: &Path, name: &str) -> bool {
    let Some(bridge_path) = bridge::skill_path(cwd, name) else { return false };
    file == bridge_path
        || matches!((file.canonicalize(), bridge_path.canonicalize()), (Ok(a), Ok(b)) if a == b)
}

/// Registra a leitura de `skill` pela sessão e, se é a da etapa atual e de seguimento registrado, o seguimento.
/// A leitura do `SKILL.md` (Read ou terminal) ou a chamada da skill (ferramenta Skill) contam; o artefato dela é conferido à parte
/// (a etapa vem dos arquivos; o guard e o fechamento exigem spec, ticket com `Status:` e `retro.md` válido).
fn note_skill(ctx: &Ctx, skill: CycleSkill) {
    if skill.read_is_checked() {
        state::mark_read(&ctx.root, &ctx.session, skill.name());
    }
    if let Some(slug) = followed_slug(&ctx.root, &ctx.session, skill) {
        state::follow(&ctx.root, &slug, skill.name());
    }
}

/// Qualquer `Agent` da sessão principal nas etapas dos tickets e da execução é o `implement-spec` em ação
/// (com ou sem `isolation`: o implementador pode criar o próprio worktree): marca-o seguido na demanda da
/// sessão. O guard de código impede a sessão principal de escrever o código, que vem dos subagentes.
fn note_implementer_dispatch(ctx: &Ctx) {
    if let Some(d) = session::demand_of(&ctx.root, Some(&ctx.session)) {
        if matches!(session::stage_of(&ctx.root, &state::load(&ctx.root), &d), Stage::Tickets | Stage::Execution) {
            state::follow(&ctx.root, &d.slug, CycleSkill::ImplementSpec.name());
        }
    }
}

/// Passos do loop da etapa atual da demanda da sessão que `hit` reconhece (skill chamada ou lida, subagente
/// disparado): marca-os seguidos. Fora da etapa do passo, não conta.
fn note_steps(ctx: &Ctx, hit: impl Fn(&Run) -> bool) {
    let Some(d) = session::demand_of(&ctx.root, Some(&ctx.session)) else { return };
    let stage = session::stage_of(&ctx.root, &state::load(&ctx.root), &d);
    for step in stage::steps(&ctx.root).iter().filter(|s| s.stage == stage && hit(&s.run)) {
        state::follow(&ctx.root, &d.slug, &step.key());
    }
}

/// Todo o texto de `v` (strings de qualquer profundidade), um trecho por linha.
fn flatten(v: &Value, out: &mut String) {
    match v {
        Value::String(t) => {
            out.push_str(&t.replace("\\n", "\n"));
            out.push('\n');
        }
        Value::Array(a) => a.iter().for_each(|x| flatten(x, out)),
        Value::Object(o) => o.values().for_each(|x| flatten(x, out)),
        _ => {}
    }
}

/// O veredito do relato final do subagente: `Some(true)` com `VERDICT: findings`, `Some(false)` com `ok`,
/// `None` sem linha de veredito. Vale a última linha de veredito; devolve também o relato sem essa linha.
fn verdict(response: &Value) -> (Option<bool>, String) {
    let mut text = String::new();
    flatten(response, &mut text);
    let mut found = None;
    let mut rest = vec![];
    for line in text.lines() {
        let t = line.trim().trim_matches(['*', '`', '#', ' ']);
        let value = t.get(..8).filter(|h| h.eq_ignore_ascii_case("VERDICT:")).map(|_| t[8..].trim().trim_matches(['*', '`']).to_lowercase());
        match value {
            // o modelo ecoando o formato (`ok|findings`) não é veredito; vale só a palavra inteira
            Some(v) if v.contains('|') => {}
            Some(v) => match v.split(|c: char| !c.is_alphanumeric()).next() {
                Some("findings") => found = Some(true),
                Some("ok") => found = Some(false),
                _ => {}
            },
            None => rest.push(line.trim()),
        }
    }
    let mut summary = rest.join(" ").split_whitespace().collect::<Vec<_>>().join(" ");
    if summary.chars().count() > 600 {
        summary = summary.chars().take(600).collect::<String>() + "…";
    }
    (found, summary)
}

/// O contexto que o `PostToolUse` entrega ao modelo.
fn context_out(text: String) -> Value {
    json!({"hookSpecificOutput": {"hookEventName": "PostToolUse", "additionalContext": text}})
}

/// Um `Agent` da sessão principal: marca seguidos os passos da etapa atual que ele cumpre. Passo `block` com
/// `VERDICT: findings` ou sem veredito não conta como seguido (conta a volta); na `MAX_ROUNDS`-ésima volta fecha e os achados
/// viram demanda sugerida. Devolve o aviso ao modelo quando houve achados.
fn note_agent_steps(ctx: &Ctx, kind: &str, response: Option<&Value>) -> Option<Value> {
    let d = session::demand_of(&ctx.root, Some(&ctx.session))?;
    if state::failure_of(&ctx.root, &d.slug).is_some() {
        return None; // demanda em fracasso não avança
    }
    let stage = session::stage_of(&ctx.root, &state::load(&ctx.root), &d);
    let (findings, summary) = response.map(verdict).unwrap_or((None, String::new()));
    let mut notes = vec![];
    for step in stage::steps(&ctx.root).iter().filter(|s| s.stage == stage && matches!(&s.run, Run::Agent(n) if n == kind)) {
        let blocks = step.on_findings == "block";
        // Passo bloquear só é seguido com `VERDICT: ok`; sem a linha de veredito não passa (conta a volta).
        if !blocks || findings == Some(false) {
            state::follow(&ctx.root, &d.slug, &step.key());
            continue;
        }
        let no_verdict = findings.is_none();
        let (round, closed) = state::record_findings(&ctx.root, &d.slug, &step.key(), &format!("{}: {summary}", step.id), stage::MAX_ROUNDS);
        if closed {
            // esgotadas as voltas do passo `block`: a demanda é marcada como fracasso, como no teto do Stop
            let reason = if no_verdict {
                format!("o passo {} não devolveu `VERDICT: ok|findings` nas {} voltas", step.id, stage::MAX_ROUNDS)
            } else {
                format!("o passo {} ainda achou problemas na volta {round} de {}: {summary}", step.id, stage::MAX_ROUNDS)
            };
            state::mark_failed(&ctx.root, &d.slug, &reason);
            notes.push(failed_text(&d.slug, &reason));
            continue;
        }
        notes.push(if no_verdict {
            format!("O passo {} não devolveu `VERDICT: ok|findings`; rode de novo pedindo a linha de veredito (volta {round} de {}).", step.id, stage::MAX_ROUNDS)
        } else {
            format!("O passo {} achou problemas: dispare um implementador (worktree) para corrigir os achados e um merger, como no code-review do Matt, e rode o passo {} de novo (volta {round} de {}).", step.id, step.id, stage::MAX_ROUNDS)
        });
    }
    (!notes.is_empty()).then(|| context_out(notes.join(" ")))
}

/// A ferramenta Skill chamou `name` (exato ou com o prefixo do plugin dono)?
fn is_called(name: &str, wanted: &str) -> bool {
    name == wanted || name.strip_suffix(wanted).is_some_and(|p| p.ends_with(':'))
}

/// O comando cita `<name>/SKILL.md` com caminho relativo (depois de um `cd`), com o nome inteiro (`xto-spec/` não vale)?
fn relative_skill_ref(command: &str, name: &str) -> bool {
    let needle = format!("{name}/SKILL.md");
    command.match_indices(&needle).any(|(i, _)| {
        command[..i].chars().next_back().is_none_or(|c| !(c.is_alphanumeric() || matches!(c, '-' | '_' | '.' | '/')))
    })
}

/// O texto do comando traz o caminho do SKILL.md de uma skill do ciclo (o da ponte, ou `/<nome>/SKILL.md`
/// dentro da pasta do Matt)? Conta como lida, como pela ferramenta Read. Vale também para as skills do loop.
fn note_reads_in_command(ctx: &Ctx, command: &str) {
    for skill in CycleSkill::TRACKED {
        let name = skill.name();
        let by_bridge = bridge::skill_path(&ctx.cwd, name).is_some_and(|p| command.contains(&*p.to_string_lossy()));
        let in_matt_folder = command.contains("mattpocock-skills")
            || bridge::skill_path(&ctx.cwd, name).and_then(|p| p.parent()?.parent().map(|d| command.contains(&*d.to_string_lossy()))).unwrap_or(false);
        let by_folder = in_matt_folder && (command.contains(&format!("/{name}/SKILL.md")) || relative_skill_ref(command, name));
        if by_bridge || by_folder {
            note_skill(ctx, skill);
        }
    }
    note_steps(ctx, |run| {
        matches!(run, Run::Skill(n) if bridge::skill_path(&ctx.cwd, n).is_some_and(|p| command.contains(&*p.to_string_lossy())))
    });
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
            // gravar os tickets pode ter levado a demanda à execução: a fotografia sai do ponto de partida, antes do código
            let (stage, slug) = session::resolve(&ctx.cwd, Some(&ctx.session));
            ensure_baseline(&ctx.cwd, stage, slug.as_deref());
        }
        "Agent" => {
            note_implementer_dispatch(&ctx);
            let kind = input.get("subagent_type").and_then(|t| t.as_str()).unwrap_or("");
            return note_agent_steps(&ctx, kind, payload.get("tool_response"));
        }
        "Skill" => {
            let name = input.get("skill")?.as_str()?;
            if let Some(skill) = CycleSkill::from_tool_name(name) {
                note_skill(&ctx, skill);
            }
            note_steps(&ctx, |run| matches!(run, Run::Skill(n) if is_called(name, n)));
        }
        "Read" => {
            let file = ctx.cwd.join(input.get("file_path")?.as_str()?);
            if let Some(skill) = CycleSkill::TRACKED.into_iter().find(|s| is_skill_text(&ctx.cwd, &file, s.name())) {
                note_skill(&ctx, skill);
            }
            note_steps(&ctx, |run| matches!(run, Run::Skill(n) if is_skill_text(&ctx.cwd, &file, n)));
        }
        "Bash" => {
            note_reads_in_command(&ctx, input.get("command").and_then(|c| c.as_str()).unwrap_or(""));
            return outcome::verify_command_result(payload);
        }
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
    Some(word.strip_prefix("fc:").unwrap_or(word))
}

/// O pedido é um comando livre (as skills de camada, `/fc:doctor`, `/fc:help`)?
fn is_free_prompt(prompt: &str) -> bool {
    command_of(prompt).is_some_and(|c| LAYER_SKILLS.contains(&c) || FREE_COMMANDS.contains(&c))
}

/// O comando de terminal roda `mattloop install` ou `mattloop analyze` (a instalação do harness)?
fn is_install_command(command: &str) -> bool {
    let words: Vec<&str> = command.split_whitespace().map(|w| w.trim_matches(['"', '\''])).collect();
    words.windows(2).any(|w| (w[0] == "mattloop" || w[0].ends_with("/mattloop")) && matches!(w[1], "install" | "analyze"))
}

/// O pedido invoca uma skill de camada (`/fc:flow` ou `/flow`, com argumentos ou não)?
fn is_layer_prompt(prompt: &str) -> bool {
    let Some(rest) = prompt.trim_start().strip_prefix('/') else { return false };
    let word = rest.split_whitespace().next().unwrap_or("");
    let name = word.strip_prefix("fc:").unwrap_or(word);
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

/// A instalação do harness (`mattloop install`/`analyze` no terminal) é livre: a sessão vira de camada, não de demanda.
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
            let text = match failure_of(&cwd, slug.as_deref()) {
                Some(reason) => failed_text(slug.as_deref().unwrap_or(""), &reason),
                None => stage::text(&cwd, stage, slug.as_deref()),
            };
            match stage.skill().filter(|s| bridge::skill_path(&cwd, s.name()).is_none()) {
                Some(skill) if stage != Stage::End => format!(
                    "ATENÇÃO — a skill {} da etapa {} não foi achada pela ponte: o ciclo não consegue guiar esta etapa. Avise o dono. {text}",
                    skill.name(),
                    stage.name()
                ),
                _ => text,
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

/// O terminal não é barrado antes: confere-se o resultado depois (`outcome`); os demais vão à guarda.
fn pre_tool_use(payload: &Value) -> Option<Value> {
    let tool = payload.get("tool_name")?.as_str()?;
    if payload.get("tool_input").is_some() && tool == "Bash" {
        return outcome::snapshot_before_command(payload);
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

/// Trata o gancho `event`; `SubagentStart`/`SubagentStop` só registram o subagente ativo da sessão,
/// e as demais chamadas de subagente não mudam nada.
pub fn handle(event: &str, payload: &Value) -> Option<Value> {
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
            .or_else(|| guard::failed_pr_guard(payload))
            .or_else(|| guard::failed_code_guard(payload).filter(|_| payload.get("agent_id").is_some()))
        {
            return Some(deny); // vale também para subagente
        }
    }
    if event == "PostToolUse" {
        note_graph_call(payload); // vale também para subagente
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
