//! `fullchico install --fresh`: o projeto arranca como config nova. Sem migração: tira tudo o que a versão antiga do harness
//! (v5) escreveu e a demanda aberta dela; o histórico do projeto (specs, ADRs, código, branches) fica. Sem `--yes` só mostra
//! o plano; com `--yes` copia o que sai para `<git-common-dir>/fullchico/fresh-backup/<data>/` e executa.
use super::{asks_fresh, fix};
use crate::base::git;
use crate::base::json::{load_strict, read_json, write_atomic};
use crate::base::paths::shown;
use serde_json::Value;
use std::path::{Path, PathBuf};

const BEGIN: &str = "<!-- fullchico-harness:begin -->";
const END: &str = "<!-- fullchico-harness:end -->";
/// Marca que a v5 escrevia nos agentes do Codex.
const MANAGED: &str = "# fullchico-managed";
/// Onde a v5 instalava os ganchos e scripts no Codex; um comando de gancho que o cita é da v5.
const CODEX_HARNESS: &str = ".codex/harness";
/// Plugins da v5 em `enabledPlugins` (prefixo da chave) e o marketplace dela em `extraKnownMarketplaces`.
const V5_KEYS: [&str; 2] = ["tr@fullchico", "memory@fullchico"];
const V5_MARKETPLACE: &str = "fullchico";

#[derive(PartialEq)]
pub(crate) enum Kind {
    /// Tira as chaves da v5 do JSON de settings.
    Settings,
    /// Apaga o arquivo ou a pasta.
    Remove,
    /// Tira o bloco entre os marcadores, preservando o resto do arquivo.
    Block,
    /// Tira os ganchos da v5 do `.codex/hooks.json` (apaga o arquivo se sobrar nada).
    CodexHooks,
}

pub(crate) struct Item {
    pub kind: Kind,
    pub path: PathBuf,
    pub what: String,
}

fn v5_setting_keys(settings: &Value) -> Vec<String> {
    let mut keys: Vec<String> = settings["enabledPlugins"].as_object().into_iter().flat_map(|m| m.keys())
        .filter(|k| V5_KEYS.iter().any(|p| k.starts_with(p))).map(|k| format!("enabledPlugins.{k}")).collect();
    if settings["extraKnownMarketplaces"].get(V5_MARKETPLACE).is_some() {
        keys.push(format!("extraKnownMarketplaces.{V5_MARKETPLACE}"));
    }
    keys
}

fn strip_setting_keys(settings: &mut Value) {
    if let Some(m) = settings["enabledPlugins"].as_object_mut() {
        m.retain(|k, _| !V5_KEYS.iter().any(|p| k.starts_with(p)));
        if m.is_empty() {
            settings.as_object_mut().map(|o| o.shift_remove("enabledPlugins"));
        }
    }
    if let Some(m) = settings["extraKnownMarketplaces"].as_object_mut() {
        m.shift_remove(V5_MARKETPLACE);
        if m.is_empty() {
            settings.as_object_mut().map(|o| o.shift_remove("extraKnownMarketplaces"));
        }
    }
}

fn is_v5_command(h: &Value) -> bool {
    h["command"].as_str().is_some_and(|c| c.contains(CODEX_HARNESS))
}

fn group_is_v5(group: &Value) -> bool {
    group["hooks"].as_array().is_some_and(|l| l.iter().any(is_v5_command))
}

/// O `.codex/hooks.json` tem algum gancho que chama o `.codex/harness/` da v5?
fn has_v5_hooks(doc: &Value) -> bool {
    doc["hooks"].as_object().is_some_and(|m| m.values().filter_map(Value::as_array).any(|l| l.iter().any(group_is_v5)))
}

/// Tira os grupos de gancho da v5; devolve `true` se sobrou algum gancho (de outro dono, como o rtk).
fn strip_v5_hooks(doc: &mut Value) -> bool {
    let Some(events) = doc["hooks"].as_object_mut() else { return false };
    for list in events.values_mut() {
        if let Some(l) = list.as_array_mut() {
            l.retain(|g| !group_is_v5(g));
        }
    }
    events.retain(|_, v| v.as_array().is_none_or(|l| !l.is_empty()));
    !events.is_empty()
}

/// Texto sem o bloco entre os marcadores (e sem a linha em branco que o separava do resto); `None` se não há bloco.
pub(crate) fn strip_block(text: &str) -> Option<String> {
    let lines: Vec<&str> = text.lines().collect();
    let begin = lines.iter().position(|l| l.trim() == BEGIN)?;
    let end = begin + lines[begin..].iter().position(|l| l.trim() == END)?;
    let mut out: Vec<&str> = lines[..begin].to_vec();
    let rest = &lines[end + 1..];
    if out.last().is_some_and(|l| l.trim().is_empty()) && rest.first().is_none_or(|l| l.trim().is_empty()) {
        out.pop();
    }
    out.extend(rest);
    let mut s = out.join("\n");
    if !s.is_empty() {
        s.push('\n');
    }
    Some(s)
}

