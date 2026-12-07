//! Processo concorrente: sinais genéricos de outro processo que planeja, quebra em tarefas, conduz e
//! exige o caminho para commitar (o trabalho do ciclo do Matt). Só lê; a lista de pistas só nomeia, nunca decide.
use crate::base::plugins::active_plugin_keys;
use crate::base::finding::{Finding, Level};
use crate::base::json::read_json;
use crate::base::{bridge, git, imports, skills};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::path::Path;

/// Pistas só para nomear: (nome, trechos que o citam).
const CLUES: &[(&str, &[&str])] = &[
    ("openspec", &["openspec"]),
    ("spec-kit", &["spec-kit", "speckit", ".specify"]),
    ("bmad", &["bmad"]),
    ("task-master", &["task-master", "taskmaster"]),
    ("superpowers", &["superpowers"]),
    ("kiro", &["kiro"]),
];
const CYCLE_VERBS: &[&str] = &["propose", "apply", "archive", "plan", "specify", "tasks"];
const MANDATORY: &[&str] = &["todo", "toda", "sempre", "obrigat", "must", "always"];
/// Arquivos do próprio fluxo do Matt: nunca são artefato de processo concorrente.
const MATT_FILES: &[&str] = &["GLOSSARY.md"];
const SKIP_DIRS: &[&str] = &["node_modules", ".git", "graphify-out"];
const MIN_ARTIFACTS: usize = 5;
const MAX_PER_TYPE: usize = 5;
const MAX_FILE: u64 = 256 * 1024;
const EXCERPT: usize = 100;
const ORDER: [&str; 6] = ["artifacts", "commands", "hooks", "instructions", "plugins", "ci"];

pub(crate) struct Signal {
    pub kind: &'static str,
    pub path: String,
    pub excerpt: String,
}

pub(crate) struct Process {
    pub name: Option<&'static str>,
    pub signals: Vec<Signal>,
}

impl Process {
    pub fn to_json(&self) -> Value {
        let signals: Vec<Value> = self.signals.iter().map(|s| json!({"type": s.kind, "path": s.path, "excerpt": s.excerpt})).collect();
        let mut v = json!({"signals": signals, "competing": self.competing()});
        if let Some(n) = self.name {
            v["name"] = json!(n);
        }
        v
    }

    /// Processo concorrente de verdade: sinais de pelo menos 2 tipos.
    pub fn competing(&self) -> bool {
        self.kinds().len() >= 2
    }

    fn kinds(&self) -> BTreeSet<&'static str> {
        self.signals.iter().map(|s| s.kind).collect()
    }
}

fn short(s: &str) -> String {
    let s = s.trim();
    if s.chars().count() <= EXCERPT {
        return s.to_string();
    }
    format!("{}…", s.chars().take(EXCERPT).collect::<String>())
}

fn clue_of(text: &str) -> Option<&'static str> {
    let t = text.to_lowercase();
    CLUES.iter().find(|(_, pats)| pats.iter().any(|p| t.contains(p))).map(|(n, _)| *n)
}

fn read_small(path: &Path) -> Option<String> {
    std::fs::metadata(path).ok().filter(|m| m.len() <= MAX_FILE)?;
    std::fs::read_to_string(path).ok()
}

/// A linha cita uma pista nomeada (`CLUES`) ou tem um verbo de ciclo como palavra inteira.
/// `needles` são os caminhos das pastas de artefato do próprio projeto (`rfcs/`), citados como pista.
fn cites_process(line: &str, needles: &[String]) -> bool {
    let l = line.to_lowercase();
    CLUES.iter().any(|(_, pats)| pats.iter().any(|p| l.contains(p))) || has_cycle_verb(line) || needles.iter().any(|n| l.contains(n.as_str()))
}

/// A primeira linha de `text` que cita uma pista nomeada (ganchos e CI: verbo de ciclo não basta).
fn line_with<'a>(text: &'a str, needles: &[String]) -> Option<&'a str> {
    text.lines().find(|l| {
        let l = l.to_lowercase();
        CLUES.iter().any(|(_, pats)| pats.iter().any(|p| l.contains(p))) || needles.iter().any(|n| l.contains(n.as_str()))
    })
}

