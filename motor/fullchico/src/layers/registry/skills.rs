//! Skills: `skills.<nome>` do mapa (`{"source": "skills.sh:<dono/repo@skill>" | "local", "description"}`) e a skill aceita
//! tem de estar em `.claude/skills/<nome>/SKILL.md`. O `apply` não baixa nada: só confere e manda rodar `npx skills add`.
//! Também: `fullchico skills context` (o que a busca precisa saber do projeto) e `fullchico skills list`.
use super::core::acceptance::{self, Accepted, Verdict};
use super::core::{map, Applied, Item, Submodule};
use crate::base::skills::{find_skills, frontmatter};
use crate::config;
use serde_json::{json, Value};
use std::path::Path;

pub struct Skills;

const PREFIX: &str = "skills.sh:";
const MODULES: usize = 10;

fn skill_file(root: &Path, name: &str) -> std::path::PathBuf {
    root.join(format!(".claude/skills/{name}/SKILL.md"))
}

/// `dono/repo@skill` de uma fonte `skills.sh:...`; `None` se a fonte não é desse tipo ou o formato está errado.
fn skills_sh_ref(source: &str) -> Option<&str> {
    let r = source.strip_prefix(PREFIX)?;
    let ok = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c));
    let (repo, skill) = r.split_once('@')?;
    let (owner, name) = repo.split_once('/')?;
    (ok(owner) && ok(name) && ok(skill)).then_some(r)
}

/// O `SKILL.md` instalado tem frontmatter com `name` e `description`?
fn frontmatter_problem(root: &Path, name: &str) -> Option<String> {
    let file = skill_file(root, name);
    let Ok(text) = std::fs::read_to_string(&file) else {
        return Some(format!(".claude/skills/{name}/SKILL.md não existe"));
    };
    let (n, d) = frontmatter(&text);
    if n.is_none_or(|n| n.is_empty()) || d.trim().is_empty() {
        return Some(format!(".claude/skills/{name}/SKILL.md sem frontmatter válido (precisa de `name` e `description` entre `---`)"));
    }
    None
}

fn install_hint(source_ref: &str) -> String {
    format!("instale com `npx skills add {source_ref} -a claude-code -y` (sem `-g` instala no projeto, em .claude/skills/) e rode `fullchico apply` de novo")
}

impl Submodule for Skills {
    fn kind(&self) -> &'static str {
        "skills"
    }

    fn valid_id(&self, name: &str) -> bool {
        config::valid_agent_name(name)
    }

    fn content_of(&self, map: &Value, name: &str) -> Value {
        map["skills"][name].clone()
    }

    fn validate(&self, root: &Path, map: &Value, name: &str) -> Result<(), String> {
        let def = &map["skills"][name];
        if !def.is_object() {
            return Err(format!("{name}: a definição não é um objeto; não confirmei"));
        }
        if !config::valid_agent_name(name) {
            return Err(format!("{name}: nome inválido (sem `:`, `/` ou `.`, e não começa com `-`)"));
        }
        if def["description"].as_str().is_none_or(|d| d.trim().is_empty()) {
            return Err(format!("{name}: sem `description` no mapa"));
        }
        match def["source"].as_str() {
            Some("local") => frontmatter_problem(root, name).map_or(Ok(()), |why| Err(format!("{name}: {why}"))),
            Some(s) if s.starts_with(PREFIX) => {
                let r = skills_sh_ref(s).ok_or_else(|| format!("{name}: `source` fora do formato `skills.sh:<dono>/<repo>@<skill>`"))?;
                match r.rsplit_once('@') {
                    Some((_, skill)) if skill == name => Ok(()),
                    _ => Err(format!("{name}: o nome da skill no `source` é diferente do nome no mapa; o `npx skills add` instala com o nome da skill (use `{}`)", r.rsplit('@').next().unwrap_or(""))),
                }
            }
            _ => Err(format!("{name}: `source` deve ser `local` ou `skills.sh:<dono>/<repo>@<skill>`")),
        }
    }

    fn apply(&self, root: &Path, map: &mut Value, accepted: &Accepted) -> Applied {
        let (mut report, mut unaccepted) = (vec![], 0);
        let names: Vec<String> = map["skills"].as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default();
        for name in names {
            let id = format!("skills.{name}");
            if let Some(why) = accepted.check(&id, &self.content_of(map, &name)).warning(&id) {
                unaccepted += 1;
                report.push(Ok(why));
                continue;
            }
            report.push(self.validate(root, map, &name).and_then(|()| match frontmatter_problem(root, &name) {
                None => Ok(format!("{name}: presente (.claude/skills/{name}/SKILL.md)")),
                Some(why) => {
                    let r = map["skills"][&name]["source"].as_str().and_then(skills_sh_ref).unwrap_or_default();
                    Err(format!("{name}: {why}; {}", install_hint(r)))
                }
            }));
        }
        Applied::new(report, unaccepted)
    }

    fn check(&self, root: &Path, _settings: &Value) -> Vec<Item> {
        let (map, accepted, mut out) = (config_map(root), acceptance::load(root), vec![]);
        for name in map["skills"].as_object().into_iter().flat_map(|o| o.keys()) {
            let id = format!("skills.{name}");
            if accepted.check(&id, &self.content_of(&map, name)) != Verdict::Ok {
                continue;
            }
            let title = format!("Skill {name} do mapa");
            if let Err(why) = self.validate(root, &map, name) {
                let item = json!({"id": format!("project.skill.{name}.invalid"), "level": "recommended", "ok": false,
                    "title": format!("{title} seria recusada"), "detail": why, "fix": "Corrija o item no mapa ou o SKILL.md e rode `fullchico apply`."});
                out.push(item);
            } else if let Some(why) = frontmatter_problem(root, name) {
                let r = map["skills"][name]["source"].as_str().and_then(skills_sh_ref).unwrap_or_default();
                let fix = if r.is_empty() { "Crie o SKILL.md.".to_string() } else { format!("Rode `npx skills add {r} -a claude-code -y`.") };
                out.push(json!({"id": format!("project.skill.{name}.missing"), "level": "recommended", "ok": false,
                    "title": format!("{title} aceita, mas não está instalada"), "detail": why, "fix": fix}));
            }
        }
        out
    }
}

