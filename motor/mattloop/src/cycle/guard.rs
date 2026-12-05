//! Regras do `PreToolUse`: a sessão principal não pula etapa nem faz o trabalho de outro papel.
use super::gate;
use super::session::{self, Ctx};
use super::exposure;
use super::stage::{CycleSkill, Stage};
use crate::base::{bridge, marks, state};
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
fn resolve_path(cwd: &Path, file: &str) -> PathBuf {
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

/// Classifica `rel` (dentro da raiz). Para spec, ticket e PR devolve também a demanda.
pub(crate) fn classify(rel: &Path) -> (Artifact, Option<String>) {
    let p = parts(rel);
    if p.len() >= 2 && p[0] == ".claude" && p[1] == "worktrees" {
        return (Artifact::Code, None); // a sessão principal não escreve nos worktrees dos implementadores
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

/// A skill que a sessão precisa ter lido antes de escrever o artefato da etapa.
fn required_skill(root: &Path, slug: &str, art: Artifact) -> Option<CycleSkill> {
    match art {
        Artifact::Spec => Some(CycleSkill::ToSpec),
        // só a criação dos tickets; com ticket existente é edição de Status
        Artifact::Ticket => {
            let has = marks::demands(root).iter().any(|d| d.slug == slug && d.has_tickets());
            (!has).then_some(CycleSkill::ToTickets)
        }
        _ => None,
    }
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
        Stage::Execution => "o código é dos implementadores, cada um no seu worktree, pelo implement-spec",
        // a sessão principal nunca escreve código: correção e merge também são de subagentes
        Stage::Delivery | Stage::Closing | Stage::End => "o código é dos implementadores e do merger (subagentes), nunca da sessão principal",
    })
}

/// O texto de quando a sessão pede código sem spec reconhecida.
pub const NO_SPEC: &str = "não há spec desta demanda em docs/specs/: faça a entrevista e escreva a spec pela skill to-spec antes de código";

/// O texto de escrita numa demanda já marcada como fracasso.
fn restart_text(file: &str, slug: &str, reason: &str) -> String {
    format!("Ciclo Matt — {file}: etapa pulada: a demanda {slug} é considerada fracasso ({reason}) — cancele e recomece limpo; o motor não a deixa avançar.")
}

enum Verdict {
    Deny(String),
    Warn(String),
}

fn verdict_json(v: Verdict) -> Value {
    match v {
        Verdict::Deny(reason) => json!({"hookSpecificOutput": {
            "hookEventName": "PreToolUse",
            "permissionDecision": "deny",
            "permissionDecisionReason": reason
        }}),
        Verdict::Warn(text) => json!({"hookSpecificOutput": {
            "hookEventName": "PreToolUse",
            "additionalContext": text
        }}),
    }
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
            if let Some(reason) = out_of_order(&ctx.root, &slug, art, file) {
                return Some(Verdict::Deny(reason));
            }
            let skill = required_skill(&ctx.root, &slug, art)?;
            if state::has_read(&ctx.root, &ctx.session, skill.name()) {
                return None;
            }
            Some(match bridge::skill_path(&ctx.cwd, skill.name()) {
                Some(path) => Verdict::Deny(format!(
                    "Ciclo Matt — antes de escrever {file}, leia o texto da skill {} em {} e siga à risca.",
                    skill.name(),
                    path.display()
                )),
                None => Verdict::Warn(bridge::missing_skill_text(skill.name())),
            })
        }
    }
}

/// Os arquivos que a ferramenta escreve (Write, Edit, MultiEdit, NotebookEdit).
fn written_files(tool: &str, input: &Value) -> Option<Vec<String>> {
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
    let (state_root, gate) = gate::project_gate(cwd)?;
    if state_root.as_deref().is_some_and(|r| state::is_layer(r, session)) {
        return None;
    }
    let root = exposure::project_root(cwd);
    files.iter().find_map(|f| {
        let abs = resolve_path(cwd, f);
        let rel = abs.strip_prefix(&root).ok()?;
        (classify(rel).0 == Artifact::Code).then(|| Verdict::Deny(gate.text().replacen("Ciclo Matt — ", &format!("Ciclo Matt — {f}: "), 1)))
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
    files
        .iter()
        .find_map(|f| {
            let abs = resolve_path(&ctx.cwd, f);
            let (art, slug) = classify(abs.strip_prefix(&ctx.root).ok()?);
            check(&ctx, f, art, slug).or_else(|| ticket_without_status(tool, input, f, art))
        })
        .map(verdict_json)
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
    Some(format!("a demanda {slug} é considerada fracasso ({reason}): cancele e recomece limpo; o motor não a deixa avançar"))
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

/// O caminho aponta para `<git-common-dir>/mattloop/registry.json` (o aceite do dono)?
fn is_registry_path(cwd: &Path, file: &str) -> bool {
    let p = resolve_path(cwd, file);
    let parts = parts(&p);
    parts.ends_with(&["mattloop", "registry.json"])
}

/// Comando de terminal que só lê o arquivo de aceite (nenhum redirecionamento) passa.
fn command_touches_registry(command: &str) -> bool {
    if !command.contains("mattloop/registry.json") {
        return false;
    }
    let first = command.split_whitespace().next().unwrap_or("");
    let reads = matches!(first, "cat" | "head" | "tail" | "jq" | "grep" | "ls" | "wc" | "less" | "stat");
    !(reads && !command.contains(['>', '|', ';', '&', '`', '$']))
}

/// O aceite do dono só nasce do `mattloop registry --save` (que passa pelo prompt de permissão): escrita direta no
/// arquivo por Write/Edit/Bash é barrada, inclusive em subagente. Vale em qualquer projeto, sem depender de demanda.
pub fn registry_guard(payload: &Value) -> Option<Value> {
    let input = payload.get("tool_input")?;
    let cwd = PathBuf::from(payload.get("cwd")?.as_str()?);
    let hit = match payload.get("tool_name")?.as_str()? {
        "Write" | "Edit" | "MultiEdit" => is_registry_path(&cwd, input.get("file_path")?.as_str()?),
        "NotebookEdit" => is_registry_path(&cwd, input.get("notebook_path")?.as_str()?),
        "Bash" => command_touches_registry(input.get("command")?.as_str()?),
        _ => false,
    };
    hit.then(|| {
        verdict_json(Verdict::Deny(
            "Ciclo Matt — o arquivo de aceite do registro (mattloop/registry.json) não se escreve direto: o aceite do dono só vale pelo comando `mattloop registry --save`, depois do \"sim\" dele no prompt de permissão.".into(),
        ))
    })
}
