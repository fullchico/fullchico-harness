//! Registro (camada 5): os passos do loop e os agentes do projeto no mapa `.claude/fc.json`.
//! `mattloop loop` lista/registra/remove passos; `mattloop apply` materializa os agentes em `.claude/agents/`.
use crate::base::git;
use crate::base::json::{load_strict, write_atomic};
use crate::config::{self, Run, STAGES};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

mod acceptance;
mod apply;
mod check;
mod guardrails;
mod hooks;
mod mcp;

/// O relato de um artefato no `apply`: uma linha por item, `Err` para o que foi recusado.
type Report = Vec<Result<String, String>>;

fn project_root() -> PathBuf {
    let cwd = std::env::current_dir().unwrap_or_default();
    git::toplevel(&cwd).unwrap_or(cwd)
}

/// `mattloop apply`; devolve o código de saída.
pub fn run_apply(_args: &[String]) -> i32 {
    apply::run(&project_root())
}

/// `mattloop registry --save`; devolve o código de saída.
pub fn run_registry(args: &[String]) -> i32 {
    acceptance::run(&project_root(), args)
}

/// Passos que o ciclo do Matt já garante: `implement-spec` roda `tdd` e `code-review`.
const CYCLE_GUARANTEES: [&str; 3] = ["tdd", "code-review", "implement-spec"];

fn usage() -> i32 {
    eprintln!(
        "uso: mattloop loop [add <id> --stage <{}> --agent <nome>|--skill <nome> [--suggest|--block] | remove <id>]",
        STAGES.join("|")
    );
    2
}

fn describe(s: &config::Step) -> String {
    let run = match &s.run {
        Run::Agent(n) => format!("agent:{n}"),
        Run::Skill(n) => format!("skill:{n}"),
    };
    format!("{}  {}  {run}  {}  {}", s.id, s.stage, if s.enforce { "enforce" } else { "opcional" }, s.on_findings)
}

fn list(root: &Path) -> i32 {
    if let Some(w) = config::map_warning(root) {
        println!("{w}");
    }
    for (id, why) in config::loop_errors(root) {
        println!("{id}  erro: {why}");
    }
    match config::loop_steps(root) {
        None => println!("sem `loop` no mapa: vale o passo padrão audit (fechamento, skill ponytail-audit, enforce)"),
        Some(steps) if steps.is_empty() => println!("loop vazio: nenhum passo exigido"),
        Some(steps) => steps.iter().for_each(|s| println!("{}", describe(s))),
    }
    println!("garantias do ciclo do Matt (embutidas, não proponha duplicado): tdd, code-review (implement-spec roda os dois)");
    0
}

/// Os argumentos de `loop add`: `id`, etapa, execução (`agent`/`skill`) e o que fazer com os achados.
struct Add {
    id: String,
    stage: String,
    run: Value,
    on_findings: &'static str,
}

impl Add {
    /// O passo como fica no `loop` do mapa (é o que o dono aceita).
    fn step(&self) -> Value {
        json!({"id": self.id, "stage": self.stage, "run": self.run, "enforce": true, "on_findings": self.on_findings})
    }
}

fn parse_add(args: &[&str]) -> Option<Add> {
    let (mut id, mut stage, mut agent, mut skill, mut findings) = (None, None, None, None, None);
    let mut it = args.iter().copied();
    while let Some(a) = it.next() {
        match a {
            "--stage" => stage = Some(it.next()?),
            "--agent" => agent = Some(it.next()?),
            "--skill" => skill = Some(it.next()?),
            "--suggest" | "--block" if findings.is_none() => findings = Some(if a == "--suggest" { "suggest" } else { "block" }),
            _ if a.starts_with('-') => return None,
            _ if id.is_none() => id = Some(a),
            _ => return None,
        }
    }
    let run = match (agent, skill) {
        (Some(a), None) if !a.is_empty() && !a.starts_with('-') => json!({"agent": a}),
        (None, Some(s)) if !s.is_empty() && !s.starts_with('-') => json!({"skill": s}),
        _ => return None,
    };
    let stage = stage.filter(|s| STAGES.contains(s))?;
    Some(Add { id: id.filter(|i| !i.is_empty())?.into(), stage: stage.into(), run, on_findings: findings.unwrap_or("suggest") })
}