/// Palavra de obrigação como palavra inteira (`obrigat` vale como radical).
fn has_mandatory(text: &str) -> bool {
    text.to_lowercase().split(|c: char| !c.is_alphanumeric()).any(|t| MANDATORY.iter().any(|m| t == *m || (*m == "obrigat" && t.starts_with(m))))
}

fn has_marker(text: &str) -> bool {
    text.lines().any(|l| {
        let l = l.trim_start().to_lowercase();
        l.starts_with("- [ ]") || l.starts_with("- [x]") || l.starts_with("status:")
    })
}

/// O arquivo é do formato do Matt/do contrato, não de processo concorrente? Pelo formato, não pelo nome da pasta de projeto:
/// uma demanda do contrato (`docs/specs/NNN-slug/` com `spec.md`) ou um ADR numerado (`docs/adr/NNNN-título.md`).
fn is_matt_format(project: &Path, parts: &[&str]) -> bool {
    let demand = parts.len() >= 4
        && parts[0] == "docs"
        && parts[1] == "specs"
        && crate::base::marks::is_demand_name(parts[2])
        && project.join("docs/specs").join(parts[2]).join("spec.md").is_file();
    let adr = parts.len() == 3 && parts[0] == "docs" && parts[1] == "adr" && parts[2].split('-').next().is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
    demand || adr
}

/// Pastas com ≥5 `.md` que têm checklist ou `Status:`; devolve (pasta, quantos).
/// A pasta é a que contém os arquivos (o pai); quando cada mudança é uma subpasta
/// (`openspec/changes/<mudança>/tasks.md`), vale a pasta que reúne ≥5 subpastas.
fn artifact_folders(project: &Path, files: &[String]) -> Vec<(String, usize)> {
    let mut direct: std::collections::BTreeMap<String, usize> = Default::default();
    let mut nested: std::collections::BTreeMap<String, BTreeSet<String>> = Default::default();
    for f in files.iter().filter(|f| f.ends_with(".md")) {
        let parts: Vec<&str> = f.split('/').collect();
        if parts.len() < 3 || parts.iter().any(|p| SKIP_DIRS.contains(p)) || MATT_FILES.contains(parts.last().unwrap()) || is_matt_format(project, &parts) {
            continue;
        }
        if read_small(&project.join(f)).is_some_and(|t| has_marker(&t)) {
            *direct.entry(parts[..parts.len() - 1].join("/")).or_default() += 1;
            nested.entry(parts[..parts.len() - 2].join("/")).or_default().insert(parts[..parts.len() - 1].join("/"));
        }
    }
    let mut found: std::collections::BTreeMap<String, usize> = direct.into_iter().filter(|(_, n)| *n >= MIN_ARTIFACTS).collect();
    for (p, subs) in nested {
        if subs.len() >= MIN_ARTIFACTS {
            found.insert(p, subs.len());
        }
    }
    let found: Vec<(String, usize)> = found.into_iter().collect();
    // `openspec/changes/archive` já está dentro de `openspec/changes`.
    let all: Vec<String> = found.iter().map(|(p, _)| p.clone()).collect();
    found.into_iter().filter(|(p, _)| !all.iter().any(|o| o != p && p.starts_with(&format!("{o}/")))).collect()
}

fn matt_skill_names() -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for key in bridge::installed_keys().iter().filter(|k| k.starts_with(bridge::MATT_PREFIX)) {
        let mut files = vec![];
        if let Some(p) = bridge::install_path(key) {
            skills::find_skills(&p.join("skills"), &mut files);
        }
        names.extend(files.iter().filter_map(|f| f.parent()?.file_name().map(|n| n.to_string_lossy().to_string())));
    }
    names
}

fn has_cycle_verb(text: &str) -> bool {
    crate::base::word::words(text).iter().any(|t| CYCLE_VERBS.contains(&t.as_str()))
}

