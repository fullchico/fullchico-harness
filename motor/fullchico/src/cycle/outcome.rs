//! Escrita pelo terminal, conferida pelo resultado: o `PreToolUse` de Bash guarda o estado dos arquivos
//! do projeto (código sujo, resultados da `docs/specs/` e a evidência) e o `PostToolUse` compara. O texto do comando nunca decide escrita.
use super::guard::{classify, Artifact, NO_SPEC};
use super::{exposure, gate};
use super::session::{self, Ctx};
use crate::base::state::{AcceptPrint, Before};
use crate::base::bridge::block;
use crate::base::{git, state};
use super::evidence;
use serde_json::Value;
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
    if gate::matt_missing() {
        return Some(Watch::Reason(gate::NO_MATT.trim_start_matches("Ciclo Matt — ").trim_end_matches('.').to_string()));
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
    let evidence = evidence_prints(&ctx.root);
    prune_step_writes(&ctx.root, &evidence);
    state::set_before(&ctx.root, &ctx.session, Before { code: dirty_files(&ctx.root), specs: spec_results(&ctx.root), head: git::head(&ctx.root), branches: git::branch_tips(&ctx.root), evidence, evidence_text: evidence_texts(&ctx.root), accept: Some(AcceptPrint { bytes: accept_bytes(&ctx.root) }), approved: super::approved::root_of(payload).map(|r| super::approved::photo(&r)) });
    None
}

/// `PostToolUse` de Bash: confere o resultado contra o estado de antes. A exposição em `docs/` vale para qualquer sessão;
/// o código (só da sessão principal) bloqueia sozinho; só sem ele se confere `docs/specs/`.
pub fn verify_command_result(payload: &Value) -> Option<Value> {
    let (ctx, agent) = command_ctx(payload)?;
    let before = state::take_before(&ctx.root, &ctx.session)?;
    let command = payload["tool_input"]["command"].as_str().unwrap_or_default();
    let forged = accept_written_by_command(&ctx, &before, command);
    if agent {
        let wrong = evidence_by_wrong_agent(&ctx, &before, payload.get("agent_type").and_then(Value::as_str));
        return join_blocks(forged, join_blocks(exposure_written_by_command(&ctx, &before), wrong));
    }
    let order = tickets_before_spec(&ctx, &before);
    let code = code_written_by_command(&ctx, &before);
    let rest = exposure_written_by_command(&ctx, &before).or_else(|| evidence_written_by_command(&ctx, &before)).or(code);
    join_blocks(forged, join_blocks(order, rest))
}

/// Dois bloqueios do mesmo comando viram um só (os motivos um depois do outro).
fn join_blocks(a: Option<Value>, b: Option<Value>) -> Option<Value> {
    match (a, b) {
        (Some(a), Some(b)) => Some(block(format!("{}\n{}", a["reason"].as_str().unwrap_or_default(), b["reason"].as_str().unwrap_or_default()))),
        (a, b) => a.or(b),
    }
}

/// O aceite do dono como está agora no disco (`None` = não existe ou fora de um repositório Git).
fn accept_bytes(root: &Path) -> Option<Vec<u8>> {
    crate::layers::contract::path(root, crate::layers::contract::ACCEPT_FILE).and_then(|p| std::fs::read(p).ok())
}

/// O aceite do dono só muda por um comando de aceite (`guard::needs_owner`, que o dono aprova no prompt). Qualquer outro comando
/// (redirecionamento, `cd` e escrita, script, `rm`) que o tenha mudado é desfeito (restaura o conteúdo, ou apaga o que não existia) e bloqueado.
fn accept_written_by_command(ctx: &Ctx, before: &Before, command: &str) -> Option<Value> {
    let saved = &before.accept.as_ref()?.bytes;
    if super::guard::needs_owner(command) || super::guard::is_install(command) || accept_bytes(&ctx.root) == *saved {
        return None;
    }
    let path = crate::layers::contract::path(&ctx.root, crate::layers::contract::ACCEPT_FILE)?;
    let restored = match saved {
        Some(bytes) => std::fs::write(&path, bytes),
        None => std::fs::remove_file(&path),
    };
    let undo = if restored.is_ok() { "Desfiz a escrita" } else { "Não consegui desfazer a escrita (restaure o arquivo do dono)" };
    Some(block(format!(
        "Ciclo Matt — o aceite do registro (fullchico/registry.json) foi alterado pelo terminal. {undo}: o aceite só nasce do `fullchico registry --save` aprovado pelo dono no prompt de permissão."
    )))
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

/// Impressão (conteúdo) dos arquivos de evidência de cada demanda: caminho relativo -> hash. O arquivo novo aparece; o alterado muda.
fn evidence_prints(root: &Path) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let ids = evidence::ids(root);
    let Ok(rd) = std::fs::read_dir(root.join(crate::base::marks::SPECS_DIR)) else { return out };
    for e in rd.flatten() {
        let slug = e.file_name().to_string_lossy().to_string();
        if !crate::base::marks::is_demand_name(&slug) {
            continue;
        }
        for id in &ids {
            if let Ok(bytes) = std::fs::read(e.path().join(format!("{id}.md"))) {
                let mut h = DefaultHasher::new();
                bytes.hash(&mut h);
                out.insert(format!("docs/specs/{slug}/{id}.md"), format!("{:x}", h.finish()));
            }
        }
    }
    out
}

