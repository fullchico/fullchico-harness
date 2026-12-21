//! `fullchico apply`: percorre os submódulos e materializa o que o mapa declara e o dono aceitou. Tudo ou nada no código de
//! saída: 1 se algum item foi recusado ou ficou sem aceite vigente; 0 se tudo aplicou ou nada foi declarado.
use super::{acceptance, map, submodules, Report};
use crate::config;
use std::path::Path;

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

/// Aplica o mapa (agentes em `.claude/agents/`, ganchos e guardrails em `.claude/settings.json`, MCP em `.mcp.json`);
/// falha (código 1) se algum item foi recusado ou ficou sem aceite. O que escrevemos no JSON nativo fica em `owned` no mapa.
pub fn run(root: &Path) -> i32 {
    let mut code = 0;
    let mut doc = match map::load(root) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    let before = doc.clone();
    let accepted = acceptance::load(root);
    let (mut shown, mut unaccepted) = (0, 0);
    for sub in submodules() {
        let applied = sub.apply(root, &mut doc, &accepted);
        unaccepted += applied.unaccepted;
        shown += show(applied.report, &mut code);
    }
    // espelha no Codex o que o Claude acabou de receber (o `owned` novo já está em `doc`)
    shown += show(super::super::codex::sync(root, &mut doc, &accepted), &mut code);
    shown += show(super::super::codex_contracts::sync_mcp(root, &mut doc), &mut code);
    if shown == 0 {
        println!("nada a aplicar: o mapa ({}) não declara agents, hooks, guardrails nem mcp.", config::FILE);
    }
    if doc != before {
        if let Err(e) = map::write(root, &doc) {
            eprintln!("{e}");
            code = 1;
        }
    }
    if code == 0 && unaccepted > 0 {
        eprintln!("{unaccepted} item(ns) declarado(s) sem aceite vigente do dono: o que passou foi aplicado, o resto espera `fullchico registry --save`.");
        code = 1;
    }
    code
}
