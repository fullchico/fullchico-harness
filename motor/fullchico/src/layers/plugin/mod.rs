//! Cinto por projeto (camada 1): `fullchico plugin [list] | on <nome|all> | off <nome|all> [pasta]`. Liga e desliga cada item do cinto
//! (mattpocock-skills, ponytail, headroom, rtk, graphify) só no projeto, pelo caminho nativo do Claude Code quando há um
//! (`claude plugin enable|disable --scope project`), e faz ou desfaz a ativação. Nunca instala nem desinstala nada na máquina
//! e nunca mexe em `~/.claude/settings.json`.
use crate::base::belt::{self, ITEMS};
use crate::base::exec;
use crate::base::json::{load_strict, write_atomic};
use serde_json::{json, Value};
use std::path::Path;
use std::time::Duration;

const CALL: Duration = Duration::from_secs(120);

fn resolve(name: &str) -> Option<Vec<&'static str>> {
    if name == "all" {
        return Some(ITEMS.to_vec());
    }
    let name = if name == "matt" { "mattpocock-skills" } else { name };
    ITEMS.iter().find(|i| **i == name).map(|i| vec![*i])
}

/// Edita um settings do projeto: `f` devolve se mudou; só grava se mudou. Ilegível recusa.
fn edit(file: &Path, f: impl FnOnce(&mut Value) -> bool) -> Result<bool, String> {
    let mut doc = load_strict(file)?;
    if !f(&mut doc) {
        return Ok(false);
    }
    write_atomic(file, &doc)?;
    Ok(true)
}

fn set_env(dir: &Path, key: &str, value: Option<&str>) -> Result<bool, String> {
    let file = dir.join(".claude/settings.json");
    edit(&file, |d| {
        if !d["env"].is_object() && !d["env"].is_null() {
            return false;
        }
        match value {
            Some(v) if d["env"][key] != v => {
                d["env"][key] = v.into();
                true
            }
            None if d["env"].get(key).is_some() => {
                d["env"].as_object_mut().map(|m| m.remove(key));
                if d["env"].as_object().is_some_and(|m| m.is_empty()) {
                    d.as_object_mut().map(|m| m.remove("env"));
                }
                true
            }
            _ => false,
        }
    })
}

fn is_headroom_hook(entry: &Value) -> bool {
    entry["hooks"].as_array().is_some_and(|l| l.iter().any(|h| h["command"].as_str().is_some_and(|c| c.contains(belt::HEADROOM_MARKER))))
}

/// Tira, por conteúdo, só o que o `headroom init claude` gravou: ganchos com a marca dele e o roteamento para o proxy local.
/// O resto das settings fica como está.
fn strip_headroom(doc: &mut Value) -> bool {
    let mut changed = false;
    if let Some(hooks) = doc["hooks"].as_object_mut() {
        for (_, entries) in hooks.iter_mut() {
            if let Some(list) = entries.as_array_mut() {
                let before = list.len();
                list.retain(|e| !is_headroom_hook(e));
                changed |= list.len() != before;
            }
        }
        hooks.retain(|_, v| !v.as_array().is_some_and(Vec::is_empty));
    }
    if doc["hooks"].as_object().is_some_and(|m| m.is_empty()) {
        doc.as_object_mut().map(|m| m.remove("hooks"));
    }
    let local = doc["env"]["ANTHROPIC_BASE_URL"].as_str().is_some_and(|u| u.contains("127.0.0.1") || u.contains("localhost"));
    if local {
        if let Some(env) = doc["env"].as_object_mut() {
            env.remove("ANTHROPIC_BASE_URL");
            // O `init` grava junto ENABLE_TOOL_SEARCH=true para o Claude seguir adiando ferramentas atrás do proxy.
            if env.get("ENABLE_TOOL_SEARCH").is_some_and(|v| v == "true") {
                env.remove("ENABLE_TOOL_SEARCH");
            }
            if env.is_empty() {
                doc.as_object_mut().map(|m| m.remove("env"));
            }
        }
        changed = true;
    }
    changed
}