/// O texto (UTF-8) dos arquivos de evidência de cada demanda, para desfazer a escrita do agente errado.
fn evidence_texts(root: &Path) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for p in evidence_prints(root).into_keys() {
        if let Ok(t) = std::fs::read_to_string(root.join(&p)) {
            out.insert(p, t);
        }
    }
    out
}

/// Impressão de um conteúdo (o mesmo hash de `evidence_prints`).
pub(crate) fn print_of(bytes: &[u8]) -> String {
    let mut h = DefaultHasher::new();
    bytes.hash(&mut h);
    format!("{:x}", h.finish())
}

/// Onde fica o que o agente certo gravou pela ferramenta de escrita: caminho canônico -> impressão (no diretório Git comum,
/// o mesmo para todos os worktrees). Sem trava entre leitura e gravação: dois agentes certos ao mesmo tempo podem perder uma
/// entrada, e aí a escrita perdida volta a ser desfeita (falha fechada).
fn step_writes_file(root: &Path) -> Option<std::path::PathBuf> {
    git::common_dir(root).map(|d| d.join("fullchico").join("evidence-writes.json"))
}

/// A chave de um arquivo de evidência: o caminho canônico (`/var` e `/private/var`, worktree e checkout batem igual).
fn step_write_key(root: &Path, rel: &str) -> String {
    let abs = root.join(rel);
    std::fs::canonicalize(&abs).unwrap_or(abs).display().to_string()
}

fn read_step_writes(root: &Path) -> (Option<std::path::PathBuf>, Value) {
    let file = step_writes_file(root);
    let doc = file.as_deref().map(crate::base::json::read_json).filter(Value::is_object).unwrap_or_else(|| serde_json::json!({}));
    (file, doc)
}

/// `PostToolUse` de `Write`/`Edit`/`MultiEdit` de subagente: se o arquivo é a evidência de um passo com `run.agent` e quem
/// escreveu é esse agente (a guarda do `PreToolUse` já barrou os outros), guarda a impressão. No `Write` vale o conteúdo que o
/// agente mandou, e só se o disco ainda é ele (escrita de outro no meio não é registrada); no `Edit` não há o texto inteiro,
/// vale o disco (limite: escrita de outro entre o `Edit` e este gancho entra junto). A conferência do comando de terminal de
/// outro subagente que rodava ao mesmo tempo não atribui essa escrita a ele.
pub fn note_step_agent_write(payload: &Value) {
    if payload.get("agent_id").is_none() {
        return;
    }
    let (Some(tool), Some(input), Some(ctx)) = (payload.get("tool_name").and_then(Value::as_str), payload.get("tool_input"), Ctx::from_payload(payload)) else { return };
    let Some(files) = super::guard::written_files(tool, input) else { return };
    let agent_type = payload.get("agent_type").and_then(Value::as_str);
    for f in files {
        let abs = super::guard::resolve_path(&ctx.cwd, &f);
        let root = exposure::project_root(abs.parent().unwrap_or(&abs));
        let Some((slug, inner)) = super::guard::spec_target(&root, &ctx.cwd, &f) else { continue };
        let Some(id) = inner.to_str().and_then(|n| n.strip_suffix(".md")) else { continue };
        let has_agent = super::stage::steps(&root).into_iter().any(|s| s.id == id && s.agent.is_some());
        if !has_agent || evidence::wrong_agent(&root, id, agent_type).is_some() {
            continue;
        }
        let Ok(disk) = std::fs::read(&abs) else { continue };
        let disk = print_of(&disk);
        if tool == "Write" && input.get("content").and_then(Value::as_str).map(|c| print_of(c.as_bytes())) != Some(disk.clone()) {
            continue; // o disco já não é o que o agente escreveu
        }
        let (Some(file), mut doc) = read_step_writes(&root) else { continue };
        doc[step_write_key(&root, &format!("docs/specs/{slug}/{id}.md"))] = Value::String(disk);
        let _ = crate::base::json::write_atomic(&file, &doc);
    }
}

/// Antes de um comando de terminal, o registro que o disco já não segue é apagado: um conteúdo antigo do agente certo não
/// vale como passe para quem o restaurar depois (`git checkout`, `cp`).
fn prune_step_writes(root: &Path, prints: &BTreeMap<String, String>) {
    let (Some(file), doc) = read_step_writes(root) else { return };
    let Some(map) = doc.as_object() else { return };
    let current: BTreeMap<String, &String> = prints.iter().map(|(p, h)| (step_write_key(root, p), h)).collect();
    let kept: serde_json::Map<String, Value> = map.iter().filter(|(k, v)| !current.contains_key(*k) || current.get(*k).map(|h| h.as_str()) == v.as_str()).map(|(k, v)| (k.clone(), v.clone())).collect();
    if kept.len() != map.len() {
        let _ = crate::base::json::write_atomic(&file, &Value::Object(kept));
    }
}

