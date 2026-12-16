mod base;
mod config;
mod layers;

use layers::{analysis, devsync, doctor, private, registry};

use serde_json::Value;
use std::io::{Read, Write};

/// `fullchico hook rtk`: o único gancho do plugin (reescreve comandos Bash pelo rtk). Qualquer falha sai 0 sem saída.
fn run_hook(event: &str) {
    let mut input = String::new();
    let _ = std::io::stdin().read_to_string(&mut input);
    let Ok(payload) = serde_json::from_str::<Value>(&input) else { return };
    let out = std::panic::catch_unwind(|| if event == "rtk" { base::rtk::run(&payload) } else { None }).ok().flatten();
    if let Some(o) = out {
        let _ = writeln!(std::io::stdout(), "{o}");
    }
}

fn main() {
    std::panic::set_hook(Box::new(|_| {}));
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("doctor") => std::process::exit(doctor::run(&args[2..])),
        Some("analyze") => std::process::exit(analysis::run(&args[2..])),
        Some("dev-sync") => std::process::exit(devsync::run(&args[2..])),
        Some("private-check") => std::process::exit(private::run(&args[2..])),
        Some("registry") => std::process::exit(registry::run_registry(&args[2..])),
        Some("skills") => std::process::exit(registry::run_skills(&args[2..])),
        Some("add") => std::process::exit(registry::run_add(&args[2..])),
        Some("remove") => std::process::exit(registry::run_remove(&args[2..])),
        Some("apply") => std::process::exit(registry::run_apply(&args[2..])),
        Some("hook") => run_hook(args.get(2).map(String::as_str).unwrap_or("")),
        None | Some("help" | "--help" | "-h") => {
            let _ = write!(std::io::stdout(), "{HELP}");
        }
        Some(other) => {
            eprintln!("fullchico: subcomando desconhecido `{other}`; rode `fullchico help`");
            std::process::exit(2);
        }
    }
}

const HELP: &str = "fullchico — instalador e maker do FullChico Harness

Subcomandos:
  registry  grava o aceite do dono (`registry --save`, JSON no stdin)
  add       grava uma peça (hook, guardrail, agent, mcp, skill): mapa, aceite e arquivos nativos num comando
  remove    tira uma peça do mapa e dos arquivos nativos que o motor escreveu
  apply     materializa o mapa (.claude/fullchico-map.json) em agentes, ganchos, guardrails, MCP e skills nativos
  skills    contexto do projeto para buscar skills e lista das skills do mapa
  analyze   stack, sinais e scripts do projeto
  doctor    ponytail, skills do Matt, rtk, settings e o mapa do projeto
  dev-sync  liga o fullchico vivo deste repositório num projeto
  private-check  confere uma pasta que vai a público (caminho, e-mail, termos privados)
  hook      gancho do Claude Code (`hook rtk`, JSON no stdin)
";
