use super::{
    codex_contracts,
    core::{apply, Report},
};
use crate::base::json::{load_strict, write_text_atomic};
use serde::Deserialize;
use std::{fs, path::Path};

const SKILL: &str =
    include_str!("../../../../../plugins/fullchico/skills/fullchico-codex/SKILL.md");
const POLICY: &str =
    include_str!("../../../../../plugins/fullchico/skills/fullchico-codex/agents/openai.yaml");

pub fn run(root: &Path, args: &[String]) -> i32 {
    let result = match args {
        [mode, dir] if mode == "install" => install(Path::new(dir)),
        [] => scan(root, false),
        [flag] if flag == "--apply" => {
            let code = apply::run(root);
            return code.max(show(scan(root, true)));
        }
        _ => {
            eprintln!("uso: fullchico codex [--apply | install <pasta-de-skills>]");
            return 2;
        }
    };
    show(result)
}

fn show(report: Report) -> i32 {
    let mut code = 0;
    for item in report {
        match item {
            Ok(message) => println!("{message}"),
            Err(err) => {
                eprintln!("{err}");
                code = 1;
            }
        }
    }
    code
}

fn install(dir: &Path) -> Report {
    let dest = dir.join("fullchico-codex");
    [
        (dest.join("SKILL.md"), SKILL),
        (dest.join("agents/openai.yaml"), POLICY),
    ]
    .into_iter()
    .map(|(file, content)| {
        write_text_atomic(&file, content).map(|()| format!("instalado: {}", file.display()))
    })
    .collect()
}

#[derive(Deserialize)]
struct AgentHeader {
    name: String,
    description: String,
}

fn import_agent(root: &Path, file: &Path) -> Result<String, String> {
    let text = fs::read_to_string(file).map_err(|err| err.to_string())?;
    let mut lines = text.lines();
    if lines.next() != Some("---") {
        return Err(format!("{}: frontmatter ausente", file.display()));
    }
    let mut header = Vec::new();
    loop {
        match lines.next() {
            Some("---") => break,
            Some(line) => header.push(line),
            None => return Err(format!("{}: frontmatter incompleto", file.display())),
        }
    }
    let parsed: AgentHeader = serde_yaml::from_str(&header.join("\n")).map_err(|_| {
        format!(
            "{}: frontmatter sem name ou description válidos",
            file.display()
        )
    })?;
    if !crate::config::valid_agent_name(&parsed.name) || parsed.description.trim().is_empty() {
        return Err(format!("{}: nome ou descrição inválidos", file.display()));
    }
    let dest = root.join(format!(".codex/agents/{}.toml", parsed.name));
    if dest.exists() {
        return Ok(format!(
            "{}: configuração Codex existente; preservada",
            parsed.name
        ));
    }
    codex_contracts::agent(
        root,
        &parsed.name,
        &parsed.description,
        &lines.collect::<Vec<_>>().join("\n"),
        None,
    )
}

