//! `fullchico add`: uma peça do harness num comando (mapa, aceite e arquivos nativos), sem commit e sem gravar o recusado.
mod common;
use common::reg::*;
use common::*;

fn add(r: &Path, args: &[&str], stdin: &str) -> (i32, String) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_fullchico"))
        .arg("add")
        .args(args)
        .current_dir(r)
        .env("HOME", unique_home())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(stdin.as_bytes()).unwrap();
    let o = child.wait_with_output().unwrap();
    (o.status.code().unwrap_or(-1), format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)))
}

fn commits(r: &Path) -> usize {
    git_s(r, &["rev-list", "--count", "--all"]).trim().parse().unwrap_or(0)
}

#[test]
fn happy_each_kind_lands_in_the_native_file_with_one_command() {
    let r = git_repo("add-happy");
    let (c, out) = add(&r, &["guardrail", "deny", "Read(./.env)"], "");
    assert_eq!(c, 0, "{out}");
    assert_eq!(json_of(&r, ".claude/settings.json")["permissions"]["deny"][0], "Read(./.env)");
    let (c, out) = add(&r, &["hook", "fluxo"], r#"{"event":"SessionStart","command":"printf '%s' hi"}"#);
    assert_eq!(c, 0, "{out}");
    assert_eq!(json_of(&r, ".claude/settings.json")["hooks"]["SessionStart"][0]["hooks"][0]["command"], "printf '%s' hi");
    let (c, out) = add(&r, &["agent", "revisor"], r#"{"description":"revisa","tools":["Read","Grep"],"instructions":"Leia e relate."}"#);
    assert_eq!(c, 0, "{out}");
    let a = fs::read_to_string(r.join(".claude/agents/revisor.md")).unwrap();
    assert!(a.contains("name: revisor") && a.contains("Leia e relate.") && !a.contains("VERDICT"), "{a}");
    let (c, out) = add(&r, &["mcp", "docs"], r#"{"command":"npx","args":["-y","docs-mcp"]}"#);
    assert_eq!(c, 0, "{out}");
    assert_eq!(json_of(&r, ".mcp.json")["mcpServers"]["docs"]["command"], "npx");
    assert_eq!(read_cfg(&r)["guardrails"]["deny"][0], "Read(./.env)", "o mapa guarda a peça");
}

#[test]
fn happy_repeating_the_same_piece_changes_nothing_and_never_commits() {
    let r = git_repo("add-idem");
    let before = commits(&r);
    add(&r, &["guardrail", "ask", "Bash(git push*)"], "");
    let settings = fs::read_to_string(r.join(".claude/settings.json")).unwrap();
    let (c, _) = add(&r, &["guardrail", "ask", "Bash(git push*)"], "");
    assert_eq!(c, 0);
    assert_eq!(fs::read_to_string(r.join(".claude/settings.json")).unwrap(), settings);
    assert_eq!(json_of(&r, ".claude/settings.json")["permissions"]["ask"].as_array().unwrap().len(), 1);
    assert_eq!(commits(&r), before, "o add não commita");
}

#[test]
fn worst_a_refused_piece_writes_nothing() {
    let r = git_repo("add-refuse");
    let (c, out) = add(&r, &["hook", "ruim"], r#"{"event":"PostToolUse","command":"/nao/existe/lint.sh"}"#);
    assert_eq!(c, 1, "{out}");
    assert!(out.contains("não existe"), "{out}");
    let (c, out) = add(&r, &["agent", "arq"], r#"{"description":"x","model":"opus","tools":["Read"],"instructions":"y"}"#);
    assert_eq!(c, 1, "{out}");
    assert!(out.to_lowercase().contains("opus"), "{out}");
    let (c, _) = add(&r, &["mcp", "seg"], r#"{"command":"npx","args":["-y","x"],"env":{"TOKEN":"sk-abcdefghijklmnopqrstuvwxyz123456"}}"#);
    assert_eq!(c, 1, "segredo literal é recusado");
    assert!(!r.join(".claude/fullchico-map.json").exists(), "nada foi gravado no mapa");
    assert!(!r.join(".claude/agents/arq.md").exists());
    assert!(!accepted_file(&r).exists(), "nem o aceite");
}

#[test]
fn worst_bad_input_exits_2_with_usage() {
    let r = git_repo("add-usage");
    assert_eq!(add(&r, &["guardrail", "deny"], "").0, 2);
    assert_eq!(add(&r, &["coisa", "x"], "").0, 2);
    let (c, out) = add(&r, &["hook", "x"], "isto não é json");
    assert_eq!(c, 2, "{out}");
}

fn remove(r: &Path, args: &[&str]) -> (i32, String) {
    reg_cmd(r, "remove", args)
}

#[test]
fn happy_remove_takes_each_piece_out_of_the_map_and_the_native_files() {
    let r = git_repo("rm-happy");
    add(&r, &["guardrail", "deny", "Read(./.env)"], "");
    add(&r, &["hook", "fluxo"], r#"{"event":"SessionStart","command":"printf '%s' hi"}"#);
    add(&r, &["agent", "revisor"], r#"{"description":"revisa","tools":["Read"],"instructions":"Leia."}"#);
    add(&r, &["mcp", "docs"], r#"{"command":"npx","args":["-y","docs-mcp"]}"#);
    for args in [&["guardrail", "deny", "Read(./.env)"][..], &["hook", "fluxo"], &["agent", "revisor"], &["mcp", "docs"]] {
        let (c, out) = remove(&r, args);
        assert_eq!(c, 0, "{args:?}: {out}");
    }
    let s = json_of(&r, ".claude/settings.json");
    assert!(s["hooks"].is_null() && s["permissions"]["deny"].as_array().is_none_or(|l| l.is_empty()), "{s}");
    assert!(!r.join(".claude/agents/revisor.md").exists());
    assert!(json_of(&r, ".mcp.json")["mcpServers"]["docs"].is_null());
}

#[test]
fn medium_remove_keeps_what_the_owner_wrote_by_hand_and_the_other_pieces() {
    let r = git_repo("rm-keep");
    write(&r.join(".claude/agents/meu.md"), "---\nname: meu\n---\nfeito à mão\n");
    add(&r, &["hook", "a"], r#"{"event":"SessionStart","command":"printf '%s' a"}"#);
    add(&r, &["hook", "b"], r#"{"event":"UserPromptSubmit","command":"printf '%s' b"}"#);
    let (c, _) = remove(&r, &["hook", "a"]);
    assert_eq!(c, 0);
    let s = json_of(&r, ".claude/settings.json");
    assert!(s["hooks"]["SessionStart"].is_null() && !s["hooks"]["UserPromptSubmit"].is_null(), "{s}");
    write(&r.join(".claude/fullchico-map.json"), r#"{"agents":{"meu":{"description":"x","tools":["Read"],"instructions":"y"}}}"#);
    let (c, out) = remove(&r, &["agent", "meu"]);
    assert_eq!(c, 0, "{out}");
    assert!(r.join(".claude/agents/meu.md").exists(), "arquivo do dono não é apagado: {out}");
}

#[test]
fn worst_removing_what_is_not_there_or_bad_input_fails() {
    let r = git_repo("rm-bad");
    let (c, out) = remove(&r, &["hook", "nao-existe"]);
    assert_eq!(c, 1, "{out}");
    assert!(out.contains("não está no mapa"), "{out}");
    assert_eq!(remove(&r, &["coisa"]).0, 2);
}
