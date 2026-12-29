//! `apply` dos ganchos: `hooks.<id>` do mapa vira entrada em `.claude/settings.json` `hooks.<evento>[]`.
use super::core::acceptance::{Accepted, Split};
use super::core::check::{diverge, refused, why};
use super::core::{map::set_owned, Applied, Item, Submodule};
use crate::base::json::{load_strict, read_json, write_atomic};
use crate::config::{self, HookDef, HOOK_EVENTS, SETTINGS};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub(super) fn record(d: &HookDef) -> Value {
    let mut r = json!({"id": d.id, "event": d.event});
    if let Some(m) = &d.matcher {
        r["matcher"] = json!(m);
    }
    r["command"] = json!(d.command);
    r
}

pub(super) fn identity(r: &Value) -> (String, Option<String>, String) {
    let s = |k: &str| r[k].as_str().map(String::from);
    (s("event").unwrap_or_default(), s("matcher"), s("command").unwrap_or_default())
}

/// Tira do nativo a entrada que escrevemos (evento, matcher, comando); `false` se não está mais lá.
pub(super) fn remove_native(doc: &mut Value, (event, matcher, command): &(String, Option<String>, String)) -> bool {
    let Some(i) = config::hook_index(doc, event, matcher.as_deref(), command) else { return false };
    let list = doc["hooks"][event.as_str()].as_array_mut().expect("índice veio de um array");
    list.remove(i);
    if list.is_empty() {
        doc["hooks"].as_object_mut().map(|h| h.remove(event));
    }
    if doc["hooks"].as_object().is_some_and(|h| h.is_empty()) {
        doc.as_object_mut().map(|d| d.remove("hooks"));
    }
    true
}

/// Programas que só existem dentro do shell (o comando é rodado por ele): não há arquivo para conferir.
const SHELL_BUILTINS: [&str; 12] = ["cd", "exec", "export", "source", ".", ":", "set", "eval", "true", "false", "test", "["];
const SHELLS: [&str; 5] = ["sh", "bash", "zsh", "dash", "ksh"];
const INTERPRETERS: [&str; 11] = ["sh", "bash", "zsh", "dash", "ksh", "node", "python", "python3", "deno", "bun", "tsx"];

