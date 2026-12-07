//! Regras do `PreToolUse`: a sessão principal não pula etapa nem faz o trabalho de outro papel.
use super::gate;
use super::session::{self, Ctx};
use super::exposure;
use super::shell;
use super::stage::Stage;
use super::evidence;
use crate::base::{marks, state};
use serde_json::{json, Value};
use std::path::{Component, Path, PathBuf};

/// O que um caminho dentro da raiz do projeto é para o ciclo.
#[derive(PartialEq, Clone, Copy, Debug)]
pub enum Artifact {
    Spec,
    Ticket,
    Code,
    Free,
}

/// `cwd.join(file)` sem `.` e `..` (só lexical), para classificar o caminho que de fato é escrito.
pub(crate) fn resolve_path(cwd: &Path, file: &str) -> PathBuf {
    let mut out = PathBuf::new();
    for c in cwd.join(file).components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            c => out.push(c),
        }
    }
    out
}

/// Sob `docs/specs/<demanda>/<arquivo>`: devolve a demanda e o caminho dentro dela.
pub fn spec_target(root: &Path, cwd: &Path, file: &str) -> Option<(String, PathBuf)> {
    let path = resolve_path(cwd, file);
    let rel = path.strip_prefix(root).ok()?;
    let mut c = rel.components();
    if c.next()?.as_os_str() != "docs" || c.next()?.as_os_str() != "specs" {
        return None;
    }
    let slug = c.next()?.as_os_str().to_str()?.to_string();
    if !marks::is_demand_name(&slug) {
        return None; // só `NNN-slug` é demanda do contrato
    }
    let inner = c.as_path();
    if inner.as_os_str().is_empty() {
        return None; // precisa ser um arquivo dentro da demanda
    }
    Some((slug, inner.to_path_buf()))
}

fn parts(p: &Path) -> Vec<&str> {
    p.components().filter_map(|c| c.as_os_str().to_str()).collect()
}

/// Em `.agents/` (cópia canônica do `npx skills add`) e `.codex/` (configuração do Codex, espelho do Claude) o dado de
/// configuração (md, json, toml, yaml) não é código de demanda; script lá é. Lista fechada de propósito: são as pastas de
/// configuração de agente que as ferramentas do cinto escrevem, como `.claude/`. Limite aceito: um `hooks.json` ou
/// `config.toml` dali pode mandar rodar comando (como o `.claude/settings.json`), e isso não pede spec.
pub(crate) fn is_agent_tool_config(rel: &str) -> bool {
    (rel.starts_with(".agents/") || rel.starts_with(".codex/")) && [".md", ".json", ".toml", ".yaml", ".yml"].iter().any(|e| rel.ends_with(e))
}

/// Classifica `rel` (dentro da raiz). Para spec, ticket e PR devolve também a demanda.
pub(crate) fn classify(rel: &Path) -> (Artifact, Option<String>) {
    let p = parts(rel);
    if p.len() >= 2 && p[0] == ".claude" && p[1] == "worktrees" {
        return (Artifact::Code, None); // a sessão principal não escreve nos worktrees dos implementadores
    }
    if p.first() == Some(&".claude") || is_agent_tool_config(&rel.to_string_lossy()) || p.as_slice() == ["skills-lock.json"] {
        // configuração do projeto (settings, mapa da fábrica, agentes, skills importadas pelo `npx skills add` com a
        // trava `skills-lock.json` e a cópia canônica em `.agents/`): não é código de demanda
        return (Artifact::Free, None);
    }
    if p.len() >= 3 && p[0] == "docs" && p[1] == "specs" {
        if !marks::is_demand_name(p[2]) {
            return (Artifact::Free, None);
        }
        let art = match p.get(3..).unwrap_or(&[]) {
            ["spec.md"] => Artifact::Spec,
            ["issues", f] if f.ends_with(".md") => Artifact::Ticket,
            _ => return (Artifact::Free, None),
        };
        return (art, p.get(2).map(|s| s.to_string()));
    }
    let name = p.last().copied().unwrap_or("");
    let at_root = p.len() == 1;
    let free = p.first() == Some(&"docs")
        || (name.ends_with(".md") && p.windows(2).any(|w| w == ["docs", "adr"]))
        || matches!(name, "GLOSSARY.md" | "GLOSSARY-MAP.md")
        || (at_root && (name.ends_with(".md") || name.starts_with('.')));
    (if free { Artifact::Free } else { Artifact::Code }, None)
}

