//! O mapa do plugin (`.claude/fullchico-map.json`, no git): só a leitura do registro (`loop` e `agents`).
use std::path::{Path, PathBuf};

mod artifacts;
mod registry;
pub(crate) use artifacts::{guardrails, has_rule, hook_index, hooks, mcp_servers, owned, rule_key, HookDef, HOOK_EVENTS, MCP_FILE, PERMISSION_LISTS, SETTINGS};
pub(crate) use registry::{agents, loop_errors, loop_steps, map_warning, valid_agent_name, AgentDef, Run, Step, MARK, STAGES};

pub const FILE: &str = ".claude/fullchico-map.json";

pub fn path(root: &Path) -> PathBuf {
    root.join(FILE)
}
