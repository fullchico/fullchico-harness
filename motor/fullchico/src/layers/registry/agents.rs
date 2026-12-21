//! Agentes: `agents.<nome>` do mapa vira `.claude/agents/<nome>.md`, marcado como gerado (o arquivo sem a marca é do time).
use super::core::acceptance::{content_of, Accepted};
use super::core::check::{item, refused};
use super::core::{Applied, Item, Submodule};
use crate::config::{self, AgentDef, MARK};
use serde_json::Value;
use std::path::Path;

pub struct Agents;

/// Ferramentas internas do Claude Code que um subagente pode listar em `tools`.
/// Fonte: https://code.claude.com/docs/en/tools-reference (os nomes são "as strings exatas" de regras de permissão,
/// listas de ferramentas de subagente e matchers de hook); `Task` é o alias antigo de `Agent`, aceito pela página
/// https://code.claude.com/docs/en/sub-agents. `MultiEdit` não consta mais da tabela e é recusado.
const TOOLS: [&str; 55] = [
    "Agent", "Task", "Artifact", "AskUserQuestion", "Bash", "CronCreate", "CronDelete", "CronList", "Edit", "EndConversation",
    "EnterPlanMode", "EnterWorktree", "ExitPlanMode", "ExitWorktree", "Glob", "Grep", "ListAgents", "ListMcpResourcesTool",
    "ListPlugins", "ListSkills", "LSP", "Monitor", "NotebookEdit", "PowerShell", "propose_skills", "PushNotification", "Read",
    "ReadMcpResourceTool", "RemoteTrigger", "REPL", "ReportFindings", "ScheduleWakeup", "SearchPlugins", "SearchSkills",
    "SendFeedback", "SendMessage", "SendUserFile", "ShareOnboardingGuide", "Skill", "SubagentHandback", "SuggestPluginInstall",
    "SuggestSkills", "TaskCreate", "TaskGet", "TaskList", "TaskOutput", "TaskStop", "TaskUpdate", "TodoWrite", "ToolSearch",
    "WaitForMcpServers", "WebFetch", "WebSearch", "Workflow", "Write",
];

/// Parte `tools` em itens por vírgula, sem cortar dentro de parênteses (`Agent(worker, researcher)` é um item só).
fn split_tools(tools: &str) -> Vec<&str> {
    let (mut items, mut depth, mut from) = (vec![], 0i32, 0);
    for (i, c) in tools.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth == 0 => {
                items.push(tools[from..i].trim());
                from = i + 1;
            }
            _ => {}
        }
    }
    items.push(tools[from..].trim());
    items
}

/// Um item de `tools`: nome interno; `Agent(tipos)`/`Task(tipos)` (única ferramenta com especificador no `tools` de um
/// subagente: `Bash(...)` só vale em `disallowedTools`/`permissions`); `mcp__<servidor>__<ferramenta>` ou `mcp__<servidor>__*`.
fn valid_tool(item: &str) -> Result<(), String> {
    if let Some(mcp) = item.strip_prefix("mcp__") {
        return if !mcp.is_empty() && !mcp.contains(['(', ')', ',', ' ']) { Ok(()) } else { Err(format!("`{item}`: use `mcp__<servidor>__<ferramenta>` (ou `mcp__<servidor>__*`)")) };
    }
    let (name, spec) = item.split_once('(').map_or((item, None), |(n, r)| (n, Some(r)));
    if name.is_empty() && spec.is_none() {
        return Err("item vazio na lista (vírgula sobrando)".into());
    }
    if !TOOLS.contains(&name) {
        return Err(format!("`{name}` não é uma ferramenta do Claude Code (os nomes são exatos, com maiúsculas: Read, Grep, Bash, ...)"));
    }
    match spec {
        None => Ok(()),
        Some(r) if matches!(name, "Agent" | "Task") && r.len() > 1 && r.ends_with(')') && !r[..r.len() - 1].contains(['(', ')']) => Ok(()),
        Some(_) => Err(format!("`{item}`: só `Agent(tipos)` leva especificador em `tools`; para restringir `{name}` use `permissions.deny`")),
    }
}

/// A regra de `name`/`description`/`model`/`tools` de um agente, sobre os valores já lidos (do mapa ou do `AgentDef`).
fn check_fields(name: &str, description: &str, model: Option<&str>, tools: Option<&str>) -> Result<(), String> {
    if !config::valid_agent_name(name) {
        return Err(format!("{name}: nome inválido (sem `:`, `/` ou `.`, e não começa com `-`); não gerei"));
    }
    if description.trim().is_empty() {
        return Err(format!("{name}: sem `description` no mapa; não gerei"));
    }
    if model.is_some_and(|m| m.to_ascii_lowercase().contains("opus")) {
        return Err(format!("{name}: `model: {}` recusado: regra do harness, subagente nunca sobe para o Opus (use sonnet ou haiku); não gerei", model.unwrap_or_default()));
    }
    if let Some(tools) = tools.filter(|t| !t.trim().is_empty()) {
        for item in split_tools(tools) {
            valid_tool(item).map_err(|why| format!("{name}: `tools` inválido: {why}; não gerei"))?;
        }
    }
    Ok(())
}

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

