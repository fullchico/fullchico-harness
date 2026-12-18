//! Doctor: o que o plugin precisa para configurar o projeto. O mínimo do Matt (obrigatório), find-skills e ponytail (recomendados), o rtk na máquina,
//! o `.claude/settings.json` legível e o mapa (cada gancho com programa que existe, cada agente válido). Não escreve nada.
use crate::base::finding::{exit_code, render, run_all, Finding, Level};
use crate::base::json::{load_strict, read_json};
use crate::base::{exec, git};
use crate::config::SETTINGS;
use crate::layers::registry::core::check as registry_check;
use std::path::Path;

/// O mínimo do Matt: a entrevista e o glossário/ADR (a `grill-with-docs` só chama as duas).
const MATT_MIN: [&str; 2] = ["grilling", "domain-modeling"];

/// A skill `name` está no projeto (`.claude/skills/` ou `.agents/skills/`)? O que mora só na pasta do usuário não conta: tudo vive no projeto.
fn has_skill(dir: &Path, name: &str) -> bool {
    [".claude/skills", ".agents/skills"].iter().any(|d| dir.join(d).join(name).join("SKILL.md").is_file())
}

/// Tudo de `names` está instalado, ou o plugin `prefix@*` está ligado em `enabledPlugins` do projeto?
fn installed(dir: &Path, names: &[&str], prefix: &str) -> bool {
    if names.iter().all(|n| has_skill(dir, n)) {
        return true;
    }
    [".claude/settings.json", ".claude/settings.local.json"].iter().any(|f| {
        read_json(&dir.join(f))["enabledPlugins"]
            .as_object()
            .is_some_and(|m| m.iter().any(|(k, v)| k.starts_with(prefix) && v.as_bool() == Some(true)))
    })
}

fn machine() -> Vec<Finding> {
    let rtk = exec::on_path("rtk");
    vec![Finding::new("machine.rtk", Level::Recommended, rtk, "rtk no PATH", "o gancho `hook rtk` reescreve os comandos Bash por ele", "Instale o rtk (https://github.com/rtk-ai/rtk).")]
}

fn project(dir: &Path) -> Vec<Finding> {
    if git::toplevel(dir).is_none() {
        return vec![Finding::new("project.not-git", Level::Info, false, "Pasta fora de um repositório Git",
            "os checks do projeto só valem dentro de um repositório", "Rode `git init` ou aponte para a raiz do projeto.")];
    }
    let (matt, find, ponytail) = (installed(dir, &MATT_MIN, "mattpocock-skills@"), installed(dir, &["find-skills"], "find-skills@"), installed(dir, &["ponytail"], "ponytail@"));
    let mut out = vec![
        Finding::new("project.matt-skills", Level::Required, matt, "Skills do Matt (mínimo: grilling e domain-modeling)",
            if matt { "instaladas no projeto, ou plugin ligado" } else { "falta `grilling` ou `domain-modeling` em .claude/skills/ ou .agents/skills/ do projeto, e o plugin não está ligado" },
            "DISABLE_TELEMETRY=1 npx -y skills@latest add mattpocock/skills --skill grilling --skill domain-modeling --skill grill-with-docs -a claude-code -a codex -y"),
        Finding::new("project.find-skills", Level::Recommended, find, "find-skills (achar outras skills)",
            if find { "instalada" } else { "sem `find-skills` em .claude/skills/ nem .agents/skills/ do projeto" },
            "DISABLE_TELEMETRY=1 npx -y skills@latest add https://github.com/vercel-labs/skills --skill find-skills -a claude-code -a codex -y"),
        Finding::new("project.ponytail", Level::Required, ponytail, "Ponytail (economia de tokens)",
            if ponytail { "instalado" } else { "não instalado no projeto" },
            "DISABLE_TELEMETRY=1 npx -y skills@latest add https://github.com/dietrichgebert/ponytail --skill ponytail -a claude-code -a codex -y"),
    ];
    // cada skill do mínimo vale para Claude Code (`.claude/skills/`) e Codex (`.agents/skills/`): o `npx skills` grava nas duas
    let half: Vec<&str> = ["grilling", "domain-modeling", "grill-with-docs", "find-skills", "ponytail"]
        .into_iter()
        .filter(|n| {
            let (c, a) = (dir.join(".claude/skills").join(n).join("SKILL.md").is_file(), dir.join(".agents/skills").join(n).join("SKILL.md").is_file());
            c != a
        })
        .collect();
    out.push(Finding::new("project.skills-both-agents", Level::Recommended, half.is_empty(), "Skills do mínimo nas duas pastas (Claude Code e Codex)",
        &if half.is_empty() { "nenhuma skill só numa das pastas".to_string() } else { format!("só numa das pastas: {}", half.join(", ")) },
        "Rode de novo o comando de instalação da skill (`npx skills add ... -a claude-code -a codex -y`): ele grava em `.agents/skills/` e liga em `.claude/skills/`."));
    match load_strict(&dir.join(SETTINGS)) {
        Ok(_) => out.push(Finding::new("project.settings", Level::Required, true, ".claude/settings.json legível", "", "")),
        Err(why) => out.push(Finding::new("project.settings", Level::Required, false, ".claude/settings.json ilegível", &why, "Corrija o JSON do arquivo.")),
    }
    out.extend(map(dir));
    out
}

/// O que o mapa declara e o nativo não cumpre: gancho sem programa, agente inválido, arquivo fora do mapa (o relatório do registro).
fn map(dir: &Path) -> Vec<Finding> {
    let level = |s: &str| match s {
        "required" => Level::Required,
        "info" => Level::Info,
        _ => Level::Recommended,
    };
    let s = |f: &serde_json::Value, k: &str| f[k].as_str().unwrap_or("").to_string();
    registry_check::report(dir)
        .iter()
        .filter(|f| f["ok"].as_bool() == Some(false) && f["id"].is_string())
        .map(|f| Finding::new(&s(f, "id"), level(f["level"].as_str().unwrap_or("")), false, &s(f, "title"), &s(f, "detail"), &s(f, "fix")))
        .collect()
}

fn collect(dir: &Path) -> Vec<Finding> {
    let mut out = machine();
    out.extend(project(dir));
    out
}

/// `fullchico doctor [pasta] [--json]`; devolve o código de saída (1 se algum obrigatório falhou).
pub fn run(args: &[String]) -> i32 {
    let json = args.iter().any(|a| a == "--json");
    let dir = args.iter().find(|a| !a.starts_with("--")).map(Into::into).unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
    let findings = run_all(&[collect], &dir);
    let text = if json { serde_json::to_string_pretty(&findings).unwrap_or_default() } else { render(&findings) };
    println!("{}", text.trim_end());
    exit_code(&findings)
}
