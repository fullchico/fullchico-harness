//! Radar, fase 1: inventário do que já existe (skills ativas, só nesta máquina, catálogo). Só lê.
use super::analysis;
use crate::base::bridge::V5_PLUGINS;
use super::scan;
use crate::base::paths::shown;
use crate::base::json::{home, read_json};
use crate::base::plugins::active_plugin_keys;
use crate::base::skills::{find_skills, frontmatter};
use crate::base::{bridge, git};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

struct Skill {
    name: String,
    plugin: Option<String>,
    scope: &'static str,
    description: String,
    path: String,
    out_of_belt: bool,
}

fn out_of_belt(key: &str) -> bool {
    V5_PLUGINS.iter().any(|p| key.starts_with(p))
}

fn skills_in(dir: &Path, plugin: Option<&str>, scope: &'static str, project: &Path) -> Vec<Skill> {
    let mut files = vec![];
    find_skills(dir, &mut files);
    files
        .into_iter()
        .map(|f| {
            let (name, description) = frontmatter(&std::fs::read_to_string(&f).unwrap_or_default());
            let fallback = f.parent().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            Skill {
                name: name.filter(|n| !n.is_empty()).unwrap_or(fallback),
                plugin: plugin.map(|p| p.split('@').next().unwrap_or(p).to_string()),
                scope,
                description,
                path: shown(project, &f),
                out_of_belt: plugin.is_some_and(out_of_belt),
            }
        })
        .collect()
}

fn plugin_skills(keys: &[String], scope: &'static str, project: &Path) -> Vec<Skill> {
    keys.iter()
        .filter_map(|k| bridge::install_path(k).map(|p| skills_in(&p.join("skills"), Some(k), scope, project)))
        .flatten()
        .collect()
}

fn skill_json(s: &Skill) -> Value {
    let mut v = json!({"name": s.name, "scope": s.scope, "description": s.description, "path": s.path, "out_of_belt": s.out_of_belt});
    if let Some(p) = &s.plugin {
        v["plugin"] = json!(p);
    }
    v
}

fn catalog(installed: &[String]) -> Vec<Value> {
    let root = home().join(".claude/plugins/marketplaces");
    let Ok(rd) = std::fs::read_dir(&root) else { return vec![] };
    let mut dirs: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    dirs.sort();
    let mut out = vec![];
    for d in dirs {
        let m = read_json(&d.join(".claude-plugin/marketplace.json"));
        let dir_name = d.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let market = m["name"].as_str().unwrap_or(&dir_name).to_string();
        for p in m["plugins"].as_array().into_iter().flatten() {
            let Some(name) = p["name"].as_str() else { continue };
            let key = format!("{name}@{market}");
            out.push(json!({"plugin": name, "marketplace": market, "description": p["description"].as_str().unwrap_or(""),
                "installed": installed.contains(&key), "out_of_belt": out_of_belt(&key)}));
        }
    }
    out
}

