//! Registro — submódulo skills: `skills context`, `skills list`, o mapa `skills.<nome>` e o doctor da máquina.
mod common;
use common::reg::*;
use common::*;
use serde_json::{json, Value};

fn skill_md(r: &std::path::Path, name: &str, body: &str) {
    write(&r.join(format!(".claude/skills/{name}/SKILL.md")), body);
}

fn good_skill(r: &std::path::Path, name: &str) {
    skill_md(r, name, &format!("---\nname: {name}\ndescription: faz {name}\n---\n# corpo\n"));
}

fn context(r: &std::path::Path) -> Value {
    let (code, out) = reg_cmd(r, "skills", &["context", "--json"]);
    assert_eq!(code, 0, "{out}");
    serde_json::from_str(out.trim()).unwrap_or_else(|e| panic!("saída não é JSON ({e}): {out}"))
}

fn strings(v: &Value) -> Vec<&str> {
    v.as_array().unwrap().iter().map(|x| x.as_str().unwrap()).collect()
}

// ---- context ----

#[test]
fn context_in_an_empty_project_is_all_empty_and_never_fails() {
    let r = git_repo("sk-ctx-empty");
    let c = context(&r);
    for k in ["signals", "terms", "decisions", "modules", "installed"] {
        assert_eq!(c[k], json!([]), "{k}: {c}");
    }
    assert_eq!(c["stack"], "", "{c}");
}

#[test]
fn context_outside_a_git_repo_still_answers() {
    let d = temp("sk-ctx-nogit");
    let (code, out) = reg_cmd(&d, "skills", &["context", "--json"]);
    assert_eq!(code, 0, "{out}");
    let c: Value = serde_json::from_str(out.trim()).unwrap();
    assert_eq!(c["terms"], json!([]));
}

