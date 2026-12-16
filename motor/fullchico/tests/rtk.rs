//! `fullchico hook rtk`: o único gancho do plugin.
mod common;
use common::*;

const PAYLOAD: &str = r#"{"hook_event_name":"PreToolUse","tool_name":"Bash","tool_input":{"command":"git status"}}"#;

#[test]
fn rtk_hook_passes_the_rtk_answer_through() {
    let (code, out) = rtk_hook_expect(&fake_rtk(), &temp("rtk-h"), PAYLOAD);
    assert_eq!(code, 0);
    assert!(out.contains("rtk git status"), "{out}");
}

#[test]
fn rtk_hook_is_silent_without_rtk_or_with_the_global_hook_or_bad_input() {
    let home = temp("rtk-none-h");
    assert_eq!(rtk_hook(&std::ffi::OsString::from("/usr/bin:/bin"), &home, PAYLOAD), (0, String::new()));
    let global = temp("rtk-global-h");
    write(&global.join(".claude/settings.json"), r#"{"hooks":{"PreToolUse":[{"hooks":[{"command":"rtk hook claude"}]}]}}"#);
    assert_eq!(rtk_hook(&fake_rtk(), &global, PAYLOAD), (0, String::new()));
    assert_eq!(rtk_hook(&fake_rtk(), &home, "não é json"), (0, String::new()));
}

#[test]
fn every_other_hook_event_and_unknown_subcommands_do_nothing_or_exit_2() {
    for event in ["Stop", "SessionStart", "PreToolUse"] {
        let o = Command::new(env!("CARGO_BIN_EXE_fullchico")).args(["hook", event]).env("PATH", fake_rtk()).stdin(Stdio::null()).output().unwrap();
        assert!(o.status.success() && o.stdout.is_empty(), "{event}");
    }
    for cmd in ["status", "next", "cycle", "cancel", "loop", "baseline", "memory", "awake", "flow", "scan", "radar", "setup", "install", "plugin"] {
        let o = Command::new(env!("CARGO_BIN_EXE_fullchico")).arg(cmd).output().unwrap();
        assert_eq!(o.status.code(), Some(2), "{cmd}");
        assert!(String::from_utf8_lossy(&o.stderr).contains("subcomando desconhecido"));
    }
}
