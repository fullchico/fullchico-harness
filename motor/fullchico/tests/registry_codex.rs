//! Registro: o espelho do Codex (`.codex/`), derivado do que o `apply` escreveu no Claude.
mod common;
use common::reg::*;
use common::*;

const MAP: &str = r#"{"version":1,"hooks":{"fluxo":{"event":"UserPromptSubmit","command":"\"$CLAUDE_PROJECT_DIR\"/.claude/hooks/f.sh","timeout":10},"fmt":{"event":"PostToolUse","matcher":"Edit|Write","command":"echo fmt"}}}"#;

fn script(r: &Path) {
    write(&r.join(".claude/hooks/f.sh"), "#!/bin/sh\nexit 0\n");
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(r.join(".claude/hooks/f.sh"), fs::Permissions::from_mode(0o755)).unwrap();
}

#[test]
fn hooks_are_mirrored_with_codex_command_and_matcher_idempotently() {
    let r = git_repo("cx-a");
    script(&r);
    cfg(&r, MAP);
    accept(&r, &["hooks.fluxo", "hooks.fmt"]);
    let (code, out) = reg_cmd(&r, "apply", &[]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("/hooks"), "deve avisar da aprovação do Codex: {out}");
    let h = json_of(&r, ".codex/hooks.json");
    let f = &h["hooks"]["UserPromptSubmit"][0]["hooks"][0];
    assert_eq!(f["command"], "\"$(git rev-parse --show-toplevel)\"/.claude/hooks/f.sh");
    assert_eq!(f["timeout"], 10);
    assert_eq!(h["hooks"]["PostToolUse"][0]["matcher"], "Edit|Write|apply_patch");
    assert_eq!(read_cfg(&r)["owned"]["codex_hooks"].as_array().unwrap().len(), 2);
    let (hooks, map) = (fs::read_to_string(r.join(".codex/hooks.json")).unwrap(), fs::read_to_string(r.join(".claude/fullchico-map.json")).unwrap());
    let (_, again) = reg_cmd(&r, "apply", &[]);
    assert!(again.contains("sem mudança no Codex"), "{again}");
    assert_eq!(fs::read_to_string(r.join(".codex/hooks.json")).unwrap(), hooks);
    assert_eq!(fs::read_to_string(r.join(".claude/fullchico-map.json")).unwrap(), map);
}