/// As skills do `skills:` do agente que o Claude Code não vai pré-carregar: ausentes em `.claude/skills/` ou com
/// `disable-model-invocation: true` (a doc oficial: "can't be preloaded"; ele só pula e loga no debug).
fn unloadable_skills(root: &Path, def: &AgentDef) -> Vec<String> {
    def.skills
        .iter()
        .filter(|n| match std::fs::read_to_string(root.join(format!(".claude/skills/{n}/SKILL.md"))) {
            Ok(t) => t.lines().any(|l| l.trim().replace(' ', "") == "disable-model-invocation:true"),
            Err(_) => true,
        })
        .cloned()
        .collect()
}

fn apply_one(root: &Path, map: &Value, def: &AgentDef) -> Result<String, String> {
    Agents.validate(root, map, &def.name)?;
    let skipped = unloadable_skills(root, def);
    let warn = if skipped.is_empty() {
        String::new()
    } else {
        format!(" — aviso: as skills {} não serão pré-carregadas (ausentes em .claude/skills/ ou com disable-model-invocation); o agente roda sem elas", skipped.iter().map(|n| format!("`{n}`")).collect::<Vec<_>>().join(", "))
    };
    let file = root.join(format!(".claude/agents/{}.md", def.name));
    let text = def.render();
    let write = |verb: &str| -> Result<String, String> {
        std::fs::create_dir_all(file.parent().unwrap_or(root)).map_err(|e| e.to_string())?;
        std::fs::write(&file, &text).map_err(|e| format!("{}: não consegui gravar {}: {e}", def.name, file.display()))?;
        Ok(format!("{}: {verb} (.claude/agents/{}.md){warn}", def.name, def.name))
    };
    match action(&file, &text) {
        Action::Create => write("criado"),
        Action::Update => write("atualizado"),
        Action::Same => Ok(format!("{}: sem mudança{warn}", def.name)),
        Action::Team => Ok(format!("{}: não toquei, o arquivo .claude/agents/{}.md é do time (sem a marca de gerado)", def.name, def.name)),
    }
}

impl Submodule for Agents {
    fn kind(&self) -> &'static str {
        "agents"
    }

    fn content_of(&self, map: &Value, name: &str) -> Value {
        map["agents"][name].clone()
    }

    fn validate(&self, _root: &Path, map: &Value, name: &str) -> Result<(), String> {
        let a = &map["agents"][name];
        let tools = a["tools"].as_str().map(String::from).or_else(|| a["tools"].as_array().map(|l| l.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", ")));
        check_fields(name, a["description"].as_str().unwrap_or_default(), a["model"].as_str(), tools.as_deref())
    }

    fn apply(&self, root: &Path, map: &mut Value, accepted: &Accepted) -> Applied {
        let (mut report, mut unaccepted) = (vec![], 0);
        for def in &config::agents(root) {
            let id = format!("agents.{}", def.name);
            match accepted.check(&id, &content_of(map, &id)).warning(&id) {
                None => match apply_one(root, map, def) {
                    Ok(message) => {
                        report.push(Ok(message));
                        if def.tools.is_some() || def.model.is_some() || !def.skills.is_empty() {
                            report.push(Ok(format!("{}: tools, model e skills do Claude não são copiados como restrições do Codex; use codex.model para o modelo", def.name)));
                        }
                        report.push(super::codex_contracts::agent(root, &def.name, &def.description, &def.instructions, map["agents"][&def.name]["codex"]["model"].as_str()));
                    }
                    Err(err) => report.push(Err(err)),
                },
                Some(why) => {
                    unaccepted += 1;
                    report.push(Ok(why));
                }
            }
        }
        Applied::new(report, unaccepted)
    }

    fn check(&self, root: &Path, _settings: &Value) -> Vec<Item> {
        let mut out = vec![];
        for def in config::agents(root) {
            if let Err(why) = check_fields(&def.name, &def.description, def.model.as_deref(), def.tools.as_deref()) {
                out.push(refused(&format!("project.agent.{}.invalid", def.name), &format!("Agente {} do mapa seria recusado", def.name), &why));
                continue;
            }
            let file = root.join(format!(".claude/agents/{}.md", def.name));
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
        out
    }
}