#[test]
fn context_reads_analysis_glossary_adrs_graph_and_installed_skills() {
    let r = git_repo("sk-ctx-full");
    write(&r.join(".git/fullchico/analysis.json"), r#"{"version":1,"signals":{"stack":"js","signals":["fastify","sqlite"]}}"#);
    write(&r.join("GLOSSARY.md"), "# Glossário\n\n- **Consulta**: um atendimento marcado.\n**Tutor:** quem cuida do gato.\n\nTexto com **negrito solto** sem dois pontos.\n");
    write(&r.join("docs/adr/0001-sqlite.md"), "# Usar SQLite no começo\n\nmotivo\n");
    write(&r.join("docs/adr/0002-sem-titulo.md"), "sem título\n");
    let nodes: Vec<Value> = (0..12).map(|i| json!({"id": format!("n{i}"), "label": format!("mod{i}"), "source_file": format!("src/m{i}.ts")})).collect();
    // n0 tem mais arestas: é o mais central
    let links: Vec<Value> = (1..12).map(|i| json!({"source": "n0", "target": format!("n{i}")})).collect();
    write(&r.join("graphify-out/graph.json"), &json!({"nodes": nodes, "links": links}).to_string());
    good_skill(&r, "revisar-agenda");
    skill_md(&r, "sem-frontmatter", "só texto\n");
    let c = context(&r);
    assert_eq!(c["stack"], "js", "{c}");
    assert_eq!(strings(&c["signals"]), ["fastify", "sqlite"]);
    assert_eq!(strings(&c["terms"]), ["Consulta", "Tutor"], "{c}");
    assert_eq!(strings(&c["decisions"]), ["Usar SQLite no começo", "0002-sem-titulo"], "{c}");
    let modules = strings(&c["modules"]);
    assert_eq!(modules.len(), 10, "{c}");
    assert_eq!(modules[0], "mod0");
    let installed = c["installed"].as_array().unwrap();
    let agenda = installed.iter().find(|s| s["name"] == "revisar-agenda").unwrap_or_else(|| panic!("{c}"));
    assert_eq!(agenda["description"], "faz revisar-agenda");
}

#[test]
fn context_survives_garbage_files() {
    let r = git_repo("sk-ctx-garbage");
    write(&r.join(".git/fullchico/analysis.json"), "isto não é json");
    write(&r.join("graphify-out/graph.json"), "{ quebrado");
    write(&r.join("GLOSSARY.md"), "");
    let c = context(&r);
    assert_eq!(c["modules"], json!([]));
    assert_eq!(c["stack"], "");
}

// ---- mapa, aceite e apply ----

#[test]
fn local_skill_accepted_and_present_applies() {
    let r = git_repo("sk-local-ok");
    good_skill(&r, "revisar-agenda");
    cfg(&r, r#"{"skills":{"revisar-agenda":{"source":"local","description":"revisa a agenda"}}}"#);
    accept(&r, &["skills.revisar-agenda"]);
    let (code, out) = reg_cmd(&r, "apply", &[]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("revisar-agenda: presente"), "{out}");
    let (code, out) = reg_cmd(&r, "skills", &["list"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("revisar-agenda") && out.contains("presente"), "{out}");
}

#[test]
fn skills_sh_skill_accepted_but_absent_is_refused_with_the_install_command() {
    let r = git_repo("sk-sh-absent");
    cfg(&r, r#"{"skills":{"vercel-react-best-practices":{"source":"skills.sh:vercel-labs/agent-skills@vercel-react-best-practices","description":"boas práticas React"}}}"#);
    accept(&r, &["skills.vercel-react-best-practices"]);
    let (code, out) = reg_cmd(&r, "apply", &[]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("npx skills add vercel-labs/agent-skills@vercel-react-best-practices"), "{out}");
    assert!(out.contains("-a claude-code"), "{out}");
    assert!(!r.join(".claude/skills/vercel-react-best-practices").exists(), "o apply não baixa nada");
    let (_, list) = reg_cmd(&r, "skills", &["list"]);
    assert!(list.contains("ausente"), "{list}");
    // instalada (por quem rodou o comando), o apply passa
    good_skill(&r, "vercel-react-best-practices");
    let (code, out) = reg_cmd(&r, "apply", &[]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("vercel-react-best-practices: presente"), "{out}");
}

#[test]
fn skill_without_accept_does_not_count() {
    let r = git_repo("sk-no-accept");
    good_skill(&r, "revisar-agenda");
    cfg(&r, r#"{"skills":{"revisar-agenda":{"source":"local","description":"revisa a agenda"}}}"#);
    let (code, out) = reg_cmd(&r, "apply", &[]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("sem aceite do dono: skills.revisar-agenda"), "{out}");
    assert!(!out.contains("revisar-agenda: presente"), "{out}");
    let (_, list) = reg_cmd(&r, "skills", &["list"]);
    assert!(list.contains("sem aceite"), "{list}");
    // aceita e depois alterada no mapa: o aceite deixa de valer
    accept(&r, &["skills.revisar-agenda"]);
    cfg(&r, r#"{"skills":{"revisar-agenda":{"source":"local","description":"OUTRA"}}}"#);
    let (code, out) = reg_cmd(&r, "apply", &[]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains(CHANGED), "{out}");
}

#[test]
fn invalid_definitions_are_refused() {
    let r = git_repo("sk-invalid");
    skill_md(&r, "sem-front", "só texto\n");
    skill_md(&r, "sem-desc", "---\nname: sem-desc\n---\ncorpo\n");
    good_skill(&r, "fmt-ruim");
    cfg(
        &r,
        r#"{"skills":{
        "sem-front":{"source":"local","description":"d"},
        "sem-desc":{"source":"local","description":"d"},
        "nao-existe":{"source":"local","description":"d"},
        "fonte-ruim":{"source":"github:x/y","description":"d"},
        "fmt-ruim":{"source":"skills.sh:sem-arroba","description":"d"},
        "outro-nome":{"source":"skills.sh:a/b@diferente","description":"d"},
        "a.b":{"source":"local","description":"d"},
        "sem-descricao-no-mapa":{"source":"local"},
        "texto":"local"}}"#,
    );
    let ids = ["sem-front", "sem-desc", "nao-existe", "fonte-ruim", "fmt-ruim", "outro-nome", "sem-descricao-no-mapa", "texto"];
    accept(&r, &ids.iter().map(|i| format!("skills.{i}")).collect::<Vec<_>>().iter().map(String::as_str).collect::<Vec<_>>());
    let (code, out) = reg_cmd(&r, "apply", &[]);
    assert_eq!(code, 1, "{out}");
    for (name, why) in [
        ("sem-front", "frontmatter"),
        ("sem-desc", "description"),
        ("nao-existe", "SKILL.md"),
        ("fonte-ruim", "source"),
        ("fmt-ruim", "<dono>/<repo>@<skill>"),
        ("outro-nome", "diferente"),
        ("sem-descricao-no-mapa", "description"),
        ("texto", "não é um objeto"),
    ] {
        let line = out.lines().find(|l| l.starts_with(&format!("{name}:"))).unwrap_or_else(|| panic!("{name}: {out}"));
        assert!(line.contains(why), "{name} deveria citar `{why}`: {line}");
    }
    assert!(!out.contains(": presente"), "{out}");
}

#[test]
fn registry_save_refuses_a_bad_skill_id() {
    let r = git_repo("sk-bad-id");
    let (code, out) = save(&r, &json!({"decisions": [{"id": "skills.a/b", "answer": "no"}]}).to_string());
    assert_eq!(code, 2, "{out}");
    let (code, out) = save(&r, &json!({"decisions": [{"id": "skills.ok-nome", "answer": "no"}]}).to_string());
    assert_eq!(code, 0, "{out}");
}

#[test]
fn list_without_skills_in_the_map_says_so() {
    let r = git_repo("sk-list-empty");
    let (code, out) = reg_cmd(&r, "skills", &["list"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("nenhuma skill"), "{out}");
}

#[test]
fn unknown_skills_subcommand_exits_2() {
    let r = git_repo("sk-usage");
    let (code, out) = reg_cmd(&r, "skills", &["voar"]);
    assert_eq!(code, 2, "{out}");
}

// ---- doctor ----

fn doctor_findings(r: &std::path::Path, home: &std::path::Path, path: Option<&std::ffi::OsStr>) -> Vec<Value> {
    let mut c = std::process::Command::new(env!("CARGO_BIN_EXE_fullchico"));
    c.args(["doctor", "--json"]).current_dir(r).env("HOME", home);
    if let Some(p) = path {
        c.env("PATH", p);
    }
    let o = c.output().unwrap();
    serde_json::from_slice::<Value>(&o.stdout).unwrap().as_array().unwrap().clone()
}

fn finding<'a>(all: &'a [Value], id: &str) -> &'a Value {
    all.iter().find(|f| f["id"] == id).unwrap_or_else(|| panic!("sem o achado {id}"))
}

#[test]
fn check_flags_an_accepted_skill_that_is_absent_or_broken() {
    let r = git_repo("sk-check");
    skill_md(&r, "quebrada", "sem frontmatter\n");
    cfg(&r, r#"{"skills":{"quebrada":{"source":"local","description":"d"},"remota":{"source":"skills.sh:a/b@remota","description":"d"},"nao-aceita":{"source":"skills.sh:a/b@nao-aceita","description":"d"}}}"#);
    accept(&r, &["skills.quebrada", "skills.remota"]);
    reg_cmd(&r, "apply", &[]); // o apply grava o relatório de conferência que o doctor lê
    let all = doctor_findings(&r, &unique_home(), None);
    assert_eq!(finding(&all, "project.skill.quebrada.invalid")["ok"], false);
    let missing = finding(&all, "project.skill.remota.missing");
    assert!(missing["fix"].as_str().unwrap().contains("npx skills add a/b@remota"), "{missing}");
    assert!(!all.iter().any(|f| f["id"].as_str().unwrap().contains("nao-aceita")), "sem aceite não é cobrado pelo doctor");
    good_skill(&r, "remota");
    write(&r.join(".claude/skills/quebrada/SKILL.md"), "---\nname: quebrada\ndescription: agora vale\n---\n");
    reg_cmd(&r, "apply", &[]);
    let all = doctor_findings(&r, &unique_home(), None);
    assert!(!all.iter().any(|f| f["id"].as_str().unwrap().starts_with("project.skill.")), "{all:?}");
}

#[test]
fn machine_doctor_asks_for_find_skills_and_npx_as_recommended() {
    let r = git_repo("sk-machine");
    let home = unique_home();
    let all = doctor_findings(&r, &home, None);
    let f = finding(&all, "machine.find-skills");
    assert_eq!((f["ok"].clone(), f["level"].clone()), (json!(false), json!("recommended")), "{f}");
    assert!(f["fix"].as_str().unwrap().contains("npx skills add vercel-labs/skills@find-skills"), "{f}");
    write(&home.join(".agents/skills/find-skills/SKILL.md"), "---\nname: find-skills\ndescription: x\n---\n");
    assert_eq!(finding(&doctor_findings(&r, &home, None), "machine.find-skills")["ok"], true);
    let home2 = unique_home();
    write(&home2.join(".claude/skills/find-skills/SKILL.md"), "---\nname: find-skills\ndescription: x\n---\n");
    assert_eq!(finding(&doctor_findings(&r, &home2, None), "machine.find-skills")["ok"], true);
}

#[test]
fn machine_doctor_flags_a_missing_npx() {
    let r = git_repo("sk-npx");
    let empty = temp("sk-npx-emptybin");
    // PATH só com o git (o doctor precisa dele); sem npx
    let git = String::from_utf8(std::process::Command::new("which").arg("git").output().unwrap().stdout).unwrap();
    let gitdir = std::path::Path::new(git.trim()).parent().unwrap().to_path_buf();
    let bin = temp("sk-npx-bin");
    std::os::unix::fs::symlink(gitdir.join("git"), bin.join("git")).unwrap();
    let path = std::env::join_paths([bin, empty]).unwrap();
    let all = doctor_findings(&r, &unique_home(), Some(&path));
    let f = finding(&all, "machine.npx");
    assert_eq!((f["ok"].clone(), f["level"].clone()), (json!(false), json!("recommended")), "{f}");
}