fn claude(dir: &Path, args: &[&str]) -> Result<(), String> {
    match exec::run(dir, "claude", args, CALL) {
        Some((true, _)) => Ok(()),
        Some((false, out)) => Err(format!("`claude {}` falhou: {}", args.join(" "), out.trim())),
        None => Err(format!("`claude {}` não respondeu", args.join(" "))),
    }
}

fn turn_on(dir: &Path, name: &'static str) -> Result<Vec<String>, String> {
    let mut done = vec![];
    match name {
        "mattpocock-skills" | "ponytail" | "headroom" => {
            let prefix = format!("{name}@");
            let key = belt::plugin_key(name);
            if !crate::base::bridge::plugin_installed(&prefix) {
                claude(dir, &["plugin", "install", &key, "--scope", "project"])?;
                done.push(format!("instalei {key} no escopo do projeto"));
            } else if !belt::project_enables(dir, &prefix) {
                claude(dir, &["plugin", "enable", &key, "--scope", "project"])?;
                done.push(format!("liguei {key} no projeto"));
            }
            if let Some(k) = belt::switch_of(name) {
                if set_env(dir, k, None)? {
                    done.push(format!("tirei env.{k}=off de .claude/settings.json"));
                }
            }
            if name == "ponytail" && set_env(dir, "PONYTAIL_DEFAULT_MODE", Some("ultra"))? {
                done.push("gravei env.PONYTAIL_DEFAULT_MODE=\"ultra\" em .claude/settings.json".into());
            }
            if name == "headroom" && !(belt::routed(dir) && belt::headroom_hooks(dir)) {
                match exec::run(dir, "headroom", &["init", "claude"], CALL) {
                    Some((true, _)) => done.push("rodei `headroom init claude` (roteamento e ganchos no projeto)".into()),
                    Some((false, out)) => return Err(format!("`headroom init claude` falhou: {}", out.trim())),
                    None => return Err(format!("programa `headroom` indisponível (instale: {})", belt::install_hint("headroom"))),
                }
            }
        }
        "rtk" | "graphify" => {
            let key = if name == "rtk" { belt::RTK_SWITCH } else { belt::GRAPHIFY_SWITCH };
            if set_env(dir, key, None)? {
                done.push(format!("tirei env.{key}=off de .claude/settings.json"));
            }
            if name == "graphify" && exec::on_path("graphify-mcp") && !belt::graphify_mcp_registered(dir) {
                edit(&dir.join(".mcp.json"), |d| {
                    d["mcpServers"]["graphify"] = json!({"command": "graphify-mcp", "args": [belt::GRAPH_REL]});
                    true
                })?;
                done.push("registrei o `graphify-mcp` no .mcp.json".into());
            }
        }
        _ => {}
    }
    Ok(done)
}

fn turn_off(dir: &Path, name: &'static str) -> Result<Vec<String>, String> {
    let mut done = vec![];
    match name {
        "mattpocock-skills" => {
            return Err("o Matt é o coração do ciclo e dependência do fullchico: não desliga. Para tirar, desinstale o fullchico do projeto.".into());
        }
        "ponytail" | "headroom" => {
            // dependência do fullchico: o Claude Code recusa `plugin disable` com o fullchico ligado; desfaz só a ativação
            let k = belt::switch_of(name).unwrap_or_default();
            if set_env(dir, k, Some("off"))? {
                done.push(format!("gravei env.{k}=\"off\" em .claude/settings.json (o plugin segue ligado: o fullchico depende dele)"));
            }
            if name == "ponytail" && set_env(dir, "PONYTAIL_DEFAULT_MODE", None)? {
                done.push("tirei env.PONYTAIL_DEFAULT_MODE de .claude/settings.json".into());
            }
            if name == "headroom" {
                for file in belt::settings_files(dir) {
                    if file.exists() && edit(&file, strip_headroom)? {
                        done.push(format!("tirei o roteamento e os ganchos do headroom de {}", file.strip_prefix(dir).unwrap_or(&file).display()));
                    }
                }
            }
        }
        "rtk" | "graphify" => {
            let key = if name == "rtk" { belt::RTK_SWITCH } else { belt::GRAPHIFY_SWITCH };
            if set_env(dir, key, Some("off"))? {
                done.push(format!("gravei env.{key}=\"off\" em .claude/settings.json"));
            }
            if name == "graphify" {
                let removed = edit(&dir.join(".mcp.json"), |d| {
                    let gone = d["mcpServers"].as_object_mut().is_some_and(|m| m.remove("graphify").is_some());
                    if gone && d["mcpServers"].as_object().is_some_and(|m| m.is_empty()) {
                        d.as_object_mut().map(|m| m.remove("mcpServers"));
                    }
                    gone
                })?;
                if removed {
                    done.push("tirei o `graphify-mcp` do .mcp.json (graphify-out/ fica)".into());
                }
            }
        }
        _ => {}
    }
    Ok(done)
}