fn is_exec(p: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    p.metadata().is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

/// O primeiro programa do comando existe? Confere só o primeiro token (o resto é do shell): expande `${CLAUDE_PROJECT_DIR}`
/// (e `$CLAUDE_PROJECT_DIR`) para a raiz; caminho com `/` é relativo à raiz se não for absoluto; sem `/` procura no PATH.
/// `sh -c`/`bash -c` e programa que depende de outra variável ou de `~` não são conferidos (o texto interno é do shell).
fn check_program(root: &Path, command: &str) -> Result<(), String> {
    let mut tokens = command.split_whitespace().skip_while(|t| t.split_once('=').is_some_and(|(k, _)| !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')));
    let Some(first) = tokens.next() else { return Err("o comando só tem atribuições de variável, sem programa".into()) };
    let unquoted = first.replace(['"', '\''], ""); // `"$CLAUDE_PROJECT_DIR"/x.sh`: aspas só em volta da variável
    let program = unquoted.as_str();
    let base = program.rsplit('/').next().unwrap_or(program);
    if SHELLS.contains(&base) && tokens.next().is_some_and(|t| t == "-c" || t == "-lc") {
        return Ok(());
    }
    if SHELL_BUILTINS.contains(&program) {
        return Ok(());
    }
    let dir = root.display().to_string();
    let expanded = program.replace("${CLAUDE_PROJECT_DIR}", &dir).replace("$CLAUDE_PROJECT_DIR", &dir);
    if expanded.contains('$') || expanded.starts_with('~') {
        return Ok(());
    }
    let (path, shown): (Option<PathBuf>, String) = if expanded.contains('/') {
        let p = PathBuf::from(&expanded);
        (Some(if p.is_absolute() { p } else { root.join(p) }), expanded.clone())
    } else {
        let found = std::env::var_os("PATH").and_then(|paths| std::env::split_paths(&paths).map(|d| d.join(&expanded)).find(|c| is_exec(c)));
        return found.map(|_| ()).ok_or_else(|| format!("o programa `{expanded}` do comando não existe no PATH"));
    };
    let path = path.unwrap_or_default();
    if is_exec(&path) {
        Ok(())
    } else if path.exists() {
        Err(format!("o programa `{shown}` do comando existe mas não é executável (arquivo sem permissão de execução, ou diretório)"))
    } else {
        Err(format!("o programa `{shown}` do comando não existe"))
    }
}

/// O programa do comando é um arquivo do projeto fora do Git (ou com mudança não commitada)? Devolve o aviso: o gancho vale
/// para os worktrees dos implementadores, que só recebem o que está commitado.
/// Limite: só o primeiro token (ou o script depois de um interpretador conhecido) é olhado; caminho com espaço não é seguido.
fn program_not_committed(root: &Path, command: &str) -> Option<String> {
    let mut tokens = command.split_whitespace().skip_while(|t| t.split_once('=').is_some_and(|(k, _)| !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')));
    let first = tokens.next()?;
    let base = first.rsplit('/').next().unwrap_or(first);
    // `bash scripts/x.sh`, `node hooks/a.js`: o arquivo do projeto é o script, não o interpretador
    let first = if INTERPRETERS.contains(&base) { tokens.find(|t| !t.starts_with('-'))? } else { first };
    let dir = root.display().to_string();
    let program = first.replace('"', "").replace('\'', "").replace("${CLAUDE_PROJECT_DIR}", &dir).replace("$CLAUDE_PROJECT_DIR", &dir);
    if !program.contains('/') || program.contains('$') || program.starts_with('~') {
        return None;
    }
    let path = PathBuf::from(&program);
    let path = if path.is_absolute() { path } else { root.join(path) };
    let canon = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let rel = canon(&path).strip_prefix(canon(root)).ok()?.to_str()?.to_string();
    (!crate::base::git::committed_clean(root, &rel)).then(|| {
        format!("o programa `{rel}` não está commitado: os worktrees dos implementadores não o recebem e o gancho falha lá; commite-o")
    })
}

pub struct Hooks;

impl Submodule for Hooks {
    fn kind(&self) -> &'static str {
        "hooks"
    }

    fn content_of(&self, map: &Value, name: &str) -> Value {
        map["hooks"][name].clone()
    }

    fn validate(&self, root: &Path, map: &Value, name: &str) -> Result<(), String> {
        let event = map["hooks"][name]["event"].as_str().unwrap_or_default();
        if !HOOK_EVENTS.contains(&event) {
            return Err(format!("{name}: evento `{event}` inválido; não gravei. Eventos válidos: {}", HOOK_EVENTS.join(", ")));
        }
        let command = map["hooks"][name]["command"].as_str().unwrap_or_default();
        if command.trim().is_empty() {
            return Err(format!("{name}: sem `command` no mapa; não gravei"));
        }
        super::gates::validate(name, &map["hooks"][name])?;
        let native = &map["hooks"][name]["codex"];
        if let Some(value) = native.get("command") {
            let command = value.as_str().filter(|text| !text.trim().is_empty()).ok_or("codex.command deve ser texto")?;
            check_program(root, command).map_err(|why| format!("{name}: codex.command: {why}"))?;
        }
        if native.get("matcher").is_some_and(|matcher| !matcher.is_string()) {
            return Err(format!("{name}: codex.matcher deve ser texto"));
        }
        check_program(root, command).map_err(|why| format!("{name}: {why}; não gravei"))
    }

    fn apply(&self, root: &Path, map: &mut Value, accepted: &Accepted) -> Applied {
        let mut owned = config::owned(root, "hooks");
        let mut applied = apply_owned(root, &mut owned, accepted);
        if let Err(e) = super::gates::write_script(root, map) {
            applied.report.push(Err(e));
        }
        set_owned(map, "hooks", owned);
        applied
    }

    fn check(&self, project: &Path, settings: &Value) -> Vec<Item> {
        let (mut out, owned) = (vec![], config::owned(project, "hooks"));
        if super::gates::script_outdated(project, &read_json(&config::path(project))) {
            out.push(diverge("gates.script", "Conferidor dos gates", &format!("{} falta ou foi alterado; sem ele o gate não confere a prova", super::gates::SCRIPT_FILE)));
        }
        for d in config::hooks(project) {
            let mine = owned.iter().any(|o| o["id"] == d.id.as_str());
            if let Err(why) = if d.command.trim().is_empty() { Err("sem `command`".to_string()) } else { check_program(project, &d.command) } {
                out.push(refused(&format!("project.registry.hooks.{}.invalid", d.id), &format!("Gancho {} do mapa seria recusado", d.id), &why));
                continue;
            }
            if let Some(warn) = program_not_committed(project, &d.command) {
                out.push(json!({"id": format!("project.registry.hooks.{}.uncommitted", d.id), "level": "recommended", "ok": false,
                    "title": format!("Script do gancho {} fora do Git", d.id), "detail": warn, "fix": "Commite o script do gancho."}));
            }
            let idx = config::hook_index(settings, &d.event, d.matcher.as_deref(), &d.command);
            let edited = idx.is_some_and(|i| mine && settings["hooks"][d.event.as_str()][i] != d.entry());
            if idx.is_none() || edited {
                out.push(diverge(&format!("hooks.{}", d.id), &format!("Gancho {}", d.id), &why(mine, SETTINGS)));
            }
        }
        out
    }
}

fn apply_owned(root: &Path, owned: &mut Vec<Value>, accepted: &Accepted) -> Applied {
    let map = read_json(&config::path(root));
    let Split { kept: defs, held, report: skipped } =
        accepted.split(config::hooks(root), |d| format!("hooks.{}", d.id), |d| owned.iter().any(|o| o["id"] == d.id.as_str()), &map);
    let is_held = |o: &Value| held.contains(&format!("hooks.{}", o["id"].as_str().unwrap_or_default()));
    let unaccepted = skipped.len();
    if defs.is_empty() && owned.is_empty() {
        return Applied::new(skipped, unaccepted);
    }
    let file = root.join(SETTINGS);
    let mut doc = match load_strict(&file) {
        Ok(d) => d,
        Err(e) => return Applied::new(vec![Err(e)], unaccepted),
    };
    let before = doc.clone();
    let (prev, mut out, mut now) = (std::mem::take(owned), skipped, Vec::<Value>::new());
    for old in prev.iter().filter(|o| !defs.iter().any(|d| o["id"] == d.id.as_str()) && !is_held(o)) {
        let id = old["id"].as_str().unwrap_or("?");
        out.push(Ok(if remove_native(&mut doc, &identity(old)) {
            format!("{id}: removido de {SETTINGS} (saiu do mapa)")
        } else {
            format!("{id}: saiu do mapa, mas a entrada já não está em {SETTINGS} (ou foi alterada à mão); não toquei")
        }));
    }
    for d in &defs {
        let mine = prev.iter().find(|o| o["id"] == d.id.as_str());
        if let Err(e) = Hooks.validate(root, &map, &d.id) {
            out.push(Err(e));
            now.extend(mine.cloned());
            continue;
        }
        if let Some(old) = mine.filter(|o| identity(o) != identity(&record(d))) {
            remove_native(&mut doc, &identity(old));
        }
        let owner = mine.is_some_and(|o| identity(o) == identity(&record(d)));
        let entry = d.entry();
        let idx = config::hook_index(&doc, &d.event, d.matcher.as_deref(), &d.command);
        let same = idx.is_some_and(|i| doc["hooks"][d.event.as_str()][i] == entry);
        match (idx, same, owner) {
            (Some(_), _, false) => out.push(Ok(format!("{}: não toquei, a entrada em {SETTINGS} é do time (não está em `owned`)", d.id))),
            (Some(_), true, true) => out.push(Ok(format!("{}: sem mudança", d.id))),
            (Some(i), false, true) => {
                doc["hooks"][d.event.as_str()][i] = entry;
                out.push(Ok(format!("{}: atualizado ({SETTINGS})", d.id)));
            }
            (None, _, _) => {
                if !doc["hooks"].is_object() && !doc["hooks"].is_null() || !doc["hooks"][d.event.as_str()].is_array() && !doc["hooks"][d.event.as_str()].is_null() {
                    out.push(Err(format!("{}: `hooks` em {SETTINGS} não tem o formato esperado; não gravei", d.id)));
                    continue;
                }
                if !doc["hooks"].is_object() {
                    doc["hooks"] = json!({});
                }
                if !doc["hooks"][d.event.as_str()].is_array() {
                    doc["hooks"][d.event.as_str()] = json!([]);
                }
                doc["hooks"][d.event.as_str()].as_array_mut().expect("acabou de virar array").push(entry);
                out.push(Ok(format!("{}: criado ({SETTINGS})", d.id)));
            }
        }
        if let Some(warn) = program_not_committed(root, &d.command) {
            out.push(Ok(format!("{}: aviso, {warn}", d.id)));
        }
        if owner || idx.is_none() {
            now.push(record(d));
        }
    }
    now.extend(prev.iter().filter(|o| is_held(o)).cloned());
    *owned = now;
    if doc != before {
        if let Err(e) = write_atomic(&file, &doc) {
            out.push(Err(e));
        }
    }
    Applied::new(out, unaccepted)
}