/// A regra de ordem das etapas: o passo certo, se escrever `art` na demanda `slug` pula uma etapa.
fn out_of_order(root: &Path, slug: &str, art: Artifact, file: &str) -> Option<String> {
    let demand = marks::demands(root).into_iter().find(|d| d.slug == slug);
    match art {
        Artifact::Ticket => demand.map_or(true, |d| !d.has_spec && !d.has_tickets()).then(|| {
            format!("Ciclo Matt — {file}: a spec vem antes dos tickets: siga o to-spec e escreva docs/specs/{slug}/spec.md primeiro.")
        }),
        _ => None,
    }
}

/// Por que a sessão principal não escreve código na etapa `stage`, se não escreve.
fn code_blocked(stage: Stage) -> Option<&'static str> {
    Some(match stage {
        Stage::Interview | Stage::Tickets => "código só depois da spec e dos tickets",
        Stage::Delivery => "o código é dos implementadores, cada um no seu worktree, pelo implement-spec",
        // a sessão principal nunca escreve código: correção e merge também são de subagentes
        Stage::Closing | Stage::End => "o código é dos implementadores e do merger (subagentes), nunca da sessão principal",
    })
}

/// O texto de quando a sessão pede código sem spec reconhecida.
pub const NO_SPEC: &str = "não há spec desta demanda em docs/specs/: faça a entrevista e escreva a spec pela skill to-spec antes de código";

/// O texto de escrita numa demanda já marcada como fracasso.
fn restart_text(file: &str, slug: &str, reason: &str) -> String {
    format!("Ciclo Matt — {file}: etapa pulada: a demanda {slug} é considerada fracasso ({reason}) — cancele com `fullchico cancel {slug}` e recomece limpo; o motor não a deixa avançar.")
}

enum Verdict {
    Deny(String),
    /// Manda para o prompt de permissão do dono (no modo auto o classificador não decide um "ask" de hook).
    Ask(String),
}

/// O `deny` do `PreToolUse` com o motivo.
pub(crate) fn deny_json(reason: String) -> Value {
    verdict_json(Verdict::Deny(reason))
}

fn verdict_json(v: Verdict) -> Value {
    match v {
        Verdict::Deny(reason) => json!({"hookSpecificOutput": {
            "hookEventName": "PreToolUse",
            "permissionDecision": "deny",
            "permissionDecisionReason": reason
        }}),
        Verdict::Ask(reason) => json!({"hookSpecificOutput": {
            "hookEventName": "PreToolUse",
            "permissionDecision": "ask",
            "permissionDecisionReason": reason
        }}),
    }
}

/// O que um comando do dono aprova e muda: o aceite do registro, os gates (`loop` do mapa), ou nenhum dos dois (`apply`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Scope {
    pub registry: bool,
    pub gates: bool,
}

impl Scope {
    fn merge(self, other: Scope) -> Scope {
        Scope { registry: self.registry || other.registry, gates: self.gates || other.gates }
    }
}

/// Prefixos que só repassam ao comando seguinte (`env`, `sudo`, `command`, `then`, `xargs`…): o programa de verdade vem depois.
const WRAPPERS: &[&str] = &["env", "sudo", "command", "exec", "nohup", "nice", "time", "builtin", "xargs", "npx", "bunx", "if", "then", "do", "else", "elif", "while", "until", "!", "{", "}"];
const SHELLS: &[&str] = &["sh", "bash", "zsh", "dash", "ksh"];

fn is_assignment(w: &str) -> bool {
    w.split_once('=').is_some_and(|(k, _)| !k.is_empty() && k.chars().enumerate().all(|(i, c)| c == '_' || c.is_alphabetic() || (i > 0 && c.is_ascii_digit())))
}