fn commands(project: &Path) -> Vec<Signal> {
    let matt = matt_skill_names();
    let mut files = vec![];
    skills::find_skills(&project.join(".claude/skills"), &mut files);
    skills::find_skills(&project.join(".agents/skills"), &mut files);
    let mut commands = vec![];
    collect_md(&project.join(".claude/commands"), &mut commands);
    let mut seen = BTreeSet::new();
    let mut out = vec![];
    for f in files.into_iter().chain(commands) {
        let Ok(canon) = f.canonicalize() else { continue };
        if !seen.insert(canon) {
            continue;
        }
        let text = std::fs::read_to_string(&f).unwrap_or_default();
        let (fm_name, desc) = skills::frontmatter(&text);
        let is_skill = f.file_name().is_some_and(|n| n == "SKILL.md");
        let rel = f.strip_prefix(project).map(|p| p.to_path_buf()).unwrap_or_else(|_| f.clone());
        let name = fm_name.filter(|n| !n.is_empty()).unwrap_or_else(|| {
            let base = if is_skill { f.parent() } else { Some(f.as_path()) };
            base.and_then(|p| p.file_stem().or(p.file_name())).map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
        });
        let cmd_name = rel.strip_prefix(".claude/commands").ok().map(|p| p.with_extension("").to_string_lossy().replace('/', " "));
        let label = cmd_name.clone().unwrap_or_else(|| name.clone());
        if matt.contains(&name) || text.contains("fullchico") || !has_cycle_verb(&format!("{label} {desc}")) {
            continue;
        }
        out.push(Signal { kind: "commands", path: rel.display().to_string(), excerpt: short(&format!("{name}: {desc}")) });
    }
    out
}

fn collect_md(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut paths: Vec<_> = rd.flatten().map(|e| e.path()).collect();
    paths.sort();
    for p in paths {
        if p.is_dir() {
            collect_md(&p, out);
        } else if p.extension().is_some_and(|x| x == "md") {
            out.push(p);
        }
    }
}

fn hook_commands(settings: &Value) -> Vec<String> {
    let mut out = vec![];
    for entries in settings["hooks"].as_object().into_iter().flat_map(|m| m.values()) {
        for e in entries.as_array().into_iter().flatten() {
            out.extend(e["hooks"].as_array().into_iter().flatten().filter_map(|h| h["command"].as_str().map(String::from)));
        }
    }
    out
}

/// O arquivo do projeto que o comando do gancho roda ou lê, se houver.
fn referenced_file(project: &Path, command: &str) -> Option<std::path::PathBuf> {
    let root = project.to_string_lossy();
    command.split_whitespace().find_map(|tok| {
        let t = tok.trim_matches(|c| c == '"' || c == '\'').replace("${CLAUDE_PROJECT_DIR}", &root).replace("$CLAUDE_PROJECT_DIR", &root);
        if t.contains("..") {
            return None;
        }
        let p = if Path::new(&t).is_absolute() { Path::new(&t).to_path_buf() } else { project.join(&t) };
        (p.starts_with(project) && p.is_file()).then_some(p)
    })
}

fn hooks(project: &Path, settings: &Value, needles: &[String]) -> Vec<Signal> {
    let mut out: Vec<Signal> = vec![];
    for cmd in hook_commands(settings) {
        let script = referenced_file(project, &cmd);
        let body = script.as_deref().and_then(read_small).unwrap_or_default();
        let (path, line) = match (line_with(&cmd, needles), line_with(&body, needles)) {
            (_, Some(l)) => (script.as_deref().map(|s| s.strip_prefix(project).unwrap_or(s).display().to_string()).unwrap_or_default(), l),
            (Some(l), None) => (".claude/settings.json".to_string(), l),
            (None, None) => continue,
        };
        if !out.iter().any(|s| s.path == path) {
            out.push(Signal { kind: "hooks", path, excerpt: short(line) });
        }
    }
    out
}

fn instructions(project: &Path, needles: &[String]) -> Vec<Signal> {
    let mut out = vec![];
    for file in ["CLAUDE.md", "AGENTS.md"] {
        let Ok(own) = std::fs::read_to_string(project.join(file)) else { continue };
        let text = imports::with_imports(project, &own);
        let lines: Vec<&str> = text.lines().collect();
        for (i, line) in lines.iter().enumerate() {
            if !cites_process(line, needles) {
                continue;
            }
            let near = lines[i.saturating_sub(1)..lines.len().min(i + 2)].join(" ");
            if has_mandatory(&near) {
                out.push(Signal { kind: "instructions", path: file.to_string(), excerpt: short(line) });
                break;
            }
        }
    }
    out
}

