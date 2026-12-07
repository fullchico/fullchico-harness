//! O núcleo travado: o doctor compara a versão de cada item (plugin no escopo `user`, programa no PATH) com `core-versions.json`.
mod common;
use common::*;
use std::os::unix::fs::PermissionsExt;

const PINNED: &str = r#"{"mattpocock-skills":"1.3.1","ponytail":"5.3.3","headroom":"0.45.0","rtk":"1.3.0","graphify":"0.9.124"}"#;

/// Programas de mentira (a saída real de `--version` de cada um) à frente do PATH.
fn fake_programs(name: &str, rtk: &str) -> std::ffi::OsString {
    let d = temp(name);
    for (prog, out) in [("claude", "2.0.0 (Claude Code)"), ("rtk", rtk), ("graphify", "graphify 0.9.124"), ("headroom", "headroom, version 0.45.0")] {
        write(&d.join(prog), &format!("#!/bin/sh\necho '{out}'\n"));
        fs::set_permissions(d.join(prog), fs::Permissions::from_mode(0o755)).unwrap();
    }
    std::env::join_paths([d, "/usr/bin".into(), "/bin".into()]).unwrap()
}

/// installed_plugins.json com os três plugins: Matt e headroom no escopo `user`; o ponytail no escopo dado.
fn plugins_file(name: &str, ponytail_scope: &str, ponytail_version: &str) -> PathBuf {
    let f = temp(name).join("installed_plugins.json");
    let entry = |k: &str, scope: &str, v: &str| format!(r#""{k}":[{{"scope":"{scope}","installPath":"/nowhere","version":"{v}"}}]"#);
    let all = [
        entry("mattpocock-skills@claude-plugins-official", "user", "1.3.1"),
        entry("ponytail@ponytail", ponytail_scope, ponytail_version),
        entry("headroom@headroom-marketplace", "user", "0.45.0"),
    ]
    .join(",");
    write(&f, &format!(r#"{{"version":2,"plugins":{{{all}}}}}"#));
    f
}

fn core(name: &str, path: &std::ffi::OsStr, plugins: &Path, versions: Option<&str>) -> serde_json::Value {
    let (r, home) = (temp(&format!("{name}-r")), temp(&format!("{name}-h")));
    git_init(&r);
    let file = temp(&format!("{name}-v")).join("core-versions.json");
    if let Some(v) = versions {
        write(&file, v);
    }
    let o = Command::new(env!("CARGO_BIN_EXE_fullchico"))
        .args(["doctor", r.to_str().unwrap(), "--json"])
        .env("PATH", path)
        .env("HOME", &home)
        .env("FULLCHICO_PLUGINS_FILE", plugins)
        .env("FULLCHICO_HEADROOM_PORT", "1")
        .env("FULLCHICO_CORE_VERSIONS", &file)
        .output()
        .unwrap();
    serde_json::from_slice(&o.stdout).unwrap()
}

fn all_core_green(v: &serde_json::Value) -> bool {
    ["mattpocock-skills", "ponytail", "headroom", "rtk", "graphify"].iter().all(|n| finding(v, &format!("machine.core-{n}"))["ok"] == true)
}

#[test]
fn core_equal_versions_are_green_and_required() {
    let v = core("core-ok", &fake_programs("core-ok-p", "rtk 1.3.0"), &plugins_file("core-ok-m", "user", "5.3.3"), Some(PINNED));
    assert!(all_core_green(&v), "{v}");
    assert_eq!(finding(&v, "machine.core-rtk")["level"], "required");
}

#[test]
fn core_plugin_only_in_project_scope_is_red() {
    let v = core("core-proj", &fake_programs("core-proj-p", "rtk 1.3.0"), &plugins_file("core-proj-m", "project", "5.3.3"), Some(PINNED));
    let f = finding(&v, "machine.core-ponytail");
    assert_eq!((f["ok"].as_bool(), f["level"].as_str()), (Some(false), Some("required")), "{f}");
    assert!(f["detail"].as_str().unwrap().contains("escopo user") && f["fix"].as_str().unwrap().contains("--scope user"), "{f}");
    assert_eq!(finding(&v, "machine.core-rtk")["ok"], true);
}

#[test]
fn core_different_version_is_red_with_installed_and_pinned() {
    let v = core("core-diff", &fake_programs("core-diff-p", "rtk 1.2.0"), &plugins_file("core-diff-m", "user", "5.3.2"), Some(PINNED));
    let rtk = finding(&v, "machine.core-rtk");
    assert_eq!(rtk["ok"], false);
    assert!(rtk["detail"].as_str().unwrap().contains("instalado 1.2.0, travado 1.3.0"), "{rtk}");
    let pony = finding(&v, "machine.core-ponytail");
    assert_eq!(pony["ok"], false);
    assert!(pony["detail"].as_str().unwrap().contains("instalado 5.3.2, travado 5.3.3"), "{pony}");
}

#[test]
fn core_missing_versions_file_fails_closed() {
    let v = core("core-nofile", &fake_programs("core-nofile-p", "rtk 1.3.0"), &plugins_file("core-nofile-m", "user", "5.3.3"), None);
    let f = finding(&v, "machine.core-versions");
    assert_eq!((f["ok"].as_bool(), f["level"].as_str()), (Some(false), Some("required")), "{f}");
    assert!(!has_finding(&v, "machine.core-rtk"), "sem arquivo não há como passar um item calado");
}
