//! Análise: stack, sinais e scripts do projeto, e o contrato `analysis.json`.
mod common;
use common::*;

#[test]
fn analise_signals_ts_project_with_only_test() {
    let v = node_project("doc-sig-ts", r#"{"scripts":{"test":"vitest"}}"#, &["src/a.ts"]);
    assert_eq!(finding(&v, "project.script.test")["ok"], true);
    for id in ["project.script.typecheck", "project.script.lint"] {
        let f = finding(&v, id);
        assert_eq!((f["level"].as_str(), f["ok"].as_bool()), (Some("recommended"), Some(false)), "{id}");
        assert!(f["detail"].as_str().unwrap().contains("vai precisar"));
    }
    let remote = finding(&v, "project.remote");
    assert_eq!((remote["level"].as_str(), remote["ok"].as_bool()), (Some("info"), Some(false)));
}

#[test]
fn analise_signals_tsc_script_counts_as_typecheck() {
    let v = node_project("doc-sig-tsc", r#"{"scripts":{"test":"t","lint":"l","check":"tsc --noEmit"}}"#, &["a.ts"]);
    assert_eq!(finding(&v, "project.script.typecheck")["ok"], true);
}

#[test]
fn analise_signals_screen_and_database() {
    let v = node_project(
        "doc-sig-ui",
        r#"{"dependencies":{"@prisma/client":"1"},"scripts":{}}"#,
        &["src/App.tsx", ".github/workflows/ci.yml"],
    );
    assert_eq!(finding(&v, "project.signal.screen")["ok"], true);
    assert_eq!(finding(&v, "project.signal.database")["level"], "info");
    assert!(!has_finding(&v, "project.signal.api"));
    assert_eq!(finding(&v, "project.ci")["ok"], true);
}

#[test]
fn analise_signals_api_by_dependency() {
    let v = node_project("doc-sig-api", r#"{"dependencies":{"fastify":"4"}}"#, &[]);
    assert_eq!(finding(&v, "project.signal.api")["ok"], true);
}

#[test]
fn analise_signals_without_package_json_is_only_stack_info() {
    let r = temp("doc-sig-none");
    git_init(&r);
    write(&r.join("a.tsx"), "x\n");
    let (_, out) = analise(&r, &["--json"], &temp("doc-sig-none-h"));
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(finding(&v, "project.stack")["level"], "info");
    assert!(!v.as_array().unwrap().iter().any(|f| f["id"].as_str().unwrap().starts_with("project.script.")
        || f["id"].as_str().unwrap().starts_with("project.signal.")));
}

#[test]
fn analise_native_node_server_is_api_signal() {
    let r = temp("doc-nodehttp");
    git_init(&r);
    write(&r.join("package.json"), r#"{"scripts":{}}"#);
    write(&r.join("src/server.ts"), "import http from 'node:http';\nhttp.createServer(() => {}).listen(1);\n");
    let (_, out) = analise(&r, &["--json"], &temp("doc-nodehttp-h"));
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert!(has_finding(&v, "project.signal.api"));
    let w = node_project("doc-nohttp", r#"{"scripts":{}}"#, &["src/a.ts"]);
    assert!(!has_finding(&w, "project.signal.api"));
}

#[test]
fn analise_monorepo_workspace_dependency_gives_database_signal() {
    let r = temp("doc07-mono");
    git_init(&r);
    write(&r.join("package.json"), r#"{"scripts":{}}"#);
    write(&r.join("pnpm-workspace.yaml"), "packages:\n  - 'apps/*'\n  - \"packages/*\"\n");
    write(&r.join("apps/api/package.json"), r#"{"dependencies":{"prisma":"5"}}"#);
    write(&r.join("packages/shared/package.json"), r#"{"scripts":{}}"#);
    let v = analise_json(&r, "doc07-mono", &temp("doc07-mono-h"));
    assert_eq!(finding(&v, "project.signal.database")["ok"], true);
}

#[test]
fn analise_monorepo_via_workspaces_field() {
    let r = temp("doc07-ws");
    git_init(&r);
    write(&r.join("package.json"), r#"{"workspaces":["services/*"]}"#);
    write(&r.join("services/web/package.json"), r#"{"dependencies":{"fastify":"4"}}"#);
    let v = analise_json(&r, "doc07-ws", &temp("doc07-ws-h"));
    assert_eq!(finding(&v, "project.signal.api")["ok"], true);
}

#[test]
fn analise_fake_script_in_workspace_is_recommended_with_package() {
    let r = temp("doc07-fake");
    git_init(&r);
    write(&r.join("package.json"), r#"{"scripts":{"test":"vitest","lint":"eslint ."}}"#);
    write(&r.join("pnpm-workspace.yaml"), "packages:\n  - 'apps/*'\n");
    write(&r.join("apps/api/package.json"), r#"{"scripts":{"lint":"echo sem lint && exit 0"}}"#);
    let v = analise_json(&r, "doc07-fake", &temp("doc07-fake-h"));
    let f = v.as_array().unwrap().iter().find(|f| f["id"].as_str().unwrap().starts_with("project.script.fake")).expect("sem achado fake");
    assert_eq!((f["level"].as_str(), f["ok"].as_bool()), (Some("recommended"), Some(false)));
    let t = f["title"].as_str().unwrap();
    assert!(t.contains("lint") && t.contains("apps/api") && t.contains("não verifica nada"), "{t}");
    assert_eq!(finding(&v, "project.script.lint")["ok"], true);
}

#[test]
fn analise09_contract_has_head_scripts_and_findings() {
    let r = temp("d09-contract");
    git_init(&r);
    git_s(&r, &["commit", "-q", "--allow-empty", "-m", "base"]);
    write(&r.join("package.json"), r#"{"scripts":{"test":"vitest"}}"#);
    let (_, out) = analise(&r, &[], &temp("d09-contract-h"));
    let c = contract(&r);
    assert_eq!(c["version"], 1);
    assert!(c["head"].is_string() && c["generated_at"].is_number());
    assert_eq!(c["workspaces"][0], "raiz");
    assert_eq!(c["scripts"]["raiz"]["test"], "vitest");
    assert!(c["findings"].as_array().unwrap().iter().any(|f| f["id"] == "project.stack"));
    assert!(!r.join(".gitignore").exists());
    assert!(out.contains("Análise") && out.contains("gravada em"), "{out}");
}

#[test]
fn analise_outside_git_is_a_single_info_finding_and_writes_nothing() {
    let n = temp("ana-nogit");
    let (_, out) = analise(&n, &["--json"], &temp("ana-nogit-h"));
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert!(v.as_array().unwrap().iter().all(|f| f["id"] != "project.script.test"));
    assert!(!n.join(".git").exists());
}