fn config_map(root: &Path) -> Value {
    map::load(root).unwrap_or(Value::Null)
}

/// `## **Termo**:` / `- **Termo**:` / `**Termo:**` no início de uma linha do glossário.
fn glossary_terms(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|l| {
            let l = l.trim_start();
            let l = l.strip_prefix("- ").unwrap_or(l).trim_start();
            let inner = l.strip_prefix("**")?;
            let (term, after) = inner.split_once("**")?;
            let t = term.strip_suffix(':').unwrap_or(term).trim();
            (!t.is_empty() && (term.ends_with(':') || after.starts_with(':'))).then(|| t.to_string())
        })
        .collect()
}

/// O título de cada ADR (`# ...` da primeira linha com título, ou o nome do arquivo).
fn adr_titles(root: &Path) -> Vec<String> {
    let Ok(rd) = std::fs::read_dir(root.join("docs/adr")) else { return vec![] };
    let mut files: Vec<_> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "md")).collect();
    files.sort();
    files
        .iter()
        .map(|f| {
            let text = std::fs::read_to_string(f).unwrap_or_default();
            let title = text.lines().find_map(|l| l.strip_prefix("# ")).map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
            title.unwrap_or_else(|| f.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default())
        })
        .collect()
}

fn installed(root: &Path) -> Vec<Value> {
    let mut files = vec![];
    find_skills(&root.join(".claude/skills"), &mut files);
    files
        .iter()
        .filter_map(|f| {
            let (name, description) = frontmatter(&std::fs::read_to_string(f).ok()?);
            let dir = f.parent()?.file_name()?.to_string_lossy().to_string();
            Some(json!({"name": name.filter(|n| !n.is_empty()).unwrap_or(dir), "description": description}))
        })
        .collect()
}

/// O que a busca de skills precisa para entender o projeto; falta de arquivo vira vazio, nunca erro.
fn context(root: &Path) -> Value {
    let analysis = crate::layers::analysis::load(root).unwrap_or(Value::Null);
    let terms = glossary_terms(&std::fs::read_to_string(root.join("GLOSSARY.md")).unwrap_or_default());
    json!({
        "stack": analysis["signals"]["stack"].as_str().unwrap_or(""),
        "signals": analysis["signals"]["signals"].as_array().cloned().unwrap_or_default(),
        "terms": terms,
        "decisions": adr_titles(root),
        "modules": crate::layers::analysis::central_labels(root, MODULES),
        "installed": installed(root),
    })
}

fn list(root: &Path) -> i32 {
    let (map, accepted) = (config_map(root), acceptance::load(root));
    let Some(skills) = map["skills"].as_object().filter(|o| !o.is_empty()) else {
        println!("nenhuma skill no mapa ({})", config::FILE);
        return 0;
    };
    for (name, def) in skills {
        let state = if accepted.check(&format!("skills.{name}"), def) != Verdict::Ok {
            "sem aceite"
        } else if frontmatter_problem(root, name).is_none() {
            "presente"
        } else {
            "ausente"
        };
        println!("{name}  {}  {state}", def["source"].as_str().unwrap_or("?"));
    }
    0
}

/// `fullchico skills context [--json]` e `fullchico skills list`.
pub fn run(root: &Path, args: &[String]) -> i32 {
    match args.first().map(String::as_str) {
        Some("context") => {
            // O contexto é lido de qualquer pasta; sem Git, a raiz é a própria pasta.
            let c = context(root);
            if args.iter().any(|a| a == "--json") {
                println!("{}", serde_json::to_string_pretty(&c).unwrap_or_default());
            } else {
                for k in ["stack", "signals", "terms", "decisions", "modules", "installed"] {
                    println!("{k}: {}", c[k]);
                }
            }
            0
        }
        Some("list") => list(root),
        _ => {
            eprintln!("uso: fullchico skills context [--json] | fullchico skills list");
            2
        }
    }
}