fn has_block(file: &Path) -> bool {
    std::fs::read_to_string(file).is_ok_and(|t| strip_block(&t).is_some())
}

fn sorted_entries(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).collect();
    v.sort();
    v
}

/// Tudo o que a v5 escreveu e ainda existe (cada item só se existir). Só lê.
pub(crate) fn detect(dir: &Path) -> Vec<Item> {
    let mut items = vec![];
    let mut add = |kind: Kind, path: PathBuf, what: String| items.push(Item { kind, path, what });
    for f in [".claude/settings.json", ".claude/settings.local.json"] {
        let keys = v5_setting_keys(&read_json(&dir.join(f)));
        if !keys.is_empty() {
            add(Kind::Settings, dir.join(f), format!("{f}: tira {}", keys.join(", ")));
        }
    }
    for f in [".claude/harness.json", ".claude/current-demand"] {
        if dir.join(f).exists() {
            add(Kind::Remove, dir.join(f), f.to_string());
        }
    }
    if let Some(mem) = git::common_dir(dir).map(|d| d.join("harness-memory")).filter(|d| d.exists()) {
        add(Kind::Remove, mem.clone(), shown(dir, &mem));
    }
    for f in ["CLAUDE.md", ".claude/CLAUDE.md", "AGENTS.md"] {
        if has_block(&dir.join(f)) {
            add(Kind::Block, dir.join(f), format!("{f}: o bloco entre os marcadores fullchico-harness"));
        }
    }
    if dir.join(".codex/harness").exists() {
        add(Kind::Remove, dir.join(".codex/harness"), ".codex/harness/".to_string());
    }
    if has_v5_hooks(&read_json(&dir.join(".codex/hooks.json"))) {
        add(Kind::CodexHooks, dir.join(".codex/hooks.json"), ".codex/hooks.json: os ganchos da v5".to_string());
    }
    for p in sorted_entries(&dir.join(".codex/agents")) {
        if p.extension().is_some_and(|e| e == "toml") && std::fs::read_to_string(&p).is_ok_and(|t| t.lines().any(|l| l.trim() == MANAGED)) {
            add(Kind::Remove, p.clone(), shown(dir, &p));
        }
    }
    for p in sorted_entries(&dir.join(".agents/skills")) {
        if p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("tr-")) {
            add(Kind::Remove, p.clone(), shown(dir, &p));
        }
    }
    items
}

/// A demanda aberta da v5: o checkout fora da branch padrão e os worktrees `.claude/worktrees/tr-*`.
struct Demand {
    off_branch: Option<(String, String)>,
    worktrees: Vec<PathBuf>,
}

fn demand(dir: &Path) -> Demand {
    let off_branch = match (git::current_branch(dir), git::default_branch(dir)) {
        (Some(cur), Some(def)) if cur != def => Some((cur, def)),
        _ => None,
    };
    let worktrees = git::linked_worktrees(dir).into_iter().filter(|p| {
        p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("tr-")) && p.parent().is_some_and(|d| d.ends_with(".claude/worktrees"))
    }).collect();
    Demand { off_branch, worktrees }
}

/// O checkout principal tem mudança não commitada fora do que o plano remove?
fn dirty(dir: &Path, items: &[Item]) -> bool {
    let mut skip: Vec<String> = items.iter().filter_map(|i| i.path.strip_prefix(dir).ok()).map(|p| p.display().to_string()).collect();
    skip.push(".claude/worktrees/".to_string());
    git::status(dir).iter().any(|c| !skip.iter().any(|s| c.path == *s || c.path.starts_with(&format!("{}/", s.trim_end_matches('/')))))
}

fn copy_all(from: &Path, to: &Path) -> std::io::Result<()> {
    let meta = std::fs::symlink_metadata(from)?;
    if meta.file_type().is_symlink() {
        std::fs::create_dir_all(to.parent().unwrap_or(to))?;
        return std::os::unix::fs::symlink(std::fs::read_link(from)?, to);
    }
    if meta.is_dir() {
        std::fs::create_dir_all(to)?;
        for e in std::fs::read_dir(from)?.flatten() {
            copy_all(&e.path(), &to.join(e.file_name()))?;
        }
        return Ok(());
    }
    std::fs::create_dir_all(to.parent().unwrap_or(to))?;
    std::fs::copy(from, to).map(|_| ())
}

/// `AAAAMMDD-HHMMSS` (UTC) de agora.
fn timestamp() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) as i64;
    let (days, rest) = (secs.div_euclid(86400), secs.rem_euclid(86400));
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}{month:02}{day:02}-{:02}{:02}{:02}", rest / 3600, rest % 3600 / 60, rest % 60)
}

