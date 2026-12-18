//! Doctor: ponytail e skills do Matt no projeto, rtk na máquina, settings legível e o mapa.
mod common;
use common::reg::*;
use common::*;

fn doc(r: &Path, name: &str) -> (i32, serde_json::Value) {
    let (code, out) = doctor(r, &["--json"], &temp(&format!("{name}-h")));
    (code, serde_json::from_str(&out).unwrap())
}

fn ok(v: &serde_json::Value, id: &str) -> bool {
    finding(v, id)["ok"].as_bool().unwrap()
}

#[test]
fn empty_project_fails_the_matt_minimum_and_only_recommends_the_rest() {
    let r = git_repo("doc-empty");
    let (code, v) = doc(&r, "doc-empty");
    assert_eq!(code, 1);
    assert!(!ok(&v, "project.matt-skills"));
    assert_eq!(finding(&v, "project.matt-skills")["level"], "required");
    assert_eq!(finding(&v, "project.ponytail")["level"], "required", "o ponytail vem no mínimo");
    assert_eq!(finding(&v, "project.find-skills")["level"], "recommended");
    assert!(ok(&v, "project.settings"), "settings ausente é legível (vazio)");
    assert!(finding(&v, "project.matt-skills")["fix"].as_str().unwrap().contains("--skill grilling --skill domain-modeling --skill grill-with-docs"));
}

#[test]
fn the_minimum_in_the_project_folder_or_an_enabled_plugin_passes() {
    let r = git_repo("doc-skills");
    write(&r.join(".agents/skills/grilling/SKILL.md"), "s\n");
    let (code, v) = doc(&r, "doc-skills");
    assert_eq!(code, 1, "só o grilling não basta: falta domain-modeling");
    assert!(!ok(&v, "project.matt-skills"));
    write(&r.join(".claude/skills/domain-modeling/SKILL.md"), "s\n");
    write(&r.join(".agents/skills/ponytail/SKILL.md"), "s\n");
    let (code, v) = doc(&r, "doc-skills");
    assert_eq!(code, 0);
    assert!(ok(&v, "project.matt-skills"));
    let p = git_repo("doc-plugins");
    write(&p.join(".claude/settings.json"), r#"{"enabledPlugins":{"mattpocock-skills@claude-plugins-official":true}}"#);
    assert!(ok(&doc(&p, "doc-plugins").1, "project.matt-skills"));
    let half = git_repo("doc-half");
    write(&half.join(".agents/skills/ponytail/SKILL.md"), "s\n");
    let v = doc(&half, "doc-half").1;
    assert!(!ok(&v, "project.skills-both-agents"), "só numa das pastas");
    assert!(finding(&v, "project.skills-both-agents")["detail"].as_str().unwrap().contains("ponytail"));
    let off = git_repo("doc-off");
    write(&off.join(".claude/settings.json"), r#"{"enabledPlugins":{"mattpocock-skills@claude-plugins-official":false}}"#);
    assert!(!ok(&doc(&off, "doc-off").1, "project.matt-skills"), "plugin desligado não conta");
}

#[test]
fn skills_only_in_the_user_home_do_not_count() {
    let r = git_repo("doc-home");
    let home = temp("doc-home-h");
    for n in ["grilling", "domain-modeling", "find-skills", "ponytail"] {
        write(&home.join(".agents/skills").join(n).join("SKILL.md"), "s\n");
    }
    let (code, out) = doctor(&r, &["--json"], &home);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(code, 1, "{out}");
    assert!(!ok(&v, "project.matt-skills") && !ok(&v, "project.find-skills"), "tudo vive no projeto");
}

#[test]
fn unreadable_settings_is_required() {
    let r = git_repo("doc-bad-settings");
    write(&r.join(".claude/settings.json"), "{oops");
    let (code, v) = doc(&r, "doc-bad-settings");
    assert_eq!(code, 1);
    assert!(!ok(&v, "project.settings"));
}

#[test]
fn rtk_is_recommended_and_found_on_the_path() {
    let r = git_repo("doc-rtk");
    let (_, v) = doc(&r, "doc-rtk");
    let f = finding(&v, "machine.rtk");
    assert_eq!((f["level"].as_str(), f["ok"].as_bool()), (Some("recommended"), Some(false)));
    let path = fake_rtk();
    let o = Command::new(env!("CARGO_BIN_EXE_fullchico")).args(["doctor", r.to_str().unwrap(), "--json"]).env("PATH", path).env("HOME", temp("doc-rtk-h")).output().unwrap();
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert!(ok(&v, "machine.rtk"));
}

#[test]
fn a_hook_of_the_map_without_its_program_and_an_invalid_agent_are_reported() {
    let r = git_repo("doc-map");
    cfg(&r, r#"{"hooks":{"fmt":{"event":"PostToolUse","command":"./scripts/nao-existe.sh"}},"agents":{"x":{"description":"d","model":"opus","instructions":"i"}}}"#);
    let (_, v) = doc(&r, "doc-map");
    assert!(!ok(&v, "project.registry.hooks.fmt.invalid"));
    assert!(!ok(&v, "project.agent.x.invalid"));
}

#[test]
fn doctor_writes_nothing() {
    let r = git_repo("doc-readonly");
    cfg(&r, AGENTS_MAP);
    let before = snapshot(&r);
    doc(&r, "doc-readonly");
    assert_eq!(before, snapshot(&r));
    assert!(!r.join(".git/fullchico").exists());
}