/// Os argumentos de cada chamada do `fullchico` no comando: o programa do segmento é o binário (palavra que termina em
/// `fullchico`) ou uma expansão (`$F`, `${F}`, `$(…)`), inclusive dentro de `sh -c '…'`, `eval` e `$(…)`. Texto entre aspas,
/// heredoc e comentário nunca é programa.
pub(crate) fn fullchico_calls(command: &str) -> Vec<Vec<String>> {
    let mut calls = vec![];
    collect_calls(command, 0, &mut calls);
    calls
}

fn collect_calls(command: &str, depth: usize, calls: &mut Vec<Vec<String>>) {
    if depth > 4 {
        return;
    }
    for words in crate::base::cmdline::commands(command) {
        let mut i = 0;
        while i < words.len() {
            let w = &words[i];
            let wrapper = !w.dynamic && WRAPPERS.contains(&w.text.as_str());
            if is_assignment(&w.text) && !w.dynamic || wrapper || (i > 0 && w.text.starts_with('-') && WRAPPERS.contains(&words[i - 1].text.as_str())) {
                i += 1;
            } else {
                break;
            }
        }
        let Some(program) = words.get(i) else { continue };
        let rest: Vec<String> = words[i + 1..].iter().map(|w| w.text.clone()).collect();
        let base = program.text.rsplit('/').next().unwrap_or("");
        if SHELLS.contains(&base) {
            if let Some(p) = rest.iter().position(|a| a.starts_with('-') && !a.starts_with("--") && a.contains('c')) {
                if let Some(script) = rest.get(p + 1) {
                    collect_calls(script, depth + 1, calls);
                }
            }
        } else if program.text == "eval" {
            collect_calls(&rest.join(" "), depth + 1, calls);
        } else if program.dynamic || program.text.ends_with("fullchico") {
            calls.push(rest);
        }
    }
}

/// O que o comando faz que só o dono decide, em qualquer forma de chamada (caminho completo, variável como `$F`, dentro de
/// `sh -c '…'`): o aceite (`registry --save`), o recomeço (`install --fresh --yes`), a materialização (`apply`) e os gates
/// (`loop add`, `loop remove`). `None` = nada disso; o texto de commit, `echo`, heredoc e comentário não contam.
pub(crate) fn owner_scope(command: &str) -> Option<Scope> {
    fullchico_calls(command).iter().filter_map(|args| call_scope(args)).reduce(Scope::merge)
}

fn call_scope(args: &[String]) -> Option<Scope> {
    let plain: Vec<&str> = args.iter().map(String::as_str).filter(|a| !a.starts_with('-')).collect();
    let has = |flag: &str| args.iter().any(|a| a == flag);
    match plain.first().copied()? {
        "apply" => Some(Scope::default()),
        "loop" if matches!(plain.get(1).copied(), Some("add" | "remove")) => Some(Scope { registry: false, gates: true }),
        "registry" if has("--save") => Some(Scope { registry: true, gates: false }),
        "install" if has("--fresh") && has("--yes") => Some(Scope { registry: true, gates: true }),
        _ => None,
    }
}

pub(crate) fn needs_owner(command: &str) -> bool {
    owner_scope(command).is_some()
}

/// `fullchico install|setup|analyze`: a instalação do projeto, que grava o primeiro registro de um projeto novo.
pub(crate) fn is_install(command: &str) -> bool {
    fullchico_calls(command).iter().any(|args| matches!(args.iter().find(|a| !a.starts_with('-')).map(String::as_str), Some("install" | "setup" | "analyze")))
}

