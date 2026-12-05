//! Escrita pelo terminal, conferida pelo resultado: o `PreToolUse` de Bash guarda o estado dos arquivos
//! do projeto (código sujo e resultados da `docs/specs/`) e o `PostToolUse` compara. O texto do comando
//! só é lido (em `hooks`) para reconhecer a leitura de uma skill, nunca para decidir escrita.
use super::guard::{classify, Artifact, NO_SPEC};
use super::{exposure, gate};
use super::session::{self, Ctx};
use crate::base::state::Before;
use crate::base::bridge::block;
use crate::base::{bridge, git, state};
use super::stage::CycleSkill;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::Path;
use std::time::UNIX_EPOCH;

fn is_code(path: &str) -> bool {
    classify(Path::new(path)).0 == Artifact::Code
}

/// Impressão do estado de um arquivo: tamanho e mtime, e (só para código) o conteúdo.
fn stamp(root: &Path, path: &str) -> String {
    let full = root.join(path);
    let Ok(meta) = std::fs::metadata(&full) else { return "gone".to_string() };
    let mtime = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos());
    let content = if is_code(path) {
        let mut h = DefaultHasher::new();
        std::fs::read(&full).unwrap_or_default().hash(&mut h);
        h.finish()
    } else {
        0
    };
    format!("{}:{mtime}:{content:x}", meta.len())
}

/// Arquivos mudados segundo o Git (caminho -> código de estado e impressão).
fn dirty_files(root: &Path) -> BTreeMap<String, String> {
    git::status(root)
        .into_iter()
        .map(|c| {
            let print = format!("{}:{}", c.xy, stamp(root, &c.path));
            (c.path, print)
        })
        .collect()
}

/// Arquivo novo (não rastreado) só conta como código numa pasta onde o Git já rastreia algo;
/// pasta nova de build (`dist/`, `build/`) não conta. Arquivo rastreado sempre conta.
fn counts_as_code(root: &Path, path: &str, print: &str) -> bool {
    if !is_code(path) {
        return false;
    }
    !print.starts_with("??") || git::tracks_any_in(root, Path::new(path).parent().unwrap_or(Path::new("")))
}

/// Por que o código escrito por um comando é barrado.
enum Watch {
    /// A demanda da sessão está em etapa que não deixa a sessão principal escrever código.
    Stage,
    /// Falha fechado: o portão das camadas está fechado, ou há pedido de demanda sem spec reconhecida.
    Reason(String),
}

/// Depois do comando, a sessão é vigiada? Ela é se o portão das camadas está fechado, se fez um pedido de demanda sem spec
/// reconhecida, ou se está ligada a uma demanda ainda sem a entrega. Ela está ligada se ficou vinculada ou se criou a
/// `docs/specs/<demanda>/spec.md` naquele comando (então se vincula a ela). Turno de camada não é vigiado.
fn watch_of(ctx: &Ctx) -> Option<Watch> {
    if state::is_layer(&ctx.root, &ctx.session) {
        return None;
    }
    if let Some((_, g)) = gate::project_gate(&ctx.cwd) {
        return Some(Watch::Reason(g.text().trim_start_matches("Ciclo Matt — ").trim_end_matches('.').to_string()));
    }
    let (_, demand) = session::resolve(&ctx.cwd, Some(&ctx.session));
    if demand.is_none() {
        return state::interview_started(&ctx.root, &ctx.session).then(|| Watch::Reason(NO_SPEC.to_string()));
    }
    Some(Watch::Stage) // a sessão principal nunca escreve código, em nenhuma etapa
}

/// A sessão sem vínculo se liga à demanda cuja spec o comando criou (vínculo existente nunca troca).
fn bind_created_demand(ctx: &Ctx, before: &BTreeSet<String>) {
    let created = spec_results(&ctx.root).into_iter().find(|f| f.ends_with("/spec.md") && !before.contains(f));
    if let Some(slug) = created.as_deref().and_then(|f| f.split('/').nth(2)) {
        state::bind(&ctx.root, &ctx.session, slug);
    }
}

/// Os resultados de etapa que existem em `docs/specs/`: spec e tickets de cada demanda (caminhos relativos à raiz).
fn spec_results(root: &Path) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let Ok(rd) = std::fs::read_dir(root.join(crate::base::marks::SPECS_DIR)) else { return out };
    for e in rd.flatten() {
        let slug = e.file_name().to_string_lossy().to_string();
        if !crate::base::marks::is_demand_name(&slug) {
            continue;
        }
        if e.path().join("spec.md").is_file() {
            out.insert(format!("docs/specs/{slug}/spec.md"));
        }
        if let Ok(tickets) = std::fs::read_dir(e.path().join("issues")) {
            for t in tickets.flatten() {
                let name = t.file_name().to_string_lossy().to_string();
                if name.ends_with(".md") {
                    out.insert(format!("docs/specs/{slug}/issues/{name}"));
                }
            }
        }
    }
    out
}