/// O arquivo de evidência está como o agente certo o gravou pela ferramenta de escrita?
fn written_by_step_agent(root: &Path, rel: &str, print: Option<&String>) -> bool {
    let (_, doc) = read_step_writes(root);
    print.is_some() && doc.get(step_write_key(root, rel)).and_then(Value::as_str) == print.map(String::as_str)
}

/// Subagente de outro tipo que criou, alterou ou apagou a evidência de um passo com `run.agent`: desfaz (restaura o texto de
/// antes, ou apaga o que não existia) e bloqueia. O que o agente certo gravou pela ferramenta de escrita no meio do comando
/// (subagentes em paralelo) fica: o disco igual à gravação dele não é escrita deste comando.
fn evidence_by_wrong_agent(ctx: &Ctx, before: &Before, agent_type: Option<&str>) -> Option<Value> {
    let now = evidence_prints(&ctx.root);
    let changed: BTreeSet<&String> = now.iter().filter(|(p, h)| before.evidence.get(*p) != Some(h)).map(|(p, _)| p).chain(before.evidence.keys().filter(|p| !now.contains_key(*p))).collect();
    let mut msgs = vec![];
    for p in changed {
        if written_by_step_agent(&ctx.root, p, now.get(p)) {
            continue;
        }
        let id = Path::new(p).file_stem().and_then(|s| s.to_str()).unwrap_or_default();
        let Some(agent) = evidence::wrong_agent(&ctx.root, id, agent_type) else { continue };
        let _ = match before.evidence_text.get(p) {
            Some(text) => std::fs::write(ctx.root.join(p), text),
            None => std::fs::remove_file(ctx.root.join(p)),
        };
        msgs.push(format!(
            "Ciclo Matt — {p}: a evidência é do agente `{agent}` (o `run.agent` do passo); este subagente ({}) não a escreve. Desfiz a escrita: dispare o agente `{agent}`.",
            agent_type.map_or("sem tipo".to_string(), |t| format!("`{t}`"))
        ));
    }
    (!msgs.is_empty()).then(|| block(msgs.join("\n")))
}

/// Ticket criado pelo terminal da sessão principal numa demanda sem spec (nem ticket antes): apaga o que o comando criou e
/// bloqueia, como o `Write` (a spec vem antes dos tickets).
fn tickets_before_spec(ctx: &Ctx, before: &Before) -> Option<Value> {
    let now = spec_results(&ctx.root);
    let mut msgs = vec![];
    for f in now.iter().filter(|f| f.contains("/issues/") && !before.specs.contains(*f)) {
        let Some(slug) = f.split('/').nth(2) else { continue };
        let had_tickets = before.specs.iter().any(|b| b.starts_with(&format!("docs/specs/{slug}/issues/")));
        if now.contains(&format!("docs/specs/{slug}/spec.md")) || had_tickets {
            continue;
        }
        let _ = std::fs::remove_file(ctx.root.join(f));
        let dir = ctx.root.join("docs/specs").join(slug);
        let _ = std::fs::remove_dir(dir.join("issues")).and_then(|_| std::fs::remove_dir(&dir)); // só pastas vazias
        msgs.push(format!("Ciclo Matt — {f}: a spec vem antes dos tickets: siga o to-spec e escreva docs/specs/{slug}/spec.md primeiro. Apaguei o ticket criado pelo terminal."));
    }
    (!msgs.is_empty()).then(|| block(msgs.join("\n")))
}

/// Bloqueia se o terminal da sessão principal criou ou alterou arquivo de evidência (a evidência vem de subagente).
fn evidence_written_by_command(ctx: &Ctx, before: &Before) -> Option<Value> {
    let found: Vec<String> = evidence_prints(&ctx.root).into_iter().filter(|(p, h)| before.evidence.get(p) != Some(h)).map(|(p, _)| p).collect();
    (!found.is_empty()).then(|| {
        block(format!(
            "Ciclo Matt — {}: a evidência vem de um subagente revisor/auditor; o terminal da sessão principal não a escreve. Desfaça (apague ou restaure o arquivo) e dispare o subagente.",
            found.join(", ")
        ))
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
        let now = git::head(root).and_then(|h| git::short(root, &h));
        let undo = before_state
            .head
            .as_deref()
            .and_then(|h| git::short(root, h))
            .map(|h| match &now {
                // o `reset --keep` tira o conteúdo da pasta; ele fica no commit desfeito, que o subagente reaplica
                Some(c) => format!(" Desfaça com `git reset --keep {h}` (o conteúdo fica no commit {c}, que some da pasta) e delegue a um subagente reaplicá-lo com `git cherry-pick {c}` no worktree dele."),
                None => format!(" Desfaça com `git reset --keep {h}` e delegue."),
            })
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

/// O último estado aprovado como estava antes do comando de terminal em curso (a fotografia do `PreToolUse`), se há.
pub fn approved_before(payload: &Value) -> Option<super::approved::Photo> {
    let (ctx, _) = command_ctx(payload)?;
    state::load(&ctx.root).terminal_before.get(&ctx.session)?.approved.clone()
}