/// O que fazer com a escrita de `file` (caminho dentro da raiz), se alguma regra se aplica.
fn check(ctx: &Ctx, file: &str, art: Artifact, slug: Option<String>) -> Option<Verdict> {
    match (art, slug) {
        (Artifact::Code, _) => {
            let (stage, demand) = session::resolve(&ctx.cwd, Some(&ctx.session));
            match demand {
                Some(slug) => {
                    if let Some(reason) = state::failure_of(&ctx.root, &slug) {
                        return Some(Verdict::Deny(restart_text(file, &slug, &reason)));
                    }
                    let why = code_blocked(stage)?;
                    Some(Verdict::Deny(format!("Ciclo Matt — {file}: {why}.")))
                }
                // falha fechado: pedido de demanda feito e nenhuma spec reconhecida (a sessão de camada é livre)
                None => {
                    if state::is_layer(&ctx.root, &ctx.session) || !state::interview_started(&ctx.root, &ctx.session) {
                        return None;
                    }
                    Some(Verdict::Deny(match session::pick(&ctx.root, Some(&ctx.session)) {
                        session::Pick::Candidates(names) => format!(
                            "Ciclo Matt — {file}: há mais de uma demanda em aberto ({}) e esta sessão não está ligada a nenhuma: escreva em docs/specs/<demanda>/ para ligá-la antes de código.",
                            names.join(", ")
                        ),
                        _ => format!("Ciclo Matt — {file}: {NO_SPEC}."),
                    }))
                }
            }
        }
        (Artifact::Free, _) | (_, None) => None,
        (art, Some(slug)) => {
            if let Some(reason) = state::failure_of(&ctx.root, &slug) {
                return Some(Verdict::Deny(restart_text(file, &slug, &reason)));
            }
            out_of_order(&ctx.root, &slug, art, file).map(Verdict::Deny)
        }
    }
}

/// Os arquivos que a ferramenta escreve (Write, Edit, MultiEdit, NotebookEdit).
pub(crate) fn written_files(tool: &str, input: &Value) -> Option<Vec<String>> {
    let key = match tool {
        "Write" | "Edit" | "MultiEdit" => "file_path",
        "NotebookEdit" => "notebook_path",
        _ => return None,
    };
    Some(vec![input.get(key)?.as_str()?.to_string()])
}

/// O portão das camadas barra a ação: com ele fechado, código não se escreve (nem a pergunta comum é barrada: só a escrita).
/// O turno de uma skill de camada passa; subagentes não chegam aqui.
fn gate_denial(cwd: &Path, session: &str, files: &[String]) -> Option<Verdict> {
    let (state_root, text) = match gate::project_gate(cwd) {
        Some((root, gate)) => (root, gate.text()),
        // projeto preparado, mas sem o Matt: falha fechado também
        None if gate::matt_missing() => (marks::state_root(cwd), gate::NO_MATT.to_string()),
        None => return None,
    };
    if state_root.as_deref().is_some_and(|r| state::is_layer(r, session)) {
        return None;
    }
    let root = exposure::project_root(cwd);
    files.iter().find_map(|f| {
        let abs = resolve_path(cwd, f);
        let rel = abs.strip_prefix(&root).ok()?;
        (classify(rel).0 == Artifact::Code).then(|| Verdict::Deny(text.replacen("Ciclo Matt — ", &format!("Ciclo Matt — {f}: "), 1)))
    })
}

/// O terminal da sessão principal que grava arquivo de código é negado ANTES de rodar, com a mesma regra do Write
/// (portão das camadas, pedido sem spec, demanda em qualquer etapa). Os destinos vêm de uma leitura simples do texto do comando
/// (best-effort, ver `shell`); na dúvida não nega, e a conferência do `PostToolUse` (`outcome`) continua valendo.
/// Sessão de camada e subagente (que não chega aqui) são livres.
pub fn bash_write_guard(payload: &Value) -> Option<Value> {
    if payload.get("tool_name")?.as_str()? != "Bash" || payload.get("agent_id").is_some() {
        return None;
    }
    let command = payload.get("tool_input")?.get("command")?.as_str()?;
    let cwd = PathBuf::from(payload.get("cwd")?.as_str()?);
    let session = payload.get("session_id").and_then(Value::as_str).filter(|s| !s.is_empty()).unwrap_or(session::ANONYMOUS);
    let ctx = Ctx::from_payload(payload)?;
    if state::is_layer(&ctx.root, session) {
        return None;
    }
    let root = exposure::project_root(&cwd);
    let files: Vec<String> = shell::written_paths(command, &cwd)
        .into_iter()
        .filter(|p| p.strip_prefix(&root).is_ok_and(|rel| classify(rel).0 == Artifact::Code))
        .map(|p| p.display().to_string())
        .collect();
    if let Some(v) = gate_denial(&cwd, session, &files) {
        return Some(verdict_json(v));
    }
    files.iter().find_map(|f| check(&ctx, f, Artifact::Code, None)).map(verdict_json)
}