/// O contexto do comando: o do subagente é próprio (chave da sessão com o `agent_id`) e usa a raiz do worktree dele.
fn command_ctx(payload: &Value) -> Option<(Ctx, bool)> {
    let mut ctx = Ctx::from_payload(payload)?;
    let agent = payload.get("agent_id").and_then(Value::as_str);
    if let Some(a) = agent {
        ctx.session = format!("{}#{a}", ctx.session);
        ctx.root = exposure::project_root(&ctx.cwd);
    }
    Some((ctx, agent.is_some()))
}

/// `PreToolUse` de Bash: guarda o estado de antes (código já sujo, se a sessão é vigiada, e os
/// resultados da `docs/specs/`), para comparar depois.
pub fn snapshot_before_command(payload: &Value) -> Option<Value> {
    let (ctx, _) = command_ctx(payload)?;
    // o código sujo é guardado em todo comando: a demanda pode nascer no meio dele
    state::set_before(&ctx.root, &ctx.session, Before { code: dirty_files(&ctx.root), specs: spec_results(&ctx.root), head: git::head(&ctx.root), branches: git::branch_tips(&ctx.root) });
    None
}

/// `PostToolUse` de Bash: confere o resultado contra o estado de antes. A exposição em `docs/` vale para qualquer sessão;
/// o código (só da sessão principal) bloqueia sozinho; só sem ele se confere `docs/specs/`.
pub fn verify_command_result(payload: &Value) -> Option<Value> {
    let (ctx, agent) = command_ctx(payload)?;
    let before = state::take_before(&ctx.root, &ctx.session)?;
    if agent {
        return exposure_written_by_command(&ctx, &before);
    }
    let result = code_written_by_command(&ctx, &before).or_else(|| specs_written_unread(&ctx, &before.specs));
    exposure_written_by_command(&ctx, &before).or(result)
}

/// Bloqueia se o comando escreveu em `docs/` algo que expõe caminho de máquina, dado pessoal ou segredo.
fn exposure_written_by_command(ctx: &Ctx, before: &Before) -> Option<Value> {
    let found: Vec<String> = dirty_files(&ctx.root)
        .into_iter()
        .filter(|(p, print)| before.code.get(p) != Some(print) && exposure::in_docs(Path::new(p)))
        .filter_map(|(p, _)| exposure::find_in_file(&ctx.root, &p).map(|kind| format!("{} Arquivo: {p}. Corrija-o.", exposure::denial(&kind))))
        .collect();
    (!found.is_empty()).then(|| block(found.join("\n")))
}

/// Problema de leitura: bloqueio (skill achada) ou aviso (skill não instalada).
enum Problem {
    Block(String),
    Warn(String),
}

fn unread(file: &str, skill: CycleSkill, cwd: &Path) -> Problem {
    match bridge::skill_path(cwd, skill.name()) {
        Some(path) => Problem::Block(format!(
            "Ciclo Matt — {file}: foi escrito sem ler o texto da skill {} em {}. Leia, confira o que escreveu contra a skill e corrija.",
            skill.name(),
            path.display()
        )),
        None => Problem::Warn(bridge::missing_skill_text(skill.name())),
    }
}

/// O problema de uma demanda: spec criada sem ler o `to-spec`, ou primeiro ticket sem spec ou sem ler o `to-tickets`.
fn problem_of(ctx: &Ctx, slug: &str, before: &BTreeSet<String>, now: &BTreeSet<String>) -> Option<Problem> {
    let spec = format!("docs/specs/{slug}/spec.md");
    let issues = format!("docs/specs/{slug}/issues/");
    if !before.contains(&spec) && now.contains(&spec) && !state::has_read(&ctx.root, &ctx.session, CycleSkill::ToSpec.name()) {
        return Some(unread(&spec, CycleSkill::ToSpec, &ctx.cwd));
    }
    if before.iter().any(|k| k.starts_with(&issues)) {
        return None;
    }
    let first = now.iter().find(|f| f.starts_with(&issues))?;
    if !now.contains(&spec) {
        return Some(Problem::Block(format!(
            "Ciclo Matt — {first}: a spec vem antes dos tickets: siga o to-spec e escreva {spec} primeiro."
        )));
    }
    (!state::has_read(&ctx.root, &ctx.session, CycleSkill::ToTickets.name())).then(|| unread(first, CycleSkill::ToTickets, &ctx.cwd))
}

