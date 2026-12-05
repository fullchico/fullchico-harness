//! Sinais do projeto: scripts de checagem e o que o projeto tem (tela, API, banco). Só lê arquivos.
use crate::base::finding::{Finding, Level};
use crate::base::git;
use serde_json::Value;
use std::path::Path;

const API_DEPS: &[&str] = &["express", "fastify", "@nestjs/core", "hono"];
const DB_DEPS: &[&str] = &["prisma", "@prisma/client", "drizzle-orm", "typeorm", "knex", "pg", "mysql2"];
const SCREEN_EXT: &[&str] = &[".tsx", ".jsx", ".vue", ".svelte", ".css"];

pub fn collect(project: &Path) -> Vec<Finding> {
    // Fora de um repositório Git o cinto já avisou; não há lista de arquivos confiável.
    if git::toplevel(project).is_none() {
        return vec![];
    }
    let files = git::files(project);
    let Some(pkg) = std::fs::read_to_string(project.join("package.json")).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok())
    else {
        return vec![Finding::new("project.stack", Level::Info, false, "Stack não reconhecida neste passo", "Não há package.json.", "")];
    };
    let mut out = vec![Finding::new("project.stack", Level::Info, true, "Stack JS/TS (package.json)", "", "")];

    let packages = workspace_packages(project, &pkg);
    // Um script só conta se verifica algo; o que só faz `echo`/`exit 0` vira achado próprio.
    let real = |name: &str| packages.iter().any(|(_, p)| script_of(p, name).is_some_and(|c| !fake(c)));
    let has_ts = files.iter().any(|f| f.ends_with(".ts") || f.ends_with(".tsx"));
    let typecheck = real("typecheck")
        || packages.iter().any(|(_, p)| p["scripts"].as_object().is_some_and(|m| m.values().any(|v| v.as_str().is_some_and(|s| s.contains("tsc")))));
    let mut script = |id: &str, ok: bool, name: &str, why: &str| {
        let fix = format!("Crie o script `{name}` no package.json.");
        let detail = if ok { format!("script `{name}` presente") } else { format!("A validação na chegada vai precisar de {why}.") };
        out.push(Finding::new(&format!("project.script.{id}"), Level::Recommended, ok, &format!("Script de {why}"), &detail, &fix));
    };
    script("test", real("test"), "test", "testes");
    if has_ts {
        script("typecheck", typecheck, "typecheck", "checagem de tipos");
    }
    script("lint", real("lint"), "lint", "lint");
    for (label, p) in &packages {
        for name in ["lint", "test", "typecheck"] {
            if let Some(cmd) = script_of(p, name).filter(|c| fake(c)) {
                out.push(Finding::new(&format!("project.script.fake.{label}.{name}"), Level::Recommended, false,
                    &format!("O script {name} em {label} não verifica nada"),
                    &format!("`{cmd}` só imprime e/ou sai com sucesso"),
                    &format!("Troque o script `{name}` de {label} por uma checagem real ou apague-o.")));
            }
        }
    }

    let remote = git::has_remote(project);
    out.push(Finding::new("project.remote", Level::Info, remote, "Remoto Git",
        if remote { "" } else { "Sem remoto: nada sobe para fora desta máquina." }, "git remote add origin <url>"));
    let ci = files.iter().any(|f| f.starts_with(".github/workflows/"));
    let workflows: Vec<&str> = files.iter().filter_map(|f| f.strip_prefix(".github/workflows/")).collect();
    let ci_detail = if ci { workflows.join(", ") } else { "Sem CI configurado.".to_string() };
    out.push(Finding::new("project.ci", Level::Info, ci, "CI (.github/workflows)", &ci_detail, ""));

    let dep = |names: &[&str]| {
        packages.iter().any(|(_, p)| ["dependencies", "devDependencies"].iter().any(|k| names.iter().any(|n| p[*k].get(*n).is_some())))
    };
    let signals = [
        ("screen", "Projeto com tela", files.iter().any(|f| SCREEN_EXT.iter().any(|e| f.ends_with(e)))),
        ("api", "Projeto com API", dep(API_DEPS) || files.iter().any(|f| f.starts_with("app/api/") || f.contains("/app/api/")) || native_server(project, &files)),
        ("database", "Projeto com banco", dep(DB_DEPS)),
    ];
    for (name, title, on) in signals {
        if on {
            out.push(Finding::new(&format!("project.signal.{name}"), Level::Info, true, title, "", ""));
        }
    }
    out
}