/// A evidência (os dois `review-*.md` e o `<passo>.md` de cada passo do loop) vem de um subagente: a sessão principal não a escreve.
fn evidence_denial(ctx: &Ctx, files: &[String]) -> Option<Verdict> {
    let ids = evidence::ids(&ctx.root);
    files.iter().find_map(|f| {
        let (_, inner) = spec_target(&ctx.root, &ctx.cwd, f)?;
        let name = inner.to_str()?;
        let id = name.strip_suffix(".md")?;
        ids.iter().any(|i| i == id).then(|| {
            Verdict::Deny(format!("Ciclo Matt — {f}: a evidência vem de um subagente revisor/auditor; a sessão principal não escreve {name}."))
        })
    })
}

/// Passo do loop com `run.agent`: a evidência `<id>.md` só é escrita por subagente com esse `agent_type` (o `name:` do agente;
/// de plugin vem `plugin:nome`). Outro tipo, ou subagente sem tipo, é negado (a sessão principal é barrada por `evidence_denial`).
pub fn evidence_agent_guard(payload: &Value) -> Option<Value> {
    payload.get("agent_id")?;
    let files = written_files(payload.get("tool_name")?.as_str()?, payload.get("tool_input")?)?;
    let ctx = Ctx::from_payload(payload)?;
    let agent_type = payload.get("agent_type").and_then(Value::as_str);
    files.iter().find_map(|f| {
        let (_, inner) = spec_target(&ctx.root, &ctx.cwd, f)?;
        let name = inner.to_str()?;
        let agent = evidence::wrong_agent(&ctx.root, name.strip_suffix(".md")?, agent_type)?;
        Some(verdict_json(Verdict::Deny(format!(
            "Ciclo Matt — {f}: a evidência {name} é do agente `{agent}` (o `run.agent` do passo); só um subagente com `agent_type` `{agent}` a escreve (este é {}). Dispare o agente `{agent}`.",
            agent_type.map_or("sem tipo".to_string(), |t| format!("`{t}`"))
        ))))
    })
}

pub fn pre_tool_use(payload: &Value) -> Option<Value> {
    let input = payload.get("tool_input")?;
    let tool = payload.get("tool_name")?.as_str()?;
    let files = written_files(tool, input)?;
    let cwd = PathBuf::from(payload.get("cwd")?.as_str()?);
    let session = payload.get("session_id").and_then(Value::as_str).filter(|s| !s.is_empty()).unwrap_or(session::ANONYMOUS);
    if let Some(v) = gate_denial(&cwd, session, &files) {
        return Some(verdict_json(v));
    }
    let ctx = Ctx::from_payload(payload)?;
    if payload.get("agent_id").is_none() {
        if let Some(v) = evidence_denial(&ctx, &files) {
            return Some(verdict_json(v));
        }
    }
    files
        .iter()
        .find_map(|f| {
            let abs = resolve_path(&ctx.cwd, f);
            let (art, slug) = classify(abs.strip_prefix(&ctx.root).ok()?);
            // só o ticket novo: mudar o `Status:` de um ticket que já existe (na entrega) segue livre
            let gate = (art == Artifact::Ticket && !abs.exists()).then(|| slug.as_deref().and_then(|s| ticket_before_spec_gate(&ctx.root, f, s))).flatten();
            gate.or_else(|| check(&ctx, f, art, slug)).or_else(|| ticket_without_status(tool, input, f, art))
        })
        .map(verdict_json)
}

/// Os gates de início (`spec`) julgam a spec antes dos tickets: com a evidência deles faltando, o ticket novo é negado.
/// shortcut: só as ferramentas de escrita; ticket criado pelo terminal passa (o terminal só é conferido para código).
fn ticket_before_spec_gate(root: &Path, file: &str, slug: &str) -> Option<Verdict> {
    let gaps = super::stage::spec_gate_gaps(root, slug);
    (!gaps.is_empty()).then(|| {
        Verdict::Deny(format!("Ciclo Matt — {file}: os tickets vêm depois do gate de início; falta: {}.", gaps.join("; ")))
    })
}

