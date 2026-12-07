//! Registro — submódulo hooks: ganchos personalizados no settings.
mod common;
use common::reg::*;
use common::*;

#[test]
fn apply_writes_the_hook_and_records_the_owner_idempotently() {
    let r = git_repo("reg-p");
    write(&r.join(".claude/settings.json"), r#"{"model":"sonnet","hooks":{"Stop":[{"hooks":[{"type":"command","command":"echo time"}]}]}}"#);
    cfg(&r, HOOK_MAP);
    accept(&r, &["hooks.fmt"]);
    let (code, out) = reg_cmd(&r, "apply", &[]);
    assert_eq!(code, 0, "{out}");
    let s = json_of(&r, ".claude/settings.json");
    assert_eq!(s["model"], "sonnet");
    assert_eq!(s["hooks"]["Stop"][0]["hooks"][0]["command"], "echo time");
    let e = &s["hooks"]["PostToolUse"][0];
    assert_eq!(e["matcher"], "Edit|Write");
    assert_eq!(e["hooks"][0]["type"], "command");
    assert_eq!(e["hooks"][0]["timeout"], 30);
    assert_eq!(e["hooks"][0]["statusMessage"], "Formatando");
    assert_eq!(read_cfg(&r)["owned"]["hooks"][0]["id"], "fmt");
    let (settings, map) = (fs::read_to_string(r.join(".claude/settings.json")).unwrap(), fs::read_to_string(r.join(".claude/fullchico-map.json")).unwrap());
    let (_, again) = reg_cmd(&r, "apply", &[]);
    assert!(again.contains("sem mudança"), "{again}");
    assert_eq!(fs::read_to_string(r.join(".claude/settings.json")).unwrap(), settings);
    assert_eq!(fs::read_to_string(r.join(".claude/fullchico-map.json")).unwrap(), map);
}

#[test]
fn apply_refuses_unknown_hook_event_listing_the_valid_ones() {
    let r = git_repo("reg-q");
    cfg(&r, r#"{"hooks":{"x":{"event":"PosTool","command":"echo"}}}"#);
    accept(&r, &["hooks.x"]);
    let (code, out) = reg_cmd(&r, "apply", &[]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("PosTool") && out.contains("PreToolUse"), "{out}");
    assert!(!r.join(".claude/settings.json").exists());
}

#[test]
fn removing_a_hook_from_the_map_removes_only_ours() {
    let r = git_repo("reg-r");
    write(&r.join(".claude/settings.json"), r#"{"hooks":{"PostToolUse":[{"matcher":"Bash","hooks":[{"type":"command","command":"echo time"}]}]}}"#);
    cfg(&r, HOOK_MAP);
    accept(&r, &["hooks.fmt"]);
    reg_cmd(&r, "apply", &[]);
    assert_eq!(json_of(&r, ".claude/settings.json")["hooks"]["PostToolUse"].as_array().unwrap().len(), 2);
    let mut doc = read_cfg(&r);
    doc.as_object_mut().unwrap().remove("hooks");
    cfg(&r, &doc.to_string());
    let (code, out) = reg_cmd(&r, "apply", &[]);
    assert_eq!(code, 0, "{out}");
    let s = json_of(&r, ".claude/settings.json");
    assert_eq!(s["hooks"]["PostToolUse"].as_array().unwrap().len(), 1);
    assert_eq!(s["hooks"]["PostToolUse"][0]["hooks"][0]["command"], "echo time");
    assert!(read_cfg(&r).get("owned").is_none());
}

#[test]
fn identical_team_hook_is_not_touched_nor_removed() {
    let r = git_repo("reg-s");
    write(&r.join(".claude/settings.json"), r#"{"hooks":{"PostToolUse":[{"matcher":"Edit|Write","hooks":[{"type":"command","command":"npm run fmt","timeout":30,"statusMessage":"Formatando"}]}]}}"#);
    cfg(&r, HOOK_MAP);
    accept(&r, &["hooks.fmt"]);
    let (code, out) = reg_cmd(&r, "apply", &[]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("do time") && out.contains("fmt"), "{out}");
    assert!(read_cfg(&r).get("owned").is_none());
    cfg(&r, r#"{"version":1}"#);
    reg_cmd(&r, "apply", &[]);
    assert_eq!(json_of(&r, ".claude/settings.json")["hooks"]["PostToolUse"].as_array().unwrap().len(), 1);
}

use std::os::unix::fs::PermissionsExt;

fn script(r: &Path, rel: &str, mode: u32) {
    write(&r.join(rel), "#!/bin/sh\nexit 0\n");
    fs::set_permissions(r.join(rel), fs::Permissions::from_mode(mode)).unwrap();
}

/// Mapa com um gancho `h` (PostToolUse) de comando `command`, aceito; devolve (código, saída) do `apply`.
fn apply_command(r: &Path, command: &str) -> (i32, String) {
    cfg(r, &serde_json::json!({"version": 1, "hooks": {"h": {"event": "PostToolUse", "command": command}}}).to_string());
    accept(r, &["hooks.h"]);
    reg_cmd(r, "apply", &[])
}

#[test]
fn hook_whose_program_does_not_exist_is_refused_and_not_written() {
    let r = git_repo("reg-h-noprog");
    for command in ["programa-que-nao-existe-xyz --x", "./scripts/sumiu.sh", "${CLAUDE_PROJECT_DIR}/scripts/sumiu.sh arg", "\"${CLAUDE_PROJECT_DIR}/scripts/sumiu.sh\""] {
        let (code, out) = apply_command(&r, command);
        assert_eq!(code, 1, "{command}: {out}");
        assert!(out.contains("h: ") && out.contains("não existe") && out.contains("não gravei"), "{command}: {out}");
        assert!(!r.join(".claude/settings.json").exists(), "{command}");
    }
}

#[test]
fn hook_program_must_be_executable_or_in_the_path() {
    let r = git_repo("reg-h-exec");
    script(&r, "scripts/ok.sh", 0o755);
    script(&r, "scripts/sem-x.sh", 0o644);
    for command in ["${CLAUDE_PROJECT_DIR}/scripts/ok.sh --flag", "$CLAUDE_PROJECT_DIR/scripts/ok.sh", "./scripts/ok.sh", "scripts/ok.sh", "echo ok", "FOO=1 echo ok"] {
        let (code, out) = apply_command(&r, command);
        assert_eq!(code, 0, "{command}: {out}");
    }
    let (code, out) = apply_command(&r, "${CLAUDE_PROJECT_DIR}/scripts/sem-x.sh");
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("não é executável"), "{out}");
    // um diretório com esse nome não é programa
    let (code, out) = apply_command(&r, "${CLAUDE_PROJECT_DIR}/scripts");
    assert_eq!(code, 1, "{out}");
}

#[test]
fn hook_run_by_a_shell_dash_c_is_accepted_without_checking_the_inner_command() {
    let r = git_repo("reg-h-shc");
    for command in ["sh -c 'programa-inexistente-xyz'", "bash -c \"outro-inexistente\"", "/bin/sh -c 'x'"] {
        let (code, out) = apply_command(&r, command);
        assert_eq!(code, 0, "{command}: {out}");
    }
}

#[test]
fn hook_with_an_empty_command_is_refused() {
    let r = git_repo("reg-h-empty");
    for command in ["", "   ", "\t"] {
        let (code, out) = apply_command(&r, command);
        assert_eq!(code, 1, "{command:?}: {out}");
        assert!(out.contains("sem `command`") && out.contains("não gravei"), "{command:?}: {out}");
        assert!(!r.join(".claude/settings.json").exists());
    }
    cfg(&r, r#"{"version":1,"hooks":{"h":{"event":"Stop"}}}"#);
    accept(&r, &["hooks.h"]);
    let (code, out) = reg_cmd(&r, "apply", &[]);
    assert_eq!(code, 1, "sem a chave `command`: {out}");
}

fn hook_entries(r: &Path, event: &str) -> Vec<serde_json::Value> {
    json_of(r, ".claude/settings.json")["hooks"][event].as_array().cloned().unwrap_or_default()
}

#[test]
fn changing_the_identity_of_a_hook_replaces_the_old_native_entry() {
    let r = git_repo("reg-h-ident");
    cfg(&r, r#"{"version":1,"hooks":{"h":{"event":"PostToolUse","matcher":"Edit","command":"echo um"}}}"#);
    accept(&r, &["hooks.h"]);
    assert_eq!(reg_cmd(&r, "apply", &[]).0, 0);
    assert_eq!(hook_entries(&r, "PostToolUse").len(), 1);
    // (campo, valor novo): cada mudança de identidade remove a entrada antiga e cria a nova
    for (field, value) in [("matcher", "Write"), ("command", "echo dois")] {
        let mut doc = read_cfg(&r);
        doc["hooks"]["h"][field] = serde_json::json!(value);
        cfg(&r, &doc.to_string());
        accept(&r, &["hooks.h"]);
        let (code, out) = reg_cmd(&r, "apply", &[]);
        assert_eq!(code, 0, "{field}: {out}");
        let list = hook_entries(&r, "PostToolUse");
        assert_eq!(list.len(), 1, "{field}: a entrada antiga saiu: {list:?}");
        let (m, c) = (list[0]["matcher"].clone(), list[0]["hooks"][0]["command"].clone());
        match field {
            "matcher" => assert!(m == "Write" && c == "echo um", "{list:?}"),
            _ => assert!(m == "Write" && c == "echo dois", "{list:?}"),
        }
        assert_eq!(read_cfg(&r)["owned"]["hooks"].as_array().unwrap().len(), 1, "{field}");
    }
    // evento diferente: sai de PostToolUse e vai para Stop
    let mut doc = read_cfg(&r);
    doc["hooks"]["h"]["event"] = serde_json::json!("Stop");
    cfg(&r, &doc.to_string());
    accept(&r, &["hooks.h"]);
    assert_eq!(reg_cmd(&r, "apply", &[]).0, 0);
    let s = json_of(&r, ".claude/settings.json");
    assert!(s["hooks"].get("PostToolUse").is_none(), "{s}");
    assert_eq!(s["hooks"]["Stop"].as_array().unwrap().len(), 1);
}

#[test]
fn hook_edited_by_hand_is_left_alone_when_it_leaves_the_map() {
    let r = git_repo("reg-h-hand");
    cfg(&r, HOOK_MAP);
    accept(&r, &["hooks.fmt"]);
    assert_eq!(reg_cmd(&r, "apply", &[]).0, 0);
    let settings = fs::read_to_string(r.join(".claude/settings.json")).unwrap().replace("npm run fmt", "npm run format");
    write(&r.join(".claude/settings.json"), &settings);
    let mut doc = read_cfg(&r);
    doc.as_object_mut().unwrap().remove("hooks");
    cfg(&r, &doc.to_string());
    let (code, out) = reg_cmd(&r, "apply", &[]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("fmt") && out.contains("alterada à mão") && out.contains("não toquei"), "{out}");
    assert_eq!(fs::read_to_string(r.join(".claude/settings.json")).unwrap(), settings, "a edição do time fica");
    assert!(read_cfg(&r).get("owned").is_none(), "o dono deixa de valer");
}

#[test]
fn malformed_hooks_in_settings_are_refused_without_overwriting() {
    for (i, body) in [r#"{"hooks":"texto"}"#, r#"{"hooks":[]}"#, r#"{"hooks":{"PostToolUse":"x"}}"#, r#"{"hooks":{"PostToolUse":{"a":1}}}"#].into_iter().enumerate() {
        let r = git_repo(&format!("reg-h-bad{i}"));
        write(&r.join(".claude/settings.json"), body);
        cfg(&r, HOOK_MAP);
        accept(&r, &["hooks.fmt"]);
        let (code, out) = reg_cmd(&r, "apply", &[]);
        assert_eq!(code, 1, "{body}: {out}");
        assert!(out.contains("formato esperado") && out.contains("não gravei"), "{body}: {out}");
        assert_eq!(fs::read_to_string(r.join(".claude/settings.json")).unwrap(), body);
    }
}

#[test]
fn doctor_flags_a_hook_whose_program_disappeared() {
    let r = git_repo("reg-h-doc");
    script(&r, "scripts/fmt.sh", 0o755);
    let (code, out) = apply_command(&r, "${CLAUDE_PROJECT_DIR}/scripts/fmt.sh");
    assert_eq!(code, 0, "{out}");
    assert!(!has_finding(&project_json(&r, "reg-h-doc", &temp("reg-h-doc-h")), "project.registry.hooks.h.invalid"));
    fs::remove_file(r.join("scripts/fmt.sh")).unwrap();
    reg_cmd(&r, "apply", &[]);
    let v = project_json(&r, "reg-h-doc", &temp("reg-h-doc-h"));
    let f = finding(&v, "project.registry.hooks.h.invalid");
    assert!(f["detail"].as_str().unwrap().contains("não existe"), "{f}");
    assert_eq!(f["ok"], false);
}

/// Caso real (clínica): o script do gancho existia no disco mas não estava commitado; o `apply` gravou o gancho em silêncio e os
/// worktrees dos implementadores não teriam o script. O `apply` avisa; commitado, o aviso some.
#[test]
fn apply_warns_when_the_hooks_script_in_the_project_is_not_committed() {
    let r = git_repo("reg-h-untracked");
    script(&r, "scripts/fmt.sh", 0o755);
    let (code, out) = apply_command(&r, "scripts/fmt.sh");
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("scripts/fmt.sh") && out.contains("commit"), "sem aviso do script fora do Git: {out}");
    Command::new("git").args(["add", "scripts/fmt.sh"]).current_dir(&r).output().unwrap();
    Command::new("git").args(["commit", "-qm", "script"]).current_dir(&r).output().unwrap();
    let (code, out) = reg_cmd(&r, "apply", &[]);
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains("não está commitado"), "{out}");
    // interpretador + script do projeto também é cobrado (contra-revisão), e `"$CLAUDE_PROJECT_DIR"/...` com aspas
    script(&r, "scripts/lint.sh", 0o755);
    for command in ["bash scripts/lint.sh", "sh -e scripts/lint.sh", "\"$CLAUDE_PROJECT_DIR\"/scripts/lint.sh"] {
        let (_, out) = apply_command(&r, command);
        assert!(out.contains("scripts/lint.sh") && out.contains("não está commitado"), "{command}: {out}");
    }
    // programa do PATH (fora do projeto) não é cobrado
    let (_, out) = apply_command(&r, "true");
    assert!(!out.contains("não está commitado"), "{out}");
}