const CODE_EXT: &[&str] = &[".js", ".mjs", ".cjs", ".ts", ".mts", ".cts"];
const MAX_SOURCE: u64 = 512 * 1024;

/// Servidor nativo do Node: arquivo de código rastreado que importa `http`/`node:http` e chama `createServer`.
fn native_server(project: &Path, files: &[String]) -> bool {
    files.iter().filter(|f| CODE_EXT.iter().any(|e| f.ends_with(e))).any(|f| {
        let path = project.join(f);
        if std::fs::metadata(&path).map_or(true, |m| m.len() > MAX_SOURCE) {
            return false;
        }
        std::fs::read_to_string(&path).is_ok_and(|t| {
            t.contains("createServer") && ["\"http\"", "'http'", "\"node:http\"", "'node:http'"].iter().any(|q| t.contains(q))
        })
    })
}

fn script_of<'a>(pkg: &'a Value, name: &str) -> Option<&'a str> {
    pkg["scripts"][name].as_str()
}

/// Script que finge passar: todo comando é `echo ...`, `exit 0`, `true` ou `:`.
fn fake(cmd: &str) -> bool {
    let parts: Vec<&str> = cmd.split(['&', ';', '|']).map(str::trim).filter(|p| !p.is_empty()).collect();
    !parts.is_empty() && parts.iter().all(|p| *p == "exit 0" || *p == "true" || *p == ":" || *p == "echo" || p.starts_with("echo "))
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default()
}

/// A raiz (`raiz`) e os workspaces (`apps/*`, `packages/*`, de `pnpm-workspace.yaml` ou do `workspaces` do package.json).
pub(crate) fn workspace_packages(project: &Path, root: &Value) -> Vec<(String, Value)> {
    let mut patterns = if root["workspaces"].is_array() { strings(&root["workspaces"]) } else { strings(&root["workspaces"]["packages"]) };
    patterns.extend(yaml_packages(&std::fs::read_to_string(project.join("pnpm-workspace.yaml")).unwrap_or_default()));
    let mut out = vec![("raiz".to_string(), root.clone())];
    for pat in patterns.iter().filter(|p| !p.starts_with('!')) {
        let pat = pat.trim_end_matches('/').trim_start_matches("./");
        let dirs: Vec<String> = match pat.strip_suffix("/*") {
            Some(base) if !base.contains('*') => {
                let mut names: Vec<String> = std::fs::read_dir(project.join(base))
                    .map(|rd| rd.flatten().filter(|e| e.path().is_dir()).filter_map(|e| e.file_name().into_string().ok()).collect())
                    .unwrap_or_default();
                names.retain(|n| n != "node_modules");
                names.sort();
                names.into_iter().map(|n| format!("{base}/{n}")).collect()
            }
            _ if pat.contains('*') => vec![],
            _ => vec![pat.to_string()],
        };
        for d in dirs {
            let json = std::fs::read_to_string(project.join(&d).join("package.json")).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok());
            if let Some(j) = json.filter(|_| !out.iter().any(|(l, _)| *l == d)) {
                out.push((d, j));
            }
        }
    }
    out
}

/// Só a lista de strings sob `packages:` do `pnpm-workspace.yaml`.
fn yaml_packages(text: &str) -> Vec<String> {
    let mut on = false;
    let mut out = vec![];
    for line in text.lines() {
        let t = line.trim();
        if line.starts_with("packages:") {
            on = true;
        } else if on {
            if let Some(item) = t.strip_prefix("- ") {
                out.push(item.trim().trim_matches(['\'', '"']).to_string());
            } else if !t.is_empty() && !t.starts_with('#') {
                on = false;
            }
        }
    }
    out
}