/// Copia para `<git-common-dir>/fullchico/fresh-backup/<data>/` tudo o que o plano vai mexer (caminhos do projeto como
/// são; o que mora no diretório comum fora do projeto, como a memória num worktree ligado, sob `git/`). Devolve a pasta do backup.
fn backup(dir: &Path, items: &[Item]) -> Result<PathBuf, String> {
    let common = git::common_dir(dir).ok_or("sem diretório comum do Git")?;
    let base = common.join("fullchico/fresh-backup");
    let mut target = base.join(timestamp());
    let mut n = 1;
    while target.exists() {
        n += 1;
        target = base.join(format!("{}-{n}", timestamp()));
    }
    for item in items {
        let rel = match item.path.strip_prefix(dir) {
            Ok(r) => r.to_path_buf(),
            Err(_) => Path::new("git").join(item.path.strip_prefix(&common).unwrap_or(&item.path)),
        };
        copy_all(&item.path, &target.join(rel)).map_err(|e| format!("backup de {} falhou: {e}", item.path.display()))?;
    }
    std::fs::create_dir_all(&target).map_err(|e| e.to_string())?;
    Ok(target)
}

fn apply(item: &Item) -> Result<(), String> {
    let err = |e: std::io::Error| format!("{}: {e}", item.path.display());
    match item.kind {
        Kind::Remove if item.path.is_dir() => std::fs::remove_dir_all(&item.path).map_err(err),
        Kind::Remove => std::fs::remove_file(&item.path).map_err(err),
        Kind::Settings => {
            let mut doc = load_strict(&item.path)?;
            strip_setting_keys(&mut doc);
            write_atomic(&item.path, &doc)
        }
        Kind::Block => {
            let text = std::fs::read_to_string(&item.path).map_err(err)?;
            let new = strip_block(&text).unwrap_or(text);
            if new.trim().is_empty() { std::fs::remove_file(&item.path) } else { std::fs::write(&item.path, new) }.map_err(err)
        }
        Kind::CodexHooks => {
            let mut doc = load_strict(&item.path)?;
            if strip_v5_hooks(&mut doc) { write_atomic(&item.path, &doc) } else { std::fs::remove_file(&item.path).map_err(err) }
        }
    }
}

/// `fullchico install --fresh [pasta] [--yes]`; devolve o código de saída.
pub(crate) fn run(dir: &Path, yes: bool) -> i32 {
    if git::toplevel(dir).is_none() {
        println!("install --fresh: recusado: pasta fora de um repositório Git; nada gravado");
        return 1;
    }
    let (items, open) = (detect(dir), demand(dir));
    let nothing = items.is_empty() && open.off_branch.is_none() && open.worktrees.is_empty();
    if nothing {
        println!("install --fresh: nada da versão antiga neste projeto.");
    } else {
        println!("install --fresh: plano (tudo o que a versão antiga escreveu e a demanda aberta dela):");
        items.iter().for_each(|i| println!("  tira {}", i.what));
        if let Some((cur, def)) = &open.off_branch {
            println!("  demanda aberta: o checkout está em `{cur}`; volta para `{def}` (a branch `{cur}` fica)");
        }
        open.worktrees.iter().for_each(|w| println!("  demanda aberta: remove o worktree {} (git worktree remove, sem --force)", shown(dir, w)));
        println!("  o histórico (specs, ADRs, glossário, código, branches) fica; o que sai é copiado antes para <git-common-dir>/fullchico/fresh-backup/.");
    }
    if !yes {
        println!("install --fresh: nada foi alterado. Para executar: `fullchico install --fresh --yes` (o Claude Code pede o seu sim).");
        return 0;
    }
    if !asks_fresh(&read_json(&dir.join(".claude/settings.json"))) {
        println!("install --fresh: recusado: falta a regra de permissão que faz o seu sim passar pelo prompt; rode `fullchico install` antes e repita.");
        return 1;
    }
    if !nothing {
        match backup(dir, &items) {
            Ok(b) => println!("install --fresh: backup em {}", shown(dir, &b)),
            Err(e) => {
                println!("install --fresh: recusado: {e}; nada removido");
                return 1;
            }
        }
        execute(dir, &items, &open);
    }
    match fix(dir) {
        Ok(done) => done.iter().for_each(|d| println!("install: {d}")),
        Err(e) => {
            println!("install: {e}");
            return 1;
        }
    }
    0
}

fn execute(dir: &Path, items: &[Item], open: &Demand) {
    if let Some((cur, def)) = &open.off_branch {
        if dirty(dir, items) {
            println!("install --fresh: o checkout tem mudança não commitada; não troquei de branch (segue em `{cur}`). Commite ou guarde e rode `git checkout {def}`.");
        } else if git::checkout(dir, def) {
            println!("install --fresh: voltei para `{def}`; a branch `{cur}` continua.");
        } else {
            println!("install --fresh: o Git recusou `git checkout {def}`; segue em `{cur}`.");
        }
    }
    for w in &open.worktrees {
        if git::worktree_remove_plain(dir, w) {
            println!("install --fresh: removi o worktree {}", shown(dir, w));
        } else {
            println!("install --fresh: o Git recusou remover o worktree {} (mudança local?); deixei como está.", shown(dir, w));
        }
    }
    for item in items {
        match apply(item) {
            Ok(()) => println!("install --fresh: tirei {}", item.what),
            Err(e) => println!("install --fresh: não consegui tirar {}: {e}", item.what),
        }
    }
}