/// O artefato do `to-tickets` é o ticket com a linha `Status:`: o ticket gravado inteiro sem ela é negado.
fn ticket_without_status(tool: &str, input: &Value, file: &str, art: Artifact) -> Option<Verdict> {
    let content = input.get("content").and_then(Value::as_str).filter(|_| tool == "Write" && art == Artifact::Ticket)?;
    marks::parse_status(content).is_none().then(|| {
        Verdict::Deny(format!("Ciclo Matt — {file}: o ticket do to-tickets leva a linha `Status:` (ex.: `Status: ready-for-agent`); escreva-a no arquivo."))
    })
}

/// A demanda da sessão (qualquer sessão, inclusive subagente) em fracasso: o motivo e o texto.
fn failed_text_of(payload: &Value) -> Option<String> {
    let ctx = Ctx::from_payload(payload)?;
    let slug = session::demand_of(&ctx.root, Some(&ctx.session))?.slug;
    let reason = state::failure_of(&ctx.root, &slug)?;
    Some(format!("a demanda {slug} é considerada fracasso ({reason}): cancele com `fullchico cancel {slug}` e recomece limpo; o motor não a deixa avançar"))
}

/// Subagente em demanda marcada como fracasso: não escreve código.
pub fn failed_code_guard(payload: &Value) -> Option<Value> {
    let input = payload.get("tool_input")?;
    let tool = payload.get("tool_name")?.as_str()?;
    let file = written_files(tool, input)?.remove(0);
    let cwd = PathBuf::from(payload.get("cwd")?.as_str()?);
    let abs = resolve_path(&cwd, &file);
    let rel = abs.strip_prefix(exposure::project_root(&cwd)).ok()?;
    if classify(rel).0 != Artifact::Code {
        return None;
    }
    let why = failed_text_of(payload)?;
    Some(verdict_json(Verdict::Deny(format!("Ciclo Matt — {file}: {why}."))))
}

/// `gh pr create` e `gh pr merge` não rodam com a demanda da sessão em fracasso (qualquer sessão).
pub fn failed_pr_guard(payload: &Value) -> Option<Value> {
    if payload.get("tool_name")?.as_str()? != "Bash" {
        return None;
    }
    let command = payload.get("tool_input")?.get("command")?.as_str()?;
    let words: Vec<&str> = command.split(|c: char| c.is_whitespace() || ";&|()".contains(c)).filter(|w| !w.is_empty()).collect();
    if !words.windows(3).any(|w| w[0] == "gh" && w[1] == "pr" && matches!(w[2], "create" | "merge")) {
        return None;
    }
    let why = failed_text_of(payload)?;
    Some(verdict_json(Verdict::Deny(format!("Ciclo Matt — {why}; não se abre nem se junta PR."))))
}

/// O guardrail de exposição: nada que identifique a máquina, pessoa ou segredo entra em `docs/`. Vale para qualquer sessão,
/// inclusive subagente. O terminal é conferido depois (`outcome`).
pub fn exposure_guard(payload: &Value) -> Option<Value> {
    let input = payload.get("tool_input")?;
    let tool = payload.get("tool_name")?.as_str()?;
    let file = written_files(tool, input)?.remove(0);
    let cwd = PathBuf::from(payload.get("cwd")?.as_str()?);
    let root = exposure::project_root(&cwd);
    let abs = resolve_path(&cwd, &file);
    if !exposure::in_docs(abs.strip_prefix(&root).ok()?) {
        return None;
    }
    let kind = exposure::find(&exposure::final_text(tool, input, &abs)?, &root)?;
    Some(verdict_json(Verdict::Deny(exposure::denial(&kind))))
}

