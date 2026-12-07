//! Saúde do cinto: o que a máquina e o projeto precisam ter montado (plugins ligados, regras do `install`, rtk, headroom).
use crate::base::finding::{Finding, Level};
use crate::base::json::read_json;
use crate::base::{belt, bridge, core, exec, git};
use serde_json::Value;
use std::path::Path;
use std::time::Duration;

const TIMEOUT: Duration = Duration::from_secs(5);

pub fn collect(project: &Path) -> Vec<Finding> {
    let mut out = machine(project);
    out.extend(self::project(project));
    out
}

fn machine(cwd: &Path) -> Vec<Finding> {
    use Level::*;
    let version = |program: &str| exec::capture(cwd, program, &["--version"], TIMEOUT).map(|s| s.trim().to_string());
    let claude = version("claude");
    let matt = bridge::plugin_installed(bridge::MATT_PREFIX);
    let mut out = vec![
        Finding::new("machine.claude", Required, claude.is_some(), "Claude Code instalado",
            claude.as_deref().unwrap_or("`claude --version` não respondeu"),
            "Instale o Claude Code e deixe `claude` no PATH."),
        Finding::new("machine.matt-installed", Required, matt,
            "Plugin do Matt instalado", &if matt { bridge::MATT_PREFIX.to_string() } else { "nenhum `mattpocock-skills@*` em installed_plugins.json".into() },
            "Instale: /plugin install mattpocock-skills"),
    ];
    out.extend(core_lines(cwd));
    out.extend(skills_search(cwd));
    out
}

/// A busca de skills (`/fullchico:skills`) precisa do `npx` e da skill `find-skills`; recomendado, não obrigatório.
fn skills_search(_cwd: &Path) -> Vec<Finding> {
    let home = crate::base::json::home();
    let has_find = [".agents/skills", ".claude/skills"].iter().any(|d| home.join(d).join("find-skills/SKILL.md").is_file());
    vec![
        Finding::new("machine.npx", Level::Recommended, exec::on_path("npx"), "npx no PATH",
            "a busca e a instalação de skills usam `npx skills`", "Instale o Node.js (traz o npx)."),
        Finding::new("machine.find-skills", Level::Recommended, has_find, "Skill find-skills instalada",
            "procurada em ~/.agents/skills e ~/.claude/skills", "npx skills add vercel-labs/skills@find-skills -g -y"),
    ]
}

/// Uma linha por item do núcleo travado (global na máquina): plugin no escopo `user` e/ou programa no PATH, na versão aprovada.
pub(crate) fn core_lines(cwd: &Path) -> Vec<Finding> {
    let pinned = match core::pinned() {
        Ok(p) => p,
        Err(why) => {
            return vec![Finding::new("machine.core-versions", Level::Required, false, "Versões travadas das ferramentas", &why,
                "Restaure plugins/fullchico/core-versions.json (ou reinstale o plugin fullchico): sem ele o doctor não aprova as ferramentas.")];
        }
    };
    let mut out = vec![];
    for name in belt::ITEMS {
        let id = format!("machine.core-{name}");
        let Some(want) = pinned.get(name) else {
            out.push(Finding::new(&id, Level::Required, false, &format!("{name} (versão travada)"), "sem versão travada em core-versions.json", "Acrescente o item a plugins/fullchico/core-versions.json."));
            continue;
        };
        let is_plugin = name != "rtk" && name != "graphify";
        let is_program = name != "mattpocock-skills" && name != "ponytail";
        let mut problems: Vec<String> = vec![];
        let mut fixes: Vec<String> = vec![];
        let mut seen: Vec<String> = vec![];
        if is_plugin {
            let key = belt::plugin_key(name);
            match core::user_plugin_version(name) {
                Some(v) if &v == want => seen.push(format!("plugin {v} (user)")),
                Some(v) => {
                    problems.push(format!("plugin: instalado {v}, travado {want}"));
                    fixes.push(format!("claude plugin update {key} (escopo user)"));
                }
                None => {
                    problems.push(format!("plugin: não instalado no escopo user (travado {want}); instalação só por projeto não conta"));
                    fixes.push(format!("claude plugin install {key} --scope user"));
                }
            }
        }
        if is_program {
            match core::program_version(cwd, name) {
                Some(v) if &v == want => seen.push(format!("programa {v}")),
                Some(v) => {
                    problems.push(format!("programa: instalado {v}, travado {want}"));
                    fixes.push(format!("instale a {want}: {}", belt::install_hint(name)));
                }
                None => {
                    problems.push(format!("programa: não instalado (travado {want})"));
                    fixes.push(belt::install_hint(name).to_string());
                }
            }
        }
        let ok = problems.is_empty();
        let detail = if ok { seen.join(" · ") } else { problems.join("\n      ") };
        out.push(Finding::new(&id, Level::Required, ok, &format!("{name} na versão travada ({want})"), &detail, &fixes.join(" · ")));
    }
    out
}