fn render(r: &Value) -> String {
    let mut out = r["warning"].as_str().map(|w| format!("Aviso: {w}\n")).unwrap_or_default();
    for (key, title) in [("project", "Ativas no projeto")] {
        let list = r[key].as_array().cloned().unwrap_or_default();
        out.push_str(&format!("{title} ({})\n", list.len()));
        for s in list {
            let plugin = s["plugin"].as_str().map(|p| format!(" [{p}{}]", if s["scope"] == "user" { ", usuário" } else { "" })).unwrap_or_default();
            let flag = if s["out_of_belt"] == true { " (fora das ferramentas do harness)" } else { "" };
            out.push_str(&format!(
                "  {}{plugin}{flag}: {}\n      {}\n",
                s["name"].as_str().unwrap_or(""),
                s["description"].as_str().unwrap_or(""),
                s["path"].as_str().unwrap_or("")
            ));
        }
    }
    let cat = r["catalog"].as_array().cloned().unwrap_or_default();
    let mut by: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    for c in &cat {
        let e = by.entry(c["marketplace"].as_str().unwrap_or("").to_string()).or_default();
        e.0 += 1;
        e.1 += usize::from(c["installed"] == true);
    }
    out.push_str(&format!("Catálogo ({} plugins)\n", cat.len()));
    for (m, (n, i)) in by {
        out.push_str(&format!("  {m}: {n} plugins, {i} instalados\n"));
    }
    let sig = r["signals"]["signals"].as_array().cloned().unwrap_or_default();
    let names: Vec<&str> = sig.iter().filter_map(Value::as_str).collect();
    out.push_str(&format!(
        "Sinais\n  stack: {}\n  sinais: {}\n",
        r["signals"]["stack"].as_str().unwrap_or("desconhecida"),
        if names.is_empty() { "nenhum".to_string() } else { names.join(", ") }
    ));
    if let Some(s) = r.get("scan") {
        let n = |k: &str| s[k].as_array().map_or(0, Vec::len);
        out.push_str(&format!("Scan\n  decisões: {}\n  demandas: {}\n", n("decisions"), n("demands")));
        for k in s["skills"].as_array().into_iter().flatten() {
            out.push_str(&format!("  skill aceita: {} ({})\n", k["plugin"].as_str().unwrap_or(""), k["gap"].as_str().unwrap_or("")));
        }
    }
    out
}

/// `fullchico radar [pasta] [--json]`.
pub fn run(args: &[String]) -> i32 {
    let json_out = args.iter().any(|a| a == "--json");
    let dir: PathBuf = args.iter().find(|a| !a.starts_with("--")).map(Into::into).unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
    let project_settings = read_json(&dir.join(".claude/settings.json"));
    // Plugin ligado só no usuário também está ativo (a menos que o projeto cite a chave, ligando ou desligando).
    let active = active_plugin_keys(&project_settings);
    let keys = |user: bool| -> Vec<String> { active.iter().filter(|(_, u)| *u == user).map(|(k, _)| k.clone()).collect() };
    let (project_enabled, user_enabled) = (keys(false), keys(true));

    let mut project = skills_in(&dir.join(".claude/skills"), None, "project", &dir);
    project.extend(plugin_skills(&project_enabled, "project", &dir));
    project.extend(plugin_skills(&user_enabled, "user", &dir));

    // Sinais do contrato da análise; sem contrato ou com `head` diferente, avisa e coleta como antes.
    let root = git::toplevel(&dir).unwrap_or_else(|| dir.clone());
    let contract = analysis::load(&root);
    let fresh = contract.as_ref().filter(|c| c["head"].as_str() == git::head(&root).as_deref());
    let (signals_v, warning) = match (fresh, &contract) {
        (Some(c), _) => (c["signals"].clone(), None),
        (None, Some(_)) => (analysis::signals_of(&analysis::collect_signals(&dir)), Some("análise desatualizada: rode `fullchico analyze` de novo")),
        (None, None) => (analysis::signals_of(&analysis::collect_signals(&dir)), Some("sem análise: rode `fullchico analyze` primeiro")),
    };
    let mut report = json!({
        "project": project.iter().map(skill_json).collect::<Vec<_>>(),
        "catalog": catalog(&bridge::installed_keys()),
        "signals": signals_v,
    });
    if let Some(w) = warning {
        report["warning"] = json!(w);
    }
    if let Some(s) = scan::load_fresh(&root) {
        let accepted: Vec<&Value> = s["skills"].as_array().into_iter().flatten().filter(|k| k["answer"] == "yes").collect();
        report["scan"] = json!({"decisions": s["decisions"], "demands": s["demands"], "skills": accepted});
    }
    let text = if json_out { serde_json::to_string_pretty(&report).unwrap_or_default() } else { render(&report) };
    println!("{}", text.trim_end());
    0
}