/// Rede do `PostToolUse`: depois de escrever em `docs/`, o arquivo do disco é varrido de novo (qualquer sessão).
pub fn exposure_net(payload: &Value) -> Option<Value> {
    let input = payload.get("tool_input")?;
    let tool = payload.get("tool_name")?.as_str()?;
    let file = written_files(tool, input)?.remove(0);
    let cwd = PathBuf::from(payload.get("cwd")?.as_str()?);
    let root = exposure::project_root(&cwd);
    let abs = resolve_path(&cwd, &file);
    let rel = abs.strip_prefix(&root).ok()?;
    if !exposure::in_docs(rel) {
        return None;
    }
    let kind = exposure::find_in_file(&root, rel.to_str()?)?;
    Some(crate::base::bridge::block(format!("{} Arquivo: {}. Corrija-o.", exposure::denial(&kind), rel.display())))
}

/// O caminho aponta para `<git-common-dir>/fullchico/registry.json` (o aceite do dono)?
fn is_registry_path(cwd: &Path, file: &str) -> bool {
    let p = resolve_path(cwd, file);
    let parts = parts(&p);
    parts.ends_with(&["fullchico", "registry.json"])
}

/// O caminho aponta para `<git-common-dir>/fullchico/approved.json` (o último estado aprovado)?
fn is_approved_path(cwd: &Path, file: &str) -> bool {
    parts(&resolve_path(cwd, file)).ends_with(&["fullchico", "approved.json"])
}

/// Antes das camadas (flow, scan, registry), fora de uma skill de camada, não se pergunta nada ao dono: produto, escopo e
/// stack são da entrevista do Matt na demanda, depois das camadas. Só a sessão principal pergunta (subagente não chega aqui).
pub fn early_question_guard(payload: &Value) -> Option<Value> {
    if payload.get("tool_name")?.as_str()? != "AskUserQuestion" {
        return None;
    }
    let cwd = PathBuf::from(payload.get("cwd")?.as_str()?);
    let (root, gate) = crate::cycle::gate::project_gate(&cwd)?;
    let session = payload.get("session_id").and_then(Value::as_str).unwrap_or(session::ANONYMOUS);
    if root.is_some_and(|r| state::is_layer(&r, session)) {
        return None;
    }
    Some(verdict_json(Verdict::Deny(gate.text())))
}

/// Comando de terminal que só lê o arquivo de aceite (nenhum redirecionamento) passa; o que cita o arquivo de outra forma é escrita.
fn command_touches_registry(command: &str) -> bool {
    if !command.contains("fullchico/registry.json") {
        return false;
    }
    let first = command.split_whitespace().next().unwrap_or("");
    let reads = matches!(first, "cat" | "head" | "tail" | "jq" | "grep" | "ls" | "wc" | "less" | "stat");
    !(reads && !command.contains(['>', '|', ';', '&', '`', '$']))
}

/// O caminho é o `.claude/fullchico-map.json` (o mapa, onde ficam os gates)?
fn is_map_path(cwd: &Path, file: &str) -> bool {
    resolve_path(cwd, file).ends_with(crate::config::FILE)
}

/// O hash da chave `loop` de um texto de mapa: `Some(None)` = sem `loop`; `None` = não é um mapa legível.
fn loop_hash_of(text: &str) -> Option<Option<String>> {
    let doc: Value = serde_json::from_str(text).ok()?;
    Some(doc.as_object()?.get("loop").map(crate::base::json::canonical_hash))
}

/// O texto do mapa depois da escrita da ferramenta (`None` = não dá para saber: a edição não se aplicaria).
fn text_after(tool: &str, input: &Value, current: &str) -> Option<String> {
    fn apply(text: &str, edit: &Value) -> Option<String> {
        let (old, new) = (edit.get("old_string")?.as_str()?, edit.get("new_string")?.as_str()?);
        let all = edit.get("replace_all").and_then(Value::as_bool).unwrap_or(false);
        text.contains(old).then(|| if all { text.replace(old, new) } else { text.replacen(old, new, 1) })
    }
    match tool {
        "Write" => input.get("content")?.as_str().map(str::to_string),
        "Edit" => apply(current, input),
        "MultiEdit" => input.get("edits")?.as_array()?.iter().try_fold(current.to_string(), |t, e| apply(&t, e)),
        _ => None,
    }
}