/// Todas as demandas com problema, numa mensagem só: bloqueio se houver algum, senão o aviso.
fn specs_written_unread(ctx: &Ctx, before: &BTreeSet<String>) -> Option<Value> {
    let now = spec_results(&ctx.root);
    let slugs: BTreeSet<&str> = now.difference(before).filter_map(|f| f.split('/').nth(2)).collect();
    let (mut blocks, mut warns) = (Vec::new(), Vec::new());
    for slug in slugs {
        match problem_of(ctx, slug, before, &now) {
            Some(Problem::Block(t)) => blocks.push(t),
            Some(Problem::Warn(t)) => warns.push(t),
            None => {}
        }
    }
    if !blocks.is_empty() {
        return Some(block(blocks.join("\n")));
    }
    warns.dedup();
    (!warns.is_empty()).then(|| {
        json!({"hookSpecificOutput": {"hookEventName": "PostToolUse", "additionalContext": warns.join("\n")}})
    })
}

/// Bloqueia se o comando criou ou alterou arquivo de código.
fn code_written_by_command(ctx: &Ctx, before_state: &Before) -> Option<Value> {
    let before = &before_state.code;
    let root = &ctx.root;
    bind_created_demand(ctx, &before_state.specs);
    let Some(watch) = watch_of(ctx) else { return None };
    // remover arquivo não é escrever código: só contam os que existem depois do comando
    let now = git::head(root);
    // HEAD que só voltou para um ancestral do de antes (desfazer): os commits não contam
    let went_back = matches!((before_state.head.as_deref(), now.as_deref()), (Some(a), Some(b)) if a != b && git::is_ancestor(root, b, a));
    let committed: Vec<String> = if went_back { vec![] } else { git::changed_since(root, before_state.head.as_deref()) };
    let dirty: BTreeSet<String> = dirty_files(root)
        .into_iter()
        .filter(|(path, print)| before.get(path) != Some(print) && counts_as_code(root, path, print))
        .map(|(path, _)| path)
        .filter(|p| root.join(p).exists())
        .collect();
    let only_committed = dirty.is_empty();
    let changed: BTreeSet<String> = dirty
        .into_iter()
        .chain(committed.into_iter().filter(|p| is_code(p) && root.join(p).exists()))
        .collect();
    if changed.is_empty() {
        return commits_on_other_branches(ctx, before_state);
    }
    let files = changed.into_iter().collect::<Vec<_>>().join(", ");
    if only_committed {
        let undo = before_state
            .head
            .as_deref()
            .and_then(|h| git::short(root, h))
            .map(|h| format!(" Desfaça com `git reset --keep {h}` e delegue."))
            .unwrap_or_else(|| " Desfaça e delegue.".to_string());
        return Some(integration_block(&files, "", &undo));
    }
    Some(block(match watch {
        Watch::Stage => format!("Ciclo Matt — {files}: o código é dos implementadores, cada um no seu worktree, pelo implement-spec. Desfaça e delegue."),
        Watch::Reason(why) => format!("Ciclo Matt — {files}: {why}; o código é dos implementadores, cada um no seu worktree, pelo implement-spec. Desfaça e delegue."),
    }))
}

fn integration_block(files: &str, branch: &str, undo: &str) -> Value {
    block(format!(
        "Ciclo Matt — {files}: o código chegou por commit ou merge{branch}. Juntar branch (merge) ou commitar código na branch de integração é do merger e dos implementadores do implement-spec.{undo}"
    ))
}

/// Commits novos com código em outra branch local (outro worktree, `commit-tree` + `update-ref`, branch criada
/// e deixada). Com subagente da sessão em andamento não vale: ele commita em segundo plano.
fn commits_on_other_branches(ctx: &Ctx, before: &Before) -> Option<Value> {
    let root = &ctx.root;
    if state::has_subagents(root, &ctx.session) {
        return None;
    }
    let current = git::current_branch(root);
    let not: Vec<&str> = before.branches.values().chain(before.head.iter()).map(String::as_str).collect();
    for (name, tip) in git::branch_tips(root) {
        if before.branches.get(&name) == Some(&tip) || current.as_deref() == Some(name.as_str()) {
            continue;
        }
        let files: Vec<String> = git::files_of_new_commits(root, &tip, &not).into_iter().filter(|p| is_code(p)).collect();
        if files.is_empty() {
            continue;
        }
        let undo = match before.branches.get(&name).and_then(|old| git::short(root, old)) {
            Some(old) => format!(" Desfaça com `git update-ref refs/heads/{name} {old}` e delegue."),
            None => format!(" Desfaça com `git branch -D {name}` e delegue."),
        };
        return Some(integration_block(&files.join(", "), &format!(" na branch `{name}`"), &undo));
    }
    None
}