/// Grava o passo no `loop` do mapa (cria a chave se falta), preservando o resto; tudo ou nada.
fn add(root: &Path, add: Add) -> Result<(), String> {
    let file = config::path(root);
    let mut doc = load_strict(&file)?;
    let first = !doc["loop"].is_array();
    if first {
        doc["loop"] = json!([]);
    }
    let steps = doc["loop"].as_array_mut().ok_or("loop inválido")?;
    if steps.iter().any(|s| s["id"] == add.id.as_str()) {
        return Err(format!("o passo {} já existe; remova antes (`mattloop loop remove {}`)", add.id, add.id));
    }
    steps.push(add.step());
    if doc["version"].is_null() {
        doc["version"] = json!(1);
    }
    write_atomic(&file, &doc)?;
    if first {
        println!("loop criado no mapa: o passo padrão audit deixa de valer; para mantê-lo: mattloop loop add audit --stage fechamento --skill ponytail-audit");
    }
    Ok(())
}

fn remove(root: &Path, id: &str) -> Result<(), String> {
    let file = config::path(root);
    let mut doc = load_strict(&file)?;
    let steps = doc["loop"].as_array_mut().ok_or_else(|| format!("não há passo {id} no mapa"))?;
    let before = steps.len();
    steps.retain(|s| s["id"] != id);
    if steps.len() == before {
        return Err(format!("não há passo {id} no mapa"));
    }
    write_atomic(&file, &doc)
}

/// Aviso (não erro) quando o agente do passo não está no mapa nem em `.claude/agents/`.
fn warn_unknown_agent(root: &Path, add: &Add) {
    let Some(name) = add.run["agent"].as_str() else { return };
    let known = config::agents(root).iter().any(|a| a.name == name) || root.join(format!(".claude/agents/{name}.md")).is_file();
    if !known {
        eprintln!("aviso: o agente {name} não está em `agents` do mapa nem em .claude/agents/; sem ele o passo nunca será seguido.");
    }
}

/// `mattloop loop [add ... | remove <id>]`; devolve o código de saída. O loop é do time: sempre o mapa do projeto.
pub fn run_loop(args: &[String]) -> i32 {
    let root = project_root();
    let args: Vec<&str> = args.iter().map(String::as_str).filter(|a| *a != "--project").collect();
    let result = match args.as_slice() {
        [] => return list(&root),
        ["add", rest @ ..] => {
            let Some(a) = parse_add(rest) else { return usage() };
            // Passo de skill nunca passa por veredito: block não teria como valer.
            if a.run["skill"].is_string() && a.on_findings == "block" {
                eprintln!("block só vale para passo de agente (precisa de VERDICT)");
                return 2;
            }
            if let Some(skill) = a.run["skill"].as_str().map(|s| s.rsplit(':').next().unwrap_or(s)).filter(|s| CYCLE_GUARANTEES.contains(s)) {
                eprintln!("a skill {skill} já é garantida: isto o ciclo do Matt já garante (implement-spec roda tdd e code-review); não registre duplicado");
                return 2;
            }
            let id = format!("loop.{}", a.id);
            if let Some(why) = acceptance::load(&root).check(&id, &a.step()).warning(&id) {
                eprintln!("{why}; grave a decisão com `mattloop registry --save` (com `content`) e repita");
                return 1;
            }
            warn_unknown_agent(&root, &a);
            add(&root, a)
        }
        ["remove", id] if !id.starts_with('-') => remove(&root, id),
        _ => return usage(),
    };
    match result {
        Ok(()) => {
            check::write(&root);
            list(&root)
        }
        Err(e) => {
            eprintln!("{e}");
            1
        }
    }
}