fn scan(root: &Path, write: bool) -> Report {
    let mut report = vec![];
    for name in ["CLAUDE.md", ".claude/CLAUDE.md"] {
        let source = root.join(name);
        if !source.is_file() {
            continue;
        }
        let target = root.join("AGENTS.md");
        let text = match fs::read_to_string(&source) {
            Ok(text) => text,
            Err(err) => {
                report.push(Err(format!("{name}: {err}")));
                continue;
            }
        };
        if text.lines().any(|line| line.trim_start().starts_with('@')) {
            report.push(Ok(format!(
                "{name}: revise os imports antes de migrar para AGENTS.md"
            )));
        } else if target.exists() {
            report.push(Ok(format!(
                "{name}: AGENTS.md já existe; revise diferenças"
            )));
        } else if write {
            report.push(write_text_atomic(&target, &text).map(|()| format!("{name} → AGENTS.md")));
        } else {
            report.push(Ok(format!("{name}: candidato a AGENTS.md")));
        }
    }
    for (dir, extension) in [(".claude/agents", Some("md")), (".claude/skills", None)] {
        match fs::read_dir(root.join(dir)) {
            Ok(files) => {
                for file in files {
                    let file = match file {
                        Ok(entry) => entry.path(),
                        Err(err) => {
                            report.push(Err(format!("{dir}: {err}")));
                            continue;
                        }
                    };
                    match extension {
                        Some(ext) if file.extension().and_then(|ext| ext.to_str()) == Some(ext) => {
                            report.push(if write {
                                import_agent(root, &file)
                            } else {
                                Ok(format!(
                                    "{}: agente candidato ao Codex",
                                    file.strip_prefix(root).unwrap_or(&file).display()
                                ))
                            });
                        }
                        None if file.join("SKILL.md").is_file() => {
                            let name = file.file_name().unwrap_or_default().to_string_lossy();
                            let dest = root.join(".agents/skills").join(name.as_ref());
                            if dest.join("SKILL.md").is_file() {
                                report
                                    .push(Ok(format!("{name}: skill presente nos dois clientes")));
                            } else if write {
                                report.push(import_skill(&file, &dest, &name));
                            } else {
                                report
                                    .push(Ok(format!("{name}: skill candidata a .agents/skills")));
                            }
                        }
                        _ => {}
                    }
                }
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
            Err(err) => report.push(Err(format!("{dir}: {err}"))),
        }
    }
    match load_strict(&root.join(crate::config::MCP_FILE)) {
        Ok(doc) => {
            if let Some(servers) = doc["mcpServers"].as_object() {
                for (name, server) in servers {
                    if write {
                        report.extend(codex_contracts::import_mcp(root, name, server));
                    } else {
                        report.push(Ok(format!("{name}: MCP candidato ao Codex")));
                    }
                }
            }
        }
        Err(err) => report.push(Err(err)),
    }
    match load_strict(&root.join(crate::config::SETTINGS)) {
        Ok(doc) => {
            for key in ["hooks", "permissions", "model", "env"] {
                if doc.get(key).is_some() {
                    report.push(Ok(format!(".claude/settings.json/{key}: o motor espelha hooks e guardrails do mapa aceito; revise as entradas manuais e configurações específicas do Claude")));
                }
            }
        }
        Err(err) => report.push(Err(err)),
    }
    if report.is_empty() {
        report.push(Ok(
            "Nenhuma peça nativa do Claude encontrada no projeto.".into()
        ));
    }
    report
}

fn import_skill(source: &Path, dest: &Path, name: &str) -> Result<String, String> {
    if dest.exists()
        || source
            .symlink_metadata()
            .map_err(|err| err.to_string())?
            .is_symlink()
    {
        return Err(format!(
            "{name}: origem simbólica ou destino parcial; revise a skill manualmente"
        ));
    }
    let mut files = Vec::new();
    collect_skill(source, source, &mut files)?;
    let manual = files
        .iter()
        .find(|(file, _)| file == Path::new("SKILL.md"))
        .is_some_and(|(_, text)| {
            text.lines()
                .any(|line| line.trim().replace(' ', "") == "disable-model-invocation:true")
        });
    if manual
        && !files
            .iter()
            .any(|(file, _)| file == Path::new("agents/openai.yaml"))
    {
        files.push(("agents/openai.yaml".into(), POLICY.into()));
    }
    // A presença de SKILL.md sinaliza uma instalação completa.
    files.sort_by_key(|(file, _)| file == Path::new("SKILL.md"));
    for (file, text) in files {
        write_text_atomic(&dest.join(file), &text)?;
    }
    Ok(format!("{name}: skill importada para .agents/skills"))
}

fn collect_skill(
    root: &Path,
    dir: &Path,
    files: &mut Vec<(std::path::PathBuf, String)>,
) -> Result<(), String> {
    for entry in fs::read_dir(dir).map_err(|err| err.to_string())? {
        let entry = entry.map_err(|err| err.to_string())?;
        let kind = entry.file_type().map_err(|err| err.to_string())?;
        let file = entry.path();
        if kind.is_dir() {
            collect_skill(root, &file, files)?;
        } else if kind.is_file() {
            let text = fs::read_to_string(&file).map_err(|_| {
                format!(
                    "{}: recurso não textual; porte a skill manualmente",
                    file.display()
                )
            })?;
            files.push((file.strip_prefix(root).unwrap_or(&file).to_owned(), text));
        } else {
            return Err(format!(
                "{}: recurso simbólico; porte a skill manualmente",
                file.display()
            ));
        }
    }
    Ok(())
}
