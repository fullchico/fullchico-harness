//! `mattloop apply`: materializa os agentes do mapa em `.claude/agents/<nome>.md`, marcados como gerados.
use super::{acceptance::{self, Accepted}, guardrails, hooks, mcp, Report};
use crate::base::json::{load_strict, write_atomic};
use crate::config::{self, AgentDef, MARK};
use serde_json::{json, Value};
use std::path::Path;

/// O que fazer com o arquivo de um agente do mapa.
enum Action {
    Create,
    Update,
    Same,
    /// Arquivo do time (sem a marca): ninguém toca.
    Team,
}

fn action(file: &Path, wanted: &str) -> Action {
    match std::fs::read_to_string(file) {
        Err(_) => Action::Create,
        Ok(text) if !text.contains(MARK) => Action::Team,
        Ok(text) if text == wanted => Action::Same,
        Ok(_) => Action::Update,
    }
}


fn apply_one(root: &Path, def: &AgentDef) -> Result<String, String> {
    if !config::valid_agent_name(&def.name) {
        return Err(format!("{}: nome inválido (sem `:`, `/` ou `.`, e não começa com `-`); não gerei", def.name));
    }
    if def.description.trim().is_empty() {
        return Err(format!("{}: sem `description` no mapa; não gerei", def.name));
    }
    let file = root.join(format!(".claude/agents/{}.md", def.name));
    let text = def.render();
    let write = |verb: &str| -> Result<String, String> {
        std::fs::create_dir_all(file.parent().unwrap_or(root)).map_err(|e| e.to_string())?;
        std::fs::write(&file, &text).map_err(|e| format!("{}: não consegui gravar {}: {e}", def.name, file.display()))?;
        Ok(format!("{}: {verb} (.claude/agents/{}.md)", def.name, def.name))
    };
    match action(&file, &text) {
        Action::Create => write("criado"),
        Action::Update => write("atualizado"),
        Action::Same => Ok(format!("{}: sem mudança", def.name)),
        Action::Team => Ok(format!("{}: não toquei, o arquivo .claude/agents/{}.md é do time (sem a marca de gerado)", def.name, def.name)),
    }
}

fn show(report: Report, code: &mut i32) -> usize {
    let n = report.len();
    for r in report {
        match r {
            Ok(line) => println!("{line}"),
            Err(e) => {
                eprintln!("{e}");
                *code = 1;
            }
        }
    }
    n
}

/// Troca `owned.<categoria>` no mapa; remove a chave vazia e o `owned` vazio.
fn set_owned(doc: &mut Value, category: &str, list: Vec<Value>) {
    if !list.is_empty() {
        if !doc["owned"].is_object() {
            doc["owned"] = json!({});
        }
        doc["owned"][category] = Value::Array(list);
    } else if let Some(o) = doc.get_mut("owned").and_then(Value::as_object_mut) {
        o.remove(category);
        if o.is_empty() {
            doc.as_object_mut().map(|d| d.remove("owned"));
        }
    }
}

/// Aplica o mapa: agentes (arquivos), ganchos e guardrails (`.claude/settings.json`) e MCP (`.mcp.json`);
/// falha (código 1) se algum item foi recusado. O que escrevemos no JSON nativo fica em `owned` no mapa.
pub fn run(root: &Path) -> i32 {
    let mut code = 0;
    let mut doc = match load_strict(&config::path(root)) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    let before = doc.clone();
    let accepted = acceptance::load(root);
    let mut shown = 0;
    for def in &config::agents(root) {
        let id = format!("agents.{}", def.name);
        let line = match accepted.check(&id, &acceptance::content_of(&before, &id)).warning(&id) {
            None => apply_one(root, def),
            Some(why) => Ok(why),
        };
        shown += show(vec![line], &mut code);
    }
    type Applier = fn(&Path, &mut Vec<Value>, &Accepted) -> Report;
    let artifacts: [(&str, Applier); 3] = [("hooks", hooks::apply), ("permissions", guardrails::apply), ("mcp", mcp::apply)];
    for (category, apply) in artifacts {
        let mut owned = config::owned(root, category);
        shown += show(apply(root, &mut owned, &accepted), &mut code);
        set_owned(&mut doc, category, owned);
    }
    if shown == 0 {
        println!("nada a aplicar: o mapa ({}) não declara agents, hooks, guardrails nem mcp.", config::FILE);
    }
    if doc != before {
        if let Err(e) = write_atomic(&config::path(root), &doc) {
            eprintln!("{e}");
            code = 1;
        }
    }
    super::check::write(root);
    code
}
