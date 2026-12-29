//! Registro: agentes, ganchos, guardrails, MCP e skills do projeto no mapa `.claude/fullchico-map.json`.
//! `fullchico registry --save` grava o aceite do dono; `fullchico apply` materializa o aceito em arquivos nativos.
use crate::base::git;
use std::path::PathBuf;

mod add;
mod agents;
mod codex;
mod codex_contracts;
mod codex_setup;
pub(crate) mod core;
mod gates;
mod guardrails;
mod hooks;
mod mcp;
mod remove;
mod skills;

/// Raiz do projeto: `FULLCHICO_ROOT` quando dado (qualquer pasta, com ou sem Git); senão a raiz Git de onde roda.
fn project_root() -> PathBuf {
    if let Some(dir) = std::env::var_os("FULLCHICO_ROOT").filter(|d| !d.is_empty()) {
        let dir = PathBuf::from(dir);
        return dir.canonicalize().unwrap_or(dir);
    }
    let cwd = std::env::current_dir().unwrap_or_default();
    git::toplevel(&cwd).unwrap_or(cwd)
}

/// `fullchico apply`; devolve o código de saída.
pub fn run_apply(_args: &[String]) -> i32 {
    self::core::apply::run(&project_root())
}

/// `fullchico skills context|list`; devolve o código de saída.
pub fn run_skills(args: &[String]) -> i32 {
    skills::run(&project_root(), args)
}

/// `fullchico registry --save`; devolve o código de saída.
pub fn run_registry(args: &[String]) -> i32 {
    self::core::acceptance::run(&project_root(), args)
}

/// `fullchico add <peça>`; devolve o código de saída.
pub fn run_add(args: &[String]) -> i32 {
    add::run(&project_root(), args)
}

/// `fullchico remove <peça>`; devolve o código de saída.
pub fn run_remove(args: &[String]) -> i32 {
    remove::run(&project_root(), args)
}

pub fn run_codex(args: &[String]) -> i32 {
    codex_setup::run(&project_root(), args)
}
