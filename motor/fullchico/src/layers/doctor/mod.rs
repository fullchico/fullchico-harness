//! Doctor: o que o plugin precisa para configurar o projeto. Ponytail e as skills do Matt no projeto, o rtk na máquina,
//! o `.claude/settings.json` legível e o mapa (cada gancho com programa que existe, cada agente válido). Não escreve nada.
use crate::base::finding::{exit_code, render, run_all, Finding, Level};
use crate::base::json::{load_strict, read_json};
use crate::base::{exec, git};
use crate::config::SETTINGS;
use crate::layers::registry::core::check as registry_check;
use std::path::Path;

/// Skill do Matt que marca a instalação do conjunto dele (o `npx skills add mattpocock/skills` traz todas).
const MATT_SKILLS: [&str; 2] = ["grilling", "setup-matt-pocock-skills"];

/// A skill `name` está no projeto (`.claude/skills/` ou `.agents/skills/`) ou como plugin `prefix@*` ligado em `enabledPlugins`?
fn in_project(dir: &Path, names: &[&str], prefix: &str) -> bool {
    let dirs = [".claude/skills", ".agents/skills"];
    if dirs.iter().any(|d| names.iter().any(|n| dir.join(d).join(n).join("SKILL.md").is_file())) {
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
    let (ponytail, matt) = (in_project(dir, &["ponytail"], "ponytail@"), in_project(dir, &MATT_SKILLS, "mattpocock-skills@"));
    let mut out = vec![
        Finding::new("project.ponytail", Level::Required, ponytail, "Ponytail no projeto",
            if ponytail { "skill ou plugin ligado" } else { "sem `ponytail` em .claude/skills/, .agents/skills/ nem plugin ligado" },
            "DISABLE_TELEMETRY=1 npx -y skills@latest add DietrichGebert/ponytail --skill ponytail -a claude-code -a codex -y"),
        Finding::new("project.matt-skills", Level::Required, matt, "Skills do Matt no projeto",
            if matt { "skill ou plugin ligado" } else { "sem as skills do Matt em .claude/skills/, .agents/skills/ nem plugin ligado" },
            "DISABLE_TELEMETRY=1 npx -y skills@latest add mattpocock/skills --skill grilling --skill domain-modeling --skill setup-matt-pocock-skills -a claude-code -a codex -y"),
    ];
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
