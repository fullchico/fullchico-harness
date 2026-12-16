//! O mapa do plugin (`.claude/fullchico-map.json`, no git): a leitura dos agentes e o que o registro compartilha.
use std::path::{Path, PathBuf};

mod artifacts;
mod registry;
pub(crate) use artifacts::{guardrails, has_rule, hook_index, hooks, mcp_servers, owned, rule_key, HookDef, HOOK_EVENTS, MCP_FILE, PERMISSION_LISTS, SETTINGS};
pub(crate) use registry::{agents, map_warning, valid_agent_name, AgentDef, MARK};

pub const FILE: &str = ".claude/fullchico-map.json";

pub fn path(root: &Path) -> PathBuf {
    root.join(FILE)
}