fn plugins(project: &Path) -> Vec<Signal> {
    let mut out = vec![];
    let pats: Vec<&str> = CLUES.iter().flat_map(|(_, p)| p.iter().copied()).collect();
    let hit = |name: &str| pats.iter().any(|p| name.to_lowercase().contains(p));
    for (key, user) in active_plugin_keys(&read_json(&project.join(".claude/settings.json"))) {
        if hit(key.split('@').next().unwrap_or(&key)) {
            let path = if user { "~/.claude/settings.json" } else { ".claude/settings.json" };
            out.push(Signal { kind: "plugins", path: path.into(), excerpt: format!("{key} ativo") });
        }
    }
    let mcp = read_json(&project.join(".mcp.json"));
    for name in mcp["mcpServers"].as_object().into_iter().flat_map(|m| m.keys()).filter(|n| hit(n)) {
        out.push(Signal { kind: "plugins", path: ".mcp.json".into(), excerpt: format!("servidor MCP {name}") });
    }
    out
}

fn ci(project: &Path, files: &[String]) -> Vec<Signal> {
    let mut out = vec![];
    for f in files.iter().filter(|f| f.starts_with(".github/workflows/")) {
        if let Some(l) = read_small(&project.join(f)).and_then(|t| line_with(&t, &[]).map(short)) {
            out.push(Signal { kind: "ci", path: f.clone(), excerpt: l });
        }
    }
    out
}

/// Os sinais do processo concorrente no projeto (vazio fora de um repositório Git); detecta uma vez por execução.
pub(crate) fn detect(project: &Path) -> &'static Process {
    static CACHE: std::sync::OnceLock<Process> = std::sync::OnceLock::new();
    CACHE.get_or_init(|| scan(project))
}

fn scan(project: &Path) -> Process {
    if git::toplevel(project).is_none() {
        return Process { name: None, signals: vec![] };
    }
    let files = git::files(project);
    let folders = artifact_folders(project, &files);
    let settings = read_json(&project.join(".claude/settings.json"));
    let mut signals: Vec<Signal> = folders
        .iter()
        .map(|(p, n)| Signal { kind: "artifacts", path: p.clone(), excerpt: format!("{n} arquivos .md com checklist ou Status:") })
        .collect();
    signals.extend(commands(project));
    // a pasta de artefato do projeto (fora as do fluxo do Matt, já tiradas de `folders`) também é pista nos ganchos e nas instruções
    let needles: Vec<String> = folders.iter().map(|(p, _)| format!("{}/", p.to_lowercase())).collect();
    signals.extend(hooks(project, &settings, &needles));
    signals.extend(instructions(project, &needles));
    signals.extend(plugins(project));
    signals.extend(ci(project, &files));
    // Ordem estável por tipo e no máximo MAX_PER_TYPE de cada.
    let mut kept = vec![];
    for kind in ORDER {
        kept.extend(signals.iter().filter(|s| s.kind == kind).take(MAX_PER_TYPE).map(|s| Signal { kind: s.kind, path: s.path.clone(), excerpt: s.excerpt.clone() }));
    }
    let name = kept.iter().find_map(|s| clue_of(&format!("{} {}", s.path, s.excerpt)));
    Process { name, signals: kept }
}

pub fn collect(project: &Path) -> Vec<Finding> {
    let p = detect(project);
    if p.signals.is_empty() {
        return vec![];
    }
    let decided = crate::base::flow::decided_on(project);
    let level = if p.competing() && decided.is_none() { Level::Recommended } else { Level::Info };
    let mut title = match p.name {
        Some(n) => format!("Processo concorrente ao do Matt: provável {n}"),
        None => "Processo concorrente ao do Matt".to_string(),
    };
    let mut detail = p.signals.iter().map(|s| format!("{} {}: {}", s.kind, s.path, s.excerpt)).collect::<Vec<_>>().join("; ");
    let mut fix = "Rode `/fullchico:flow`: só o dono dispara; ele decide se o ciclo do Matt substitui esse processo (os dois juntos duplicam o trabalho).".to_string();
    if let Some(date) = decided {
        title.push_str(&format!(" — decidido no fluxo ({date})"));
        detail = format!("o dono já decidiu no fluxo; o que sobra abaixo é histórico, não decisão aberta. {detail}");
        fix = "Nada a fazer: a decisão está no flow.json.".to_string();
    }
    Vec::from([Finding::new("project.process", level, false, &title, &detail, &fix)])
}
