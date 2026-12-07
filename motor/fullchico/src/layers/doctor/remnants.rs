//! Restos da v5 e do que saiu do cinto: o que `fullchico install --fresh` tira (os do projeto). Só lê.
use crate::base::paths::shown;
use crate::base::bridge::V5_PLUGINS;
use crate::base::json::{home, read_json};
use crate::base::finding::{Finding, Level};
use crate::base::git;
use crate::layers::install::detect_v5;
use std::path::Path;

pub fn collect(project: &Path) -> Vec<Finding> {
    let mut out = plugins(project, "project", &project.join(".claude/settings.json"), "no settings do projeto");
    out.extend(plugins(project, "machine", &home().join(".claude/settings.json"), "em ~/.claude/settings.json"));
    out.extend(memory(project));
    out.extend(files(project));
    out
}

/// Plugins da v5 em `enabledPlugins`: ligados conflitam com o ciclo (required); desligados só constam (info).
fn plugins(project: &Path, scope: &str, file: &Path, label: &str) -> Vec<Finding> {
    let settings = read_json(file);
    let Some(map) = settings["enabledPlugins"].as_object() else { return vec![] };
    let mut out = vec![];
    for (key, value) in map {
        let Some(prefix) = V5_PLUGINS.iter().find(|p| key.starts_with(**p)) else { continue };
        let on = value.as_bool() == Some(true);
        let level = if on { Level::Required } else { Level::Info };
        let name = prefix.trim_end_matches('@');
        let origin = if name == "superpowers" { "Fora das ferramentas do harness" } else { "Resto da v5" };
        let shown_file = shown(project, file);
        let detail = format!(
            "`{key}` {} {label} ({shown_file}); {}",
            if on { "ativo" } else { "instalado mas desligado" },
            match (on, name == "superpowers") {
                (true, _) => "conflita com o ciclo",
                (false, true) => "não conflita, mas está fora das ferramentas do harness",
                (false, false) => "não conflita, mas é resto da v5",
            }
        );
        out.push(Finding::new(&format!("{scope}.v5-plugin-{name}"), level, false, &format!("{origin}: plugin {key}"),
            &detail, &if scope == "project" { "Rode `fullchico install --fresh` (mostra o plano; `--yes` executa).".to_string() } else { format!("Remova `{key}` de {shown_file} (é da máquina; o `--fresh` mexe só no projeto).") }));
    }
    out
}

fn memory(project: &Path) -> Vec<Finding> {
    let Some(dir) = git::common_dir(project).map(|d| d.join("harness-memory")).filter(|d| d.exists()) else { return vec![] };
    vec![Finding::new("project.v5-memory", Level::Recommended, false, "Resto da v5: harness-memory",
        &format!("existe {}", shown(project, &dir)), "Rode `fullchico install --fresh` (mostra o plano; `--yes` executa).")]
}

/// O resto da v5 que não é plugin nem memória: configuração, blocos nos CLAUDE.md/AGENTS.md, Codex e demanda aberta.
fn files(project: &Path) -> Vec<Finding> {
    let items: Vec<String> = detect_v5(project).into_iter().filter(|i| !i.path.ends_with("harness-memory")).map(|i| i.what).collect();
    if items.is_empty() {
        return vec![];
    }
    vec![Finding::new("project.v5-files", Level::Recommended, false, "Resto da v5: arquivos do harness antigo",
        &format!("existem: {}", items.join("; ")), "Rode `fullchico install --fresh` (mostra o plano; `--yes` executa).")]
}
