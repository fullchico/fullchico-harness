//! Doctor (camada 2): saúde do harness. Lê a máquina e o projeto só para dizer se o plugin e o que ele instala estão no lugar
//! (plugin e dependências, regras do `install`, artefatos nativos, conferência do registro, restos da v5) e lista achados com o
//! que fazer. Não escreve nada: o levantamento do projeto (`analysis.json`, grafo) é do comando `analyze`.
mod agents;
mod belt;
mod legacy;
mod check;
mod memory;
mod remnants;
mod updates;

use super::install;
use crate::base::finding::{exit_code, render, run_all, Collector};

/// Os coletores, em ordem. Um coletor novo de saúde entra aqui, com `fn collect(project: &Path) -> Vec<Finding>`.
const COLLECTORS: &[Collector] = &[belt::collect, legacy::collect, remnants::collect, updates::collect, agents::collect, check::collect, memory::collect];

/// Os achados do doctor em `dir` e só as linhas do núcleo travado (usados pelo `setup`).
pub(crate) fn findings(dir: &std::path::Path) -> Vec<crate::base::finding::Finding> {
    run_all(COLLECTORS, dir)
}

pub(crate) fn core_findings(dir: &std::path::Path) -> Vec<crate::base::finding::Finding> {
    belt::core_lines(dir)
}

/// `fullchico doctor [pasta] [--json] [--fix]` (`--fix` é apelido de `fullchico install`); devolve o código de saída (1 se algum obrigatório falhou).
pub fn run(args: &[String]) -> i32 {
    let json = args.iter().any(|a| a == "--json");
    let dir = args.iter().find(|a| !a.starts_with("--")).map(Into::into).unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
    if args.iter().any(|a| a == "--fix") {
        eprintln!("aviso: `doctor --fix` virou `fullchico install`; o apelido continua por um tempo, use `fullchico install`.");
        if install::run(std::slice::from_ref(&dir.to_string_lossy().into_owned())) != 0 {
            return 1;
        }
    }
    let findings = run_all(COLLECTORS, &dir);
    let text = if json { serde_json::to_string_pretty(&findings).unwrap_or_default() } else { render(&findings) };
    println!("{}", text.trim_end());
    exit_code(&findings)
}