fn project(dir: &Path) -> Vec<Finding> {
    use Level::*;
    if git::toplevel(dir).is_none() {
        return vec![Finding::new("project.not-git", Info, false, "Pasta fora de um repositório Git",
            "os checks do projeto só valem dentro de um repositório", "Rode `git init` ou aponte para a raiz do projeto.")];
    }
    let settings = read_json(&dir.join(".claude/settings.json"));
    let denied = crate::layers::install::denies_opus_agent(&settings);
    let asked = crate::layers::install::asks_registry_save(&settings);
    let sub_model = settings["env"].get("CLAUDE_CODE_SUBAGENT_MODEL").and_then(Value::as_str).map(str::to_string);
    let model = settings["model"].as_str().map(str::to_string);
    let mut out = belt_lines(dir);
    out.extend(vec![
        Finding::new("project.session-model", Recommended, model.as_deref() == Some("opus"), "Modelo da sessão",
            &format!("model={}", model.as_deref().unwrap_or("(não definido; vale o do usuário)")),
            "Recomendo `opus`: defina \"model\": \"opus\" em .claude/settings.json (ou rode `fullchico install`)."),
        Finding::new("project.subagent-model", Recommended, sub_model.is_some(), "Modelo dos subagentes definido",
            &format!("env.CLAUDE_CODE_SUBAGENT_MODEL={}", sub_model.as_deref().unwrap_or("(não definido)")),
            "Defina env.CLAUDE_CODE_SUBAGENT_MODEL=sonnet em .claude/settings.json (ou rode `fullchico install`)."),
        Finding::new("project.deny-opus-agent", Recommended, denied, "Subagente não sobe para o Opus",
            if denied { "\"Agent(model:opus)\" em permissions.deny" } else { "falta \"Agent(model:opus)\" em permissions.deny" },
            "Acrescente \"Agent(model:opus)\" a permissions.deny em .claude/settings.json (ou rode `fullchico install`)."),
        Finding::new("project.ask-registry-save", Recommended, asked, "Aceite do registro passa pelo prompt de permissão",
            if asked { "\"Bash(*registry --save*)\" em permissions.ask" } else { "falta \"Bash(*registry --save*)\" em permissions.ask: o modelo poderia forjar o aceite" },
            "Acrescente \"Bash(*registry --save*)\" a permissions.ask em .claude/settings.json (ou rode `fullchico install`)."),
    ]);
    if dir.join("docs/agents/issue-tracker.md").is_file() {
        let ok = crate::base::marks::declares_specs(dir);
        out.push(Finding::new("project.tracker", Required, ok, "Tracker local em docs/specs/",
            if ok { "docs/agents/issue-tracker.md aponta para docs/specs/" } else { "docs/agents/issue-tracker.md declara outro lugar: o motor só acompanha docs/specs/<slug>/ e o gancho falha fechado" },
            "Rode `/fullchico:flow`: ele grava o issue-tracker apontando docs/specs/ (com o sim do dono)."));
        let dup = crate::base::marks::duplicate_numbers(dir);
        let names = dup.iter().map(|g| g.join(", ")).collect::<Vec<_>>().join("; ");
        out.push(Finding::new("project.demand-order", Required, dup.is_empty(), "Demandas com número único em docs/specs/",
            &if dup.is_empty() { "cada NNN aparece em uma só pasta".to_string() } else { format!("o mesmo NNN em mais de uma pasta: {names}") },
            "Renumere a pasta da branch que chegou por último: o próximo número é o maior NNN existente + 1 (3 dígitos)."));
    }
    out
}

/// Uma linha por item do cinto ("instalado · ligado · ativo"). Os três plugins são obrigatórios; rtk e graphify, recomendados.
fn belt_lines(dir: &Path) -> Vec<Finding> {
    let mut out = vec![];
    for name in belt::ITEMS {
        let s = belt::state(dir, name);
        let by_choice = belt::switch_of(name).is_some_and(|k| belt::switched_off(dir, k));
        let level = if by_choice {
            Level::Info
        } else if matches!(name, "rtk" | "graphify") {
            Level::Recommended
        } else {
            Level::Required
        };
        let yn = |b: bool| if b { "✓" } else { "✗" };
        let title = format!("{name}: instalado {} · ligado {} · ativo {}", yn(s.installed), yn(s.enabled), yn(s.active));
        let fix = if s.installed || name == "mattpocock-skills" { format!("fullchico plugin on {name}") } else { format!("instale o que falta e rode `fullchico plugin on {name}`") };
        out.push(Finding::new(&format!("project.belt-{name}"), level, s.ok(), &title, &s.missing.join("\n      "), &fix));
        if !s.notes.is_empty() {
            out.push(Finding::new(&format!("project.belt-{name}-note"), Level::Recommended, false, &format!("{name}: atenção"), &s.notes.join("\n      "),
                if name == "rtk" { "Remova o gancho rtk de ~/.claude/settings.json (é da máquina; o dono faz)." } else { "Rode `fullchico analyze`." }));
        }
    }
    out
}