mod base;
mod layers;
mod cycle;
mod config;

use layers::{analysis, devsync, doctor, flow, install, plugin, private, radar, registry, scan, setup};
use cycle::{hooks, session, stage};

use serde_json::Value;
use std::io::{Read, Write};

fn session_arg(args: &[String]) -> Option<&str> {
    args.iter().position(|a| a == "--session").and_then(|i| args.get(i + 1)).map(String::as_str)
}

/// Texto do próximo passo da sessão e a linha de estado (demanda e etapa).
fn describe(args: &[String]) -> (String, String) {
    let cwd = std::env::current_dir().unwrap_or_default();
    let (stage, slug) = session::resolve(&cwd, session_arg(args));
    let failure = base::marks::state_root(&cwd).zip(slug.as_deref()).and_then(|(r, s)| base::state::failure_of(&r, s));
    let line = match &failure {
        Some(reason) => format!("{} {} FRACASSO: {reason}", slug.as_deref().unwrap_or(""), stage.name()),
        None => format!("{} {}", slug.as_deref().unwrap_or("sem demanda"), stage.name()),
    };
    let text = match (&failure, slug.as_deref()) {
        (Some(reason), Some(s)) => hooks::failed_text(s, reason),
        _ => stage::text(&cwd, stage, slug.as_deref()),
    };
    let warning = base::marks::find_root(&cwd).and_then(|r| config::map_warning(&r));
    (line, warning.map_or(text.clone(), |w| format!("{w}\n{text}")))
}

/// `fullchico cancel <demanda>`: a demanda em fracasso deixa de travar as novas; a pasta dela fica como histórico.
fn cancel(args: &[String]) -> i32 {
    let cwd = std::env::current_dir().unwrap_or_default();
    let (Some(slug), Some(root)) = (args.first(), base::marks::state_root(&cwd)) else {
        eprintln!("uso: fullchico cancel <demanda> (dentro do repositório do projeto)");
        return 2;
    };
    if !base::marks::demands(&root).iter().any(|d| &d.slug == slug) {
        eprintln!("não existe a demanda {slug} em docs/specs/");
        return 2;
    }
    match base::state::cancel(&root, slug) {
        Ok(()) => {
            println!("demanda {slug} cancelada; a pasta fica como histórico. Recomece com uma demanda nova.");
            0
        }
        Err(e) => {
            eprintln!("{e}");
            2
        }
    }
}

fn run_hook(event: &str) {
    let mut input = String::new();
    let _ = std::io::stdin().read_to_string(&mut input);
    let Ok(payload) = serde_json::from_str::<Value>(&input) else { return };
    // Qualquer falha (inclusive pânico) sai 0 sem saída.
    let out = std::panic::catch_unwind(|| hooks::handle(event, &payload)).ok().flatten();
    if let Some(o) = out {
        let _ = writeln!(std::io::stdout(), "{o}");
    }
}

fn main() {
    std::panic::set_hook(Box::new(|_| {}));
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("status") => {
            let (line, text) = describe(&args[2..]);
            let _ = writeln!(std::io::stdout(), "{line}\n{text}");
        }
        Some("next") => {
            let _ = writeln!(std::io::stdout(), "{}", describe(&args[2..]).1);
        }
        Some("doctor") => std::process::exit(doctor::run(&args[2..])),
        Some("analyze") => std::process::exit(analysis::run(&args[2..])),
        Some("install") => std::process::exit(install::run(&args[2..])),
        Some("plugin") => std::process::exit(plugin::run(&args[2..])),
        Some("flow") => std::process::exit(flow::run(&args[2..])),
        Some("scan") => std::process::exit(scan::run(&args[2..])),
        Some("radar") => std::process::exit(radar::run(&args[2..])),
        Some("memory") => std::process::exit(cycle::memory::run(&args[2..])),
        Some("setup") => std::process::exit(setup::run(&args[2..])),
        Some("dev-sync") => std::process::exit(devsync::run(&args[2..])),
        Some("private-check") => std::process::exit(private::run(&args[2..])),
        Some("awake") => std::process::exit(base::awake::run(&args[2..])),
        Some("cancel") => std::process::exit(cancel(&args[2..])),
        Some("loop") => std::process::exit(registry::run_loop(&args[2..])),
        Some("registry") => std::process::exit(registry::run_registry(&args[2..])),
        Some("skills") => std::process::exit(registry::run_skills(&args[2..])),
        Some("apply") => std::process::exit(registry::run_apply(&args[2..])),
        Some("baseline") => {
            if let [root, slug, head] = &args[2..] {
                cycle::baseline::run(std::path::Path::new(root), slug, head);
            }
        }
        Some("hook") => run_hook(args.get(2).map(String::as_str).unwrap_or("")),
        None | Some("help" | "--help" | "-h") => {
            let _ = write!(std::io::stdout(), "{HELP}");
        }
        _ => {}
    }
}

const HELP: &str = "fullchico — o motor do ciclo do FullChico Harness

Subcomandos:
  setup     assistente de instalação: núcleo, dev-sync, install e doctor num passo só
  dev-sync  liga o fullchico vivo deste repositório num projeto
  status    demanda e etapa da sessão, com o próximo passo
  next      só o texto do próximo passo
  doctor    saúde do harness, da máquina e do projeto
  analyze   analisa o projeto e propõe a configuração
  install   instala as regras do harness no projeto
  plugin    liga ou desliga plugins e ferramentas do cinto
  flow      pauta e contrato do fluxo do Matt (camada 3)
  scan      pauta e contrato do scan do projeto (camada 3)
  radar     inventário de skills e ferramentas já existentes
  memory    memória do projeto (none, backup, dream-done)
  awake     mantém o Mac acordado: um período (3h, 90m), off ou status
  cancel    cancela uma demanda em fracasso (a pasta fica como histórico)
  loop      lista, registra e remove passos do loop
  registry  passos e agentes do projeto em .claude/fullchico-map.json
  skills    contexto do projeto para buscar skills e lista das skills do mapa
  apply     materializa os agentes em .claude/agents/
  baseline  grava o estado de partida de uma demanda
  private-check  confere uma pasta que vai a público (caminho, e-mail, termos privados)
  hook      gancho do Claude Code (evento no argumento, JSON no stdin)
";