#[test]
fn removing_a_hook_removes_only_ours_from_codex() {
    let r = git_repo("cx-b");
    script(&r);
    write(&r.join(".codex/hooks.json"), r#"{"hooks":{"Stop":[{"hooks":[{"type":"command","command":"echo time"}]}]}}"#);
    cfg(&r, MAP);
    accept(&r, &["hooks.fluxo"]);
    reg_cmd(&r, "apply", &[]);
    assert!(json_of(&r, ".codex/hooks.json")["hooks"]["UserPromptSubmit"].is_array());
    let mut doc = read_cfg(&r);
    doc.as_object_mut().unwrap().remove("hooks");
    cfg(&r, &doc.to_string());
    let (code, out) = reg_cmd(&r, "apply", &[]);
    assert_eq!(code, 0, "{out}");
    let h = json_of(&r, ".codex/hooks.json");
    assert!(h["hooks"].get("UserPromptSubmit").is_none());
    assert_eq!(h["hooks"]["Stop"][0]["hooks"][0]["command"], "echo time");
}

#[test]
fn event_unknown_to_codex_is_reported_not_faked() {
    let r = git_repo("cx-c");
    cfg(&r, r#"{"version":1,"hooks":{"w":{"event":"WorktreeCreate","command":"echo w"}}}"#);
    accept(&r, &["hooks.w"]);
    let (code, out) = reg_cmd(&r, "apply", &[]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("não espelhado no Codex") && out.contains("WorktreeCreate"), "{out}");
    assert!(!r.join(".codex/hooks.json").exists());
}

const GUARD: &str = r#"{"version":1,"guardrails":{"deny":["Read(./.env)","Read(./secrets/**)","Bash(rm -rf*)"],"ask":["Bash(git push*)","Edit(./x)"],"allow":["Bash(npm test)"]}}"#;

#[test]
fn guardrails_become_codex_file_block_and_command_rules() {
    let r = git_repo("cx-d");
    cfg(&r, GUARD);
    accept(&r, &["guardrails.deny:Read(./.env)", "guardrails.deny:Read(./secrets/**)", "guardrails.deny:Bash(rm -rf*)", "guardrails.ask:Bash(git push*)", "guardrails.ask:Edit(./x)", "guardrails.allow:Bash(npm test)"]);
    let (code, out) = reg_cmd(&r, "apply", &[]);
    assert_eq!(code, 0, "{out}");
    let toml = fs::read_to_string(r.join(".codex/config.toml")).unwrap();
    assert!(toml.starts_with("# >>> fullchico"), "{toml}");
    assert!(toml.contains("default_permissions = \"fullchico\""), "{toml}");
    assert!(toml.contains("permissions.fullchico.extends = \":workspace\""), "{toml}");
    assert!(toml.contains("\":project_roots\".\".env\" = \"none\""), "{toml}");
    assert!(toml.contains("\":project_roots\".\"secrets/**\" = \"none\""), "{toml}");
    assert!(toml.contains("glob_scan_max_depth"), "{toml}");
    let rules = fs::read_to_string(r.join(".codex/rules/fullchico.rules")).unwrap();
    assert!(rules.contains("prefix_rule(pattern=[\"rm\", \"-rf\"], decision=\"forbidden\")"), "{rules}");
    assert!(rules.contains("prefix_rule(pattern=[\"git\", \"push\"], decision=\"prompt\")"), "{rules}");
    assert!(!rules.contains("npm"), "allow de comando exato não vira prefixo: {rules}");
    assert!(out.contains("Edit(./x)") && out.contains("não espelhado"), "ask de arquivo é dito: {out}");
    assert!(out.contains("npm test") && out.contains("não espelhado"), "{out}");
    let (_, again) = reg_cmd(&r, "apply", &[]);
    assert!(again.contains("sem mudança"), "{again}");
    assert_eq!(fs::read_to_string(r.join(".codex/config.toml")).unwrap(), toml);
}

#[test]
fn team_codex_config_keeps_its_content_and_default_permissions_conflict_is_refused() {
    let r = git_repo("cx-e");
    write(&r.join(".codex/config.toml"), "model = \"gpt-5\"\n\n[features]\nhooks = true\n");
    cfg(&r, r#"{"version":1,"guardrails":{"deny":["Read(./.env)"]}}"#);
    accept(&r, &["guardrails.deny:Read(./.env)"]);
    let (code, out) = reg_cmd(&r, "apply", &[]);
    assert_eq!(code, 0, "{out}");
    let toml = fs::read_to_string(r.join(".codex/config.toml")).unwrap();
    assert!(toml.contains("model = \"gpt-5\"") && toml.contains("[features]\nhooks = true"), "{toml}");
    assert!(toml.find("# >>> fullchico").unwrap() < toml.find("model =").unwrap(), "o bloco vai antes, sem engolir chaves do time: {toml}");
    // some do mapa: o bloco sai e o resto fica
    cfg(&r, r#"{"version":1}"#);
    reg_cmd(&r, "apply", &[]);
    assert_eq!(fs::read_to_string(r.join(".codex/config.toml")).unwrap(), "model = \"gpt-5\"\n\n[features]\nhooks = true\n");

    let r2 = git_repo("cx-f");
    write(&r2.join(".codex/config.toml"), "default_permissions = \":workspace\"\n");
    cfg(&r2, r#"{"version":1,"guardrails":{"deny":["Read(./.env)"]}}"#);
    accept(&r2, &["guardrails.deny:Read(./.env)"]);
    let (code2, out2) = reg_cmd(&r2, "apply", &[]);
    assert_eq!(code2, 1, "{out2}");
    assert!(out2.contains("default_permissions"), "{out2}");
    assert_eq!(fs::read_to_string(r2.join(".codex/config.toml")).unwrap(), "default_permissions = \":workspace\"\n");
}

#[test]
fn team_rules_file_is_not_touched() {
    let r = git_repo("cx-g");
    write(&r.join(".codex/rules/fullchico.rules"), "prefix_rule(pattern=[\"ls\"], decision=\"allow\")\n");
    cfg(&r, r#"{"version":1,"guardrails":{"deny":["Bash(rm -rf*)"]}}"#);
    accept(&r, &["guardrails.deny:Bash(rm -rf*)"]);
    let (code, out) = reg_cmd(&r, "apply", &[]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("é do time"), "{out}");
    assert_eq!(fs::read_to_string(r.join(".codex/rules/fullchico.rules")).unwrap(), "prefix_rule(pattern=[\"ls\"], decision=\"allow\")\n");
}

#[test]
fn root_by_env_works_outside_git_with_pwd_in_codex() {
    let r = temp("cx-nogit");
    script(&r);
    let home = unique_home();
    let elsewhere = temp("cx-nogit-cwd");
    let o = std::process::Command::new(env!("CARGO_BIN_EXE_fullchico"))
        .args(["add", "hook", "fluxo"])
        .current_dir(&elsewhere)
        .env("HOME", &home)
        .env("FULLCHICO_ROOT", &r)
        .stdin(std::process::Stdio::piped())
        .spawn()
        .and_then(|mut c| {
            use std::io::Write;
            c.stdin.take().unwrap().write_all(br#"{"event":"UserPromptSubmit","command":"\"$CLAUDE_PROJECT_DIR\"/.claude/hooks/f.sh","timeout":10}"#)?;
            c.wait_with_output()
        })
        .unwrap();
    let out = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    assert_eq!(o.status.code(), Some(0), "{out}");
    assert!(r.join(".claude/settings.json").exists(), "grava na raiz dada: {out}");
    assert!(!elsewhere.join(".claude").exists(), "não grava onde rodou");
    let h = json_of(&r, ".codex/hooks.json");
    assert_eq!(h["hooks"]["UserPromptSubmit"][0]["hooks"][0]["command"], "\"$PWD\"/.claude/hooks/f.sh");
}

#[test]
fn whole_tool_deny_becomes_codex_pretooluse_gate_and_goes_away_on_remove() {
    let r = git_repo("cx-gate");
    cfg(&r, r#"{"version":1,"guardrails":{"deny":["Bash","Write","Edit","WebFetch"]}}"#);
    accept(&r, &["guardrails.deny:Bash", "guardrails.deny:Write", "guardrails.deny:Edit", "guardrails.deny:WebFetch"]);
    let (code, out) = reg_cmd(&r, "apply", &[]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("Bash: espelhado no Codex como gancho"), "{out}");
    assert!(out.contains("WebFetch: não espelhado no Codex, os ganchos do Codex não interceptam"), "{out}");
    let h = json_of(&r, ".codex/hooks.json");
    let pre = h["hooks"]["PreToolUse"].as_array().unwrap();
    let matchers: Vec<_> = pre.iter().map(|e| e["matcher"].as_str().unwrap().to_string()).collect();
    assert_eq!(matchers, vec!["^Bash$", "^apply_patch$"], "um gancho por matcher (Write e Edit juntos)");
    let cmd = pre[0]["hooks"][0]["command"].as_str().unwrap();
    let o = std::process::Command::new("sh").args(["-c", cmd]).output().unwrap();
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(v["hookSpecificOutput"]["permissionDecision"], "deny");
    let (_, again) = reg_cmd(&r, "apply", &[]);
    assert!(again.contains("guard-bash: sem mudança no Codex"), "{again}");
    let (_, after) = reg_cmd(&r, "remove", &["guardrail", "deny", "Bash"]);
    assert!(after.contains("guard-bash: removido"), "{after}");
    let h = json_of(&r, ".codex/hooks.json");
    assert_eq!(h["hooks"]["PreToolUse"].as_array().unwrap().len(), 1);
}
