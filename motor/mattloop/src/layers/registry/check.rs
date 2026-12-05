//! Conferência do mapa contra o nativo (agentes em `.claude/agents/`, ganchos, guardrails e MCP): o `apply` e o `loop`
//! gravam o relatório no contrato `<git-common-dir>/mattloop/registry-check.json`; o doctor só o lê e mostra.
use crate::base::git;
use crate::base::json::{read_json, write_atomic};
use crate::config::{self, MARK, MCP_FILE, SETTINGS};
use serde_json::{json, Value};
use std::path::Path;

const FILE: &str = "registry-check.json";

/// Um achado do relatório: mesmo formato que o doctor mostra (`id`, `level`, `ok`, `title`, `detail`, `fix`).
type Item = Value;

fn item(id: &str, title: &str, detail: &str) -> Item {
    json!({"id": id, "level": "recommended", "ok": false, "title": title, "detail": detail, "fix": "Rode `mattloop apply`."})
}

fn diverge(id: &str, what: &str, detail: &str) -> Item {
    item(&format!("project.registry.{id}.apply"), &format!("{what} do mapa não bate com o nativo"), detail)
}

fn agents(project: &Path, out: &mut Vec<Item>) {
    for def in config::agents(project) {
        let file = project.join(format!(".claude/agents/{}.md", def.name));
        let stale = match std::fs::read_to_string(&file) {
            Err(_) => Some("não tem arquivo em .claude/agents/"),
            Ok(t) if t.contains(MARK) && t != def.render() => Some("tem arquivo gerado diferente do mapa"),
            Ok(_) => None,
        };
        if let Some(why) = stale {
            out.push(item(&format!("project.agent.{}.apply", def.name), &format!("Agente {} do mapa {why}", def.name),
                &format!("`agents.{}` em {} e o arquivo não batem.", def.name, config::FILE)));
        }
    }
}

fn why(owned: bool, file: &str) -> String {
    if owned { format!("Estava em `owned` e foi alterado à mão (ou removido) em {file}.") } else { format!("Ainda não está em {file}.") }
}

fn hooks(project: &Path, settings: &Value, out: &mut Vec<Item>) {
    let owned = config::owned(project, "hooks");
    for d in config::hooks(project) {
        let mine = owned.iter().any(|o| o["id"] == d.id.as_str());
        let idx = config::hook_index(settings, &d.event, d.matcher.as_deref(), &d.command);
        let edited = idx.is_some_and(|i| mine && settings["hooks"][d.event.as_str()][i] != d.entry());
        if idx.is_none() || edited {
            out.push(diverge(&format!("hooks.{}", d.id), &format!("Gancho {}", d.id), &why(mine, SETTINGS)));
        }
    }
}

fn guardrails(project: &Path, settings: &Value, out: &mut Vec<Item>) {
    let owned = config::owned(project, "permissions");
    let lacking: Vec<String> = config::guardrails(project)
        .into_iter()
        .filter(|(l, r)| !config::has_rule(settings, l, r))
        .map(|(l, r)| format!("{l}: {r}"))
        .collect();
    if !lacking.is_empty() {
        out.push(diverge("guardrails", "Guardrails", &format!("{}: {} (em {SETTINGS}).", why(!owned.is_empty(), "permissions"), lacking.join("; "))));
    }
}

fn mcp(project: &Path, out: &mut Vec<Item>) {
    let native = read_json(&project.join(MCP_FILE));
    let owned = config::owned(project, "mcp");
    for (name, def) in config::mcp_servers(project) {
        let mine = owned.iter().any(|o| o == name.as_str());
        let cur = &native["mcpServers"][name.as_str()];
        if cur.is_null() || (mine && *cur != def) {
            out.push(diverge(&format!("mcp.{name}"), &format!("Servidor MCP {name}"), &why(mine, MCP_FILE)));
        }
    }
}

fn map_loop(project: &Path, out: &mut Vec<Item>) {
    if let Some(w) = config::map_warning(project) {
        out.push(item("project.registry.map.readable", "Mapa ilegível", &w));
    }
    for (id, why) in config::loop_errors(project) {
        out.push(item(&format!("project.registry.loop.{id}.map"), &format!("Passo {id} do loop malformado"), &format!("{why}. Corrija em {}.", config::FILE)));
    }
}

/// O relatório do estado de agora: o que no mapa ainda não bate com o nativo.
fn report(project: &Path) -> Vec<Item> {
    let settings = read_json(&project.join(SETTINGS));
    let mut out = vec![];
    map_loop(project, &mut out);
    agents(project, &mut out);
    hooks(project, &settings, &mut out);
    guardrails(project, &settings, &mut out);
    mcp(project, &mut out);
    out
}

/// Grava o relatório no contrato (falha de gravação não derruba o comando).
pub(super) fn write(project: &Path) {
    let Some(path) = git::common_dir(project).map(|d| d.join("mattloop").join(FILE)) else { return };
    let _ = write_atomic(&path, &json!({"version": 1, "findings": report(project)}));
}