/// A escrita no mapa muda a chave `loop` (os gates)? Só `fullchico loop add|remove`, com o "sim" do dono, a muda; as outras
/// chaves do mapa (agentes, ganchos, guardrails, MCP) seguem livres para a skill do registro.
fn map_loop_change(cwd: &Path, tool: &str, input: &Value) -> bool {
    let Some(file) = input.get("file_path").and_then(Value::as_str).filter(|f| is_map_path(cwd, f)) else { return false };
    let current = std::fs::read_to_string(resolve_path(cwd, file)).ok();
    let before = match &current {
        None => Some(None), // o mapa não existe: não há `loop`
        Some(text) => loop_hash_of(text),
    };
    let Some(before) = before else { return false }; // mapa ilegível hoje: a escrita pode ser o conserto
    let Some(after) = text_after(tool, input, current.as_deref().unwrap_or("")) else { return false };
    match loop_hash_of(&after) {
        Some(hash) => hash != before,
        None => before.is_some(), // deixaria o mapa ilegível: some o `loop`
    }
}

/// O aceite do dono só nasce do `fullchico registry --save` e os gates (`loop` do mapa) só mudam por `fullchico loop add|remove`
/// (que passam pelo prompt de permissão): escrita direta no arquivo por Write/Edit/MultiEdit/NotebookEdit é barrada, inclusive em
/// subagente, e o terminal que cita o aceite por forma reconhecida é negado antes de rodar. Vale em qualquer projeto, sem depender
/// de demanda. O que o texto do comando esconde é conferido depois (`approved`, `outcome`): nenhum arquivo local é à prova de um
/// agente com terminal; a garantia real é o prompt do dono.
pub fn registry_guard(payload: &Value) -> Option<Value> {
    let input = payload.get("tool_input")?;
    let cwd = PathBuf::from(payload.get("cwd")?.as_str()?);
    let tool = payload.get("tool_name")?.as_str()?;
    let command = input.get("command").and_then(Value::as_str).filter(|_| tool == "Bash");
    if command.is_some_and(|c| needs_owner(c) && !command_touches_registry(c)) {
        return Some(verdict_json(Verdict::Ask(
            "Aceite do dono: este comando grava uma decisão que só o dono dá (registro, materialização, gates do loop ou recomeço do projeto); aprove só se você respondeu essas perguntas.".into(),
        )));
    }
    let file = match tool {
        "Write" | "Edit" | "MultiEdit" => input.get("file_path").and_then(Value::as_str),
        "NotebookEdit" => input.get("notebook_path").and_then(Value::as_str),
        _ => None,
    };
    if file.is_some_and(|f| is_approved_path(&cwd, f)) {
        return Some(verdict_json(Verdict::Deny(
            "Ciclo Matt — o estado aprovado (fullchico/approved.json) é o que o motor confere em todo gancho e só ele o grava: não se escreve direto. O que o dono aprova muda por `fullchico registry --save` e `fullchico loop add|remove`, depois do \"sim\" dele no prompt de permissão.".into(),
        )));
    }
    let hit = match tool {
        "Write" | "Edit" | "MultiEdit" => is_registry_path(&cwd, input.get("file_path")?.as_str()?),
        "NotebookEdit" => is_registry_path(&cwd, input.get("notebook_path")?.as_str()?),
        "Bash" => command.is_some_and(command_touches_registry),
        _ => false,
    };
    if hit {
        return Some(verdict_json(Verdict::Deny(
            "Ciclo Matt — o arquivo de aceite do registro (fullchico/registry.json) não se escreve direto: o aceite do dono só vale pelo comando `fullchico registry --save`, depois do \"sim\" dele no prompt de permissão.".into(),
        )));
    }
    map_loop_change(&cwd, tool, input).then(|| {
        verdict_json(Verdict::Deny(
            "Ciclo Matt — o `loop` do mapa (.claude/fullchico-map.json) são os gates do projeto: só muda por `fullchico loop add|remove`, depois do \"sim\" do dono no prompt de permissão. As outras chaves do mapa (agents, hooks, guardrails, mcp) seguem livres para editar.".into(),
        ))
    })
}