/// Liga `name` (ou `all`) no projeto; devolve as linhas do relato e se tudo deu certo. Idempotente.
pub(crate) fn on(dir: &Path, name: &str) -> (Vec<String>, bool) {
    apply(dir, name, turn_on, "ligado")
}

fn off(dir: &Path, name: &str) -> (Vec<String>, bool) {
    apply(dir, name, turn_off, "desligado")
}

type Step = fn(&Path, &'static str) -> Result<Vec<String>, String>;

fn apply(dir: &Path, name: &str, step: Step, word: &str) -> (Vec<String>, bool) {
    let Some(items) = resolve(name) else { return (vec![format!("plugin: item desconhecido `{name}` (use {} ou all)", ITEMS.join(", "))], false) };
    let (mut lines, mut ok) = (vec![], true);
    for item in items {
        match step(dir, item) {
            Ok(done) if done.is_empty() => lines.push(format!("plugin {item}: já {word}, nada a fazer.")),
            Ok(done) => lines.extend(done.into_iter().map(|d| format!("plugin {item}: {d}"))),
            Err(e) => {
                ok = false;
                lines.push(format!("plugin {item}: {e}"));
            }
        }
    }
    (lines, ok)
}

fn yn(b: bool) -> &'static str {
    if b { "sim" } else { "não" }
}

fn list(dir: &Path) -> Vec<String> {
    let mut out = vec![];
    for name in ITEMS {
        let s = belt::state(dir, name);
        out.push(format!("{name:<18} instalado: {:<3}  ligado: {:<3}  ativo: {}", yn(s.installed), yn(s.enabled), yn(s.active)));
        out.extend(s.missing.iter().chain(&s.notes).map(|m| format!("    {m}")));
    }
    out
}

/// `fullchico plugin [list] [pasta]`, `plugin on|off <nome|all> [pasta]`; devolve o código de saída (1 se algo falhou).
pub fn run(args: &[String]) -> i32 {
    let rest: Vec<&String> = args.iter().filter(|a| !a.starts_with("--")).collect();
    let cwd = || std::env::current_dir().unwrap_or_default();
    let (action, name, dir) = match rest.first().map(|s| s.as_str()) {
        Some(a @ ("on" | "off")) => (a, rest.get(1).map(|s| s.as_str()), rest.get(2).map(|d| d.as_str().into()).unwrap_or_else(cwd)),
        Some("list") => ("list", None, rest.get(1).map(|d| d.as_str().into()).unwrap_or_else(cwd)),
        Some(d) => ("list", None, d.into()),
        None => ("list", None, cwd()),
    };
    let dir: std::path::PathBuf = dir;
    if action == "list" {
        println!("{}", list(&dir).join("\n"));
        return 0;
    }
    let Some(name) = name else {
        println!("plugin: faltou o nome (use {} ou all)", ITEMS.join(", "));
        return 1;
    };
    let (lines, ok) = if action == "on" { on(&dir, name) } else { off(&dir, name) };
    println!("{}", lines.join("\n"));
    if ok && action == "on" {
        println!("plugin: vale na próxima sessão do Claude Code (abra uma nova).");
    } else if ok {
        println!("plugin: nada foi desinstalado nem mexido na máquina; vale na próxima sessão.");
    }
    i32::from(!ok)
}
