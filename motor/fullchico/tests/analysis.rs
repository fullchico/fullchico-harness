mod common;
use common::*;

#[test]
fn t21_doctor_fix_writes_opus_only_when_model_is_absent() {
    let (r, m, home) = (git_repo("t21f"), matt("t21f-m"), temp("t21f-h"));
    let (_, out) = doctor(&r, &["--fix"], &m, &home);
    assert!(out.contains("model"), "{out}");
    let s: serde_json::Value = serde_json::from_str(&fs::read_to_string(r.join(".claude/settings.json")).unwrap()).unwrap();
    assert_eq!(s["model"], "opus");
    let r2 = git_repo("t21g");
    write(&r2.join(".claude/settings.json"), r#"{"model":"sonnet"}"#);
    let (_, out) = doctor(&r2, &["--fix", "--json"], &m, &home);
    let s: serde_json::Value = serde_json::from_str(&fs::read_to_string(r2.join(".claude/settings.json")).unwrap()).unwrap();
    assert_eq!(s["model"], "sonnet");
    let json = out.find('[').map(|i| &out[i..]).unwrap();
    let f = finding(&serde_json::from_str(json).unwrap(), "project.session-model").clone();
    assert!(!f["ok"].as_bool().unwrap() && f["detail"].as_str().unwrap().contains("sonnet") && f["fix"].as_str().unwrap().contains("opus"), "{f}");
}

#[test]
fn doctor_empty_project_fails_matt_checks() {
    let r = temp("doc-empty");
    git_init(&r);
    let (code, out) = doctor(&r, &["--json"], &matt("doc-empty-m"), &temp("doc-empty-h"));
    assert_eq!(code, 1);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    for id in ["project.belt-mattpocock-skills"] {
        let f = finding(&v, id);
        assert_eq!((f["level"].as_str(), f["ok"].as_bool()), (Some("required"), Some(false)));
    }
    assert_eq!(finding(&v, "machine.matt-installed")["ok"], true);
    assert_eq!(finding(&v, "machine.claude")["level"], "required");
    assert_eq!(finding(&v, "project.belt-headroom")["ok"], false);
    assert!(!has_finding(&v, "project.worktreeinclude"));
    assert!(!has_finding(&v, "project.matt-setup"), "o setup do Matt é da análise do projeto");
}

#[test]
fn doctor_text_groups_and_marks() {
    let r = temp("doc-text");
    git_init(&r);
    let (code, out) = doctor(&r, &[], &matt("doc-text-m"), &temp("doc-text-h"));
    assert_eq!(code, 1);
    assert!(out.contains("Máquina") && out.contains("Projeto"), "{out}");
    assert!(out.contains("✗") && out.contains("✓") && out.contains("!"), "{out}");
}

#[test]
fn doctor_assembled_project_passes() {
    let r = temp("doc-ok");
    git_init(&r);
    write(
        &r.join(".claude/settings.json"),
        r#"{"enabledPlugins":{"mattpocock-skills@claude-plugins-official":true,"ponytail@ponytail":true,"headroom@headroom-marketplace":true},"env":{"PONYTAIL_DEFAULT_MODE":"ultra"}}"#,
    );
    write(&r.join(".claude/settings.local.json"), HEADROOM_INIT);
    write(&r.join("docs/agents/issue-tracker.md"), "# tracker\n\nSpecs em `docs/specs/<slug>/`.\n");
    write(&r.join("CLAUDE.md"), "# x\n\n## Agent skills\n\n### Issue tracker\n");
    let home = temp("doc-ok-h");
    let proxy = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let (code, out) = fullchico_port(&["doctor", r.to_str().unwrap(), "--json"], &fake_claude(), &home, &belt_plugins("doc-ok-m"), proxy.local_addr().unwrap().port());
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    // O núcleo travado (machine.core-*) depende das versões reais da máquina: tests/core.rs o cobre; aqui só o resto precisa passar.
    let red: Vec<_> = v.as_array().unwrap().iter().filter(|f| f["level"] == "required" && f["ok"] == false && !f["id"].as_str().unwrap().starts_with("machine.core-")).collect();
    assert!(red.is_empty(), "{red:?}");
    assert_eq!(code, if v.as_array().unwrap().iter().any(|f| f["level"] == "required" && f["ok"] == false) { 1 } else { 0 }, "{out}");
    for id in [
        "project.belt-mattpocock-skills",
        "project.belt-ponytail",
        "project.belt-headroom",
        "project.tracker",
    ] {
        assert_eq!(finding(&v, id)["ok"], true, "{id}");
    }
}

#[test]
fn doctor_without_fix_still_reads_only() {
    let r = temp("fix-3");
    git_init(&r);
    doctor(&r, &[], &matt("fix-3-m"), &temp("fix-3-h"));
    assert!(!r.join(".worktreeinclude").exists() && !r.join(".claude/settings.json").exists());
}

#[test]
fn doctor10_global_plugin_counts_as_active() {
    let g = r#"{"enabledPlugins":{"mattpocock-skills@x":true,"ponytail@y":true}}"#;
    let on = |v: &serde_json::Value, id: &str| finding(v, id)["title"].as_str().unwrap().contains("ligado ✓");
    let v = d10_project("d10-glob", "", g);
    assert!(on(&v, "project.belt-mattpocock-skills"));
    assert!(on(&v, "project.belt-ponytail"));
    let v = d10_project("d10-off", r#"{"enabledPlugins":{"mattpocock-skills@x":false}}"#, g);
    assert!(!on(&v, "project.belt-mattpocock-skills"));
    assert!(on(&v, "project.belt-ponytail"));
}

#[test]
fn doctor10_update_available_from_marketplace_version() {
    let v = d10_updates("d10-up", r#"{"scope":"user","installPath":"/x","version":"1.0.0"}"#, r#"{"name":"pm","plugins":[{"name":"ponytail","version":"1.1.0","source":"./loc"}]}"#, 1);
    let f = finding(&v, "machine.update-ponytail");
    assert_eq!((f["ok"].clone(), f["level"].clone()), (false.into(), "recommended".into()));
    assert!(f["title"].as_str().unwrap().contains("1.0.0 → 1.1.0"));
    assert_eq!(f["fix"], "claude plugin update ponytail@pm");
    assert_eq!(finding(&v, "machine.marketplace-pm")["ok"], true);
}

#[test]
fn doctor10_update_from_local_plugin_json_and_git_sha() {
    let v = d10_updates("d10-loc", r#"{"scope":"user","installPath":"/x","version":"1.0.0"}"#, r#"{"name":"pm","plugins":[{"name":"ponytail","source":"./loc"}]}"#, 1);
    assert!(finding(&v, "machine.update-ponytail")["title"].as_str().unwrap().contains("1.0.0 → 1.1.0"));
    let v = d10_updates("d10-sha", r#"{"scope":"user","installPath":"/x","version":"1","gitCommitSha":"aaaaaaa111"}"#, r#"{"name":"pm","plugins":[{"name":"ponytail","source":{"source":"url","url":"u","sha":"bbbbbbb222"}}]}"#, 1);
    let f = finding(&v, "machine.update-ponytail");
    assert_eq!(f["ok"], false);
    assert!(f["title"].as_str().unwrap().contains("aaaaaaa → bbbbbbb"));
    let v = d10_updates("d10-same", r#"{"scope":"user","installPath":"/x","version":"1.1.0"}"#, r#"{"name":"pm","plugins":[{"name":"ponytail","version":"1.1.0"}]}"#, 1);
    assert_eq!(finding(&v, "machine.update-ponytail")["ok"], true);
}

#[test]
fn doctor10_old_marketplace_is_informative() {
    let v = d10_updates("d10-old", r#"{"scope":"user","installPath":"/x","version":"1.1.0"}"#, r#"{"name":"pm","plugins":[{"name":"ponytail","version":"1.1.0"}]}"#, 10);
    let f = finding(&v, "machine.marketplace-pm");
    assert_eq!((f["ok"].clone(), f["level"].clone()), (false.into(), "info".into()));
    assert!(f["title"].as_str().unwrap().contains("10 dias"));
    assert!(f["fix"].as_str().unwrap().contains("claude plugin marketplace update pm"));
}

#[test]
fn install_applies_fixes_and_doctor_fix_is_an_alias_that_warns() {
    let r = git_repo("inst-1");
    let run = |args: &[&str]| {
        let o = std::process::Command::new(env!("CARGO_BIN_EXE_fullchico"))
            .args(args)
            .env("HOME", temp("inst-1-h"))
            .env("PATH", fake_claude())
            .env("FULLCHICO_PLUGINS_FILE", matt("inst-1-m"))
            .output()
            .unwrap();
        (o.status.code().unwrap(), String::from_utf8_lossy(&o.stdout).to_string(), String::from_utf8_lossy(&o.stderr).to_string())
    };
    let (code, out, err) = run(&["install", r.to_str().unwrap()]);
    assert_eq!(code, 0);
    assert!(out.contains("install: gravei") && out.contains("PONYTAIL_DEFAULT_MODE"), "{out}");
    assert!(err.is_empty(), "{err}");
    let (_, out, _) = run(&["install", r.to_str().unwrap()]);
    assert!(out.contains("nada a corrigir"), "{out}");
    let r2 = git_repo("inst-2");
    let (_, _, err) = run(&["doctor", r2.to_str().unwrap(), "--fix"]);
    assert!(err.contains("fullchico install"), "{err}");
    assert_eq!(serde_json::from_str::<serde_json::Value>(&fs::read_to_string(r2.join(".claude/settings.json")).unwrap()).unwrap()["model"], "opus");
}

#[test]
fn t10_install_writes_the_ask_rule_for_registro_save_and_the_doctor_checks_it() {
    let (r, m, home) = (git_repo("t10-ask"), matt("t10-ask-m"), temp("t10-ask-h"));
    let install = || {
        std::process::Command::new(env!("CARGO_BIN_EXE_fullchico"))
            .args(["install", r.to_str().unwrap()])
            .env("HOME", &home)
            .env("PATH", fake_claude())
            .env("FULLCHICO_PLUGINS_FILE", &m)
            .output()
            .unwrap()
    };
    let ask = || -> serde_json::Value {
        let t = fs::read_to_string(r.join(".claude/settings.json")).unwrap_or_else(|_| "{}".into());
        serde_json::from_str::<serde_json::Value>(&t).unwrap()["permissions"]["ask"].clone()
    };
    let (_, out) = doctor(&r, &["--json"], &m, &home);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(finding(&v, "project.ask-registry-save")["ok"], false);
    let out = String::from_utf8_lossy(&install().stdout).to_string();
    assert!(out.contains("permissions.ask"), "{out}");
    let rules = serde_json::json!(["Bash(*registry --save*)", "Bash(*install --fresh --yes*)"]);
    assert_eq!(ask(), rules);
    install();
    assert_eq!(ask(), rules, "idempotente");
    let (_, out) = doctor(&r, &["--json"], &m, &home);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(finding(&v, "project.ask-registry-save")["ok"], true);
}


#[test]
fn doctor_does_not_create_analise_json_nor_the_graph() {
    let r = temp("doc-no-analise");
    git_init(&r);
    write(&r.join("package.json"), r#"{"scripts":{"test":"vitest"}}"#);
    let home = temp("doc-no-analise-h");
    // com um graphify de mentira no PATH, para provar que o doctor nem o chama
    let o = Command::new(env!("CARGO_BIN_EXE_fullchico")).arg("doctor").arg(&r).arg("--json")
        .env("PATH", graph_path("doc-no-analise", true)).env("FULLCHICO_PLUGINS_FILE", matt("doc-no-analise-m"))
        .env("FULLCHICO_HEADROOM_PORT", "1").env("HOME", &home).output().unwrap();
    let out = String::from_utf8_lossy(&o.stdout).to_string();
    assert!(out.contains("machine.claude"), "{out}");
    assert!(!r.join(".git/fullchico/analysis.json").exists());
    assert!(!r.join("graphify-out").exists());
    let v = project_json(&r, "doc-no-analise", &home);
    for id in ["project.stack", "project.matt-setup", "project.script.test", "machine.graphify"] {
        assert!(!has_finding(&v, id), "{id} é da análise, não da saúde do harness");
    }
    assert!(!r.join(".git/fullchico/analysis.json").exists());
}

#[test]
fn analise_reports_the_project_and_not_the_harness_health() {
    let r = temp("ana-split");
    git_init(&r);
    write(&r.join(".claude/settings.json"), r#"{"enabledPlugins":{"tr@x":true}}"#);
    let (code, out) = analise(&r, &["--json"], &matt("ana-split-m"), &temp("ana-split-h"));
    assert_eq!(code, 1, "o setup do Matt é obrigatório");
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    let f = finding(&v, "project.matt-setup");
    assert_eq!((f["level"].as_str(), f["ok"].as_bool()), (Some("required"), Some(false)));
    for id in ["machine.claude", "project.matt-active", "project.v5-plugin-tr", "project.session-model", "project.worktreeinclude"] {
        assert!(!has_finding(&v, id), "{id} é saúde do harness, não da análise");
    }
    assert!(r.join(".git/fullchico/analysis.json").exists());
}

#[test]
fn analise_matt_setup_done_passes_and_outside_git_is_info_only() {
    let r = temp("ana-setup");
    git_init(&r);
    write(&r.join("docs/agents/issue-tracker.md"), "# tracker\n\nSpecs em `docs/specs/<slug>/`.\n");
    write(&r.join("CLAUDE.md"), "# x\n\n## Agent skills\n");
    let v = analise_json(&r, "ana-setup", &temp("ana-setup-h"));
    assert_eq!(finding(&v, "project.matt-setup")["ok"], true);
    let n = temp("ana-nogit");
    let v = analise_json(&n, "ana-nogit", &temp("ana-nogit-h"));
    let all = v.as_array().unwrap();
    assert_eq!((all.len(), all[0]["id"].as_str(), all[0]["level"].as_str()), (1, Some("project.not-git"), Some("info")));
    assert!(!n.join(".git").exists());
}
#[test]
fn analise_signals_ts_project_with_only_test() {
    let v = node_project("doc-sig-ts", r#"{"scripts":{"test":"vitest"}}"#, &["src/a.ts"]);
    assert_eq!(finding(&v, "project.script.test")["ok"], true);
    for id in ["project.script.typecheck", "project.script.lint"] {
        let f = finding(&v, id);
        assert_eq!((f["level"].as_str(), f["ok"].as_bool()), (Some("recommended"), Some(false)), "{id}");
        assert!(f["detail"].as_str().unwrap().contains("validação na chegada"));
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
    let (_, out) = analise(&r, &["--json"], &matt("doc-sig-none-m"), &temp("doc-sig-none-h"));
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
    let (_, out) = analise(&r, &["--json"], &matt("doc-nodehttp-m"), &temp("doc-nodehttp-h"));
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
fn analise_own_config_reports_hooks_and_agents_without_model() {
    let r = temp("doc07-own");
    git_init(&r);
    write(
        &r.join(".claude/settings.json"),
        r#"{"hooks":{"PreToolUse":[{"hooks":[{"command":"a"}]}],"Stop":[{"hooks":[{"command":"b"}]}]}}"#,
    );
    write(&r.join(".claude/agents/semmodelo.md"), "---\nname: semmodelo\n---\ncorpo\n");
    write(&r.join(".claude/agents/comum.md"), "---\nname: comum\nmodel: sonnet\n---\ncorpo\n");
    let v = analise_json(&r, "doc07-own", &temp("doc07-own-h"));
    let h = finding(&v, "project.own-hooks");
    assert_eq!(h["level"], "info");
    let both = format!("{} {}", h["title"].as_str().unwrap(), h["detail"].as_str().unwrap());
    assert!(both.contains('2') && both.contains("PreToolUse") && both.contains("Stop"), "{both}");
    let a = finding(&v, "project.own-agents-no-model");
    assert_eq!((a["level"].as_str(), a["ok"].as_bool()), (Some("info"), Some(false)));
    let d = a["detail"].as_str().unwrap();
    assert!(d.contains("semmodelo") && !d.contains("comum"), "{d}");
}

#[test]
fn analise_machine_only_project_skill_is_recommended() {
    let r = temp("doc07-skill");
    git_init(&r);
    let folder = r.file_name().unwrap().to_str().unwrap().to_string();
    let home = temp("doc07-skill-h");
    write(&home.join(format!(".claude/skills/{folder}-x/SKILL.md")), "s\n");
    write(&home.join(".claude/skills/outra/SKILL.md"), "s\n");
    let v = analise_json(&r, "doc07-skill", &home);
    let f = finding(&v, "project.local-skills");
    assert_eq!((f["level"].as_str(), f["ok"].as_bool()), (Some("recommended"), Some(false)));
    assert!(f["detail"].as_str().unwrap().contains(&format!("{folder}-x")));
    assert!(!f["detail"].as_str().unwrap().contains("outra"));
    assert!(f["fix"].as_str().unwrap().contains(".claude/skills/"));
    let clean = analise_json(&r, "doc07-skill2", &temp("doc07-skill2-h"));
    assert!(!has_finding(&clean, "project.local-skills"));
}

#[test]
fn analise_points_agent_that_inherits_opus_session_model() {
    let r = git_repo("inh");
    write(&r.join(".claude/settings.json"), r#"{"model":"opus"}"#);
    write(&r.join(".claude/agents/herda.md"), "---\nname: herda\nmodel: inherit\n---\nx\n");
    write(&r.join(".claude/agents/fixo.md"), "---\nname: fixo\nmodel: sonnet\n---\nx\n");
    let v = analise_json(&r, "inh", &temp("inh-h"));
    let f = finding(&v, "project.agent-inherits-opus");
    assert_eq!((f["level"].as_str(), f["ok"].as_bool()), (Some("info"), Some(false)));
    let d = f["detail"].as_str().unwrap();
    assert!(d.contains("herda") && !d.contains("fixo") && d.contains("Opus"), "{d}");
    let r2 = git_repo("inh2");
    write(&r2.join(".claude/settings.json"), r#"{"model":"sonnet"}"#);
    write(&r2.join(".claude/agents/herda.md"), "---\nname: herda\nmodel: inherit\n---\nx\n");
    assert!(!has_finding(&analise_json(&r2, "inh2", &temp("inh2-h")), "project.agent-inherits-opus"));
}

#[test]
fn analise09_graph_goes_to_contract_and_exclude() {
    let r = temp("d09-graph");
    git_init(&r);
    commit(&r);
    write(&r.join("package.json"), r#"{"scripts":{"test":"vitest"}}"#);
    let (_, out) = analise_graph(&r, "d09-graph", true, &[]);
    let c = contract(&r);
    assert_eq!(c["version"], 1);
    assert!(c["head"].is_string() && c["generated_at"].is_number());
    let g = &c["graph"];
    assert_eq!(g["path"], "graphify-out/graph.json");
    assert_eq!(g["nodes"], 4);
    assert_eq!(g["edges"], 4);
    let central = g["central"].as_array().unwrap();
    assert_eq!(central.len(), 3, "nó sem source_file fica de fora");
    assert_eq!((central[0]["label"].as_str(), central[0]["file"].as_str(), central[0]["degree"].as_u64()), (Some("alpha"), Some("a.ts"), Some(3)));
    assert_eq!(g["cycles"].as_array().unwrap().len(), 2);
    assert_eq!(c["workspaces"][0], "raiz");
    assert_eq!(c["scripts"]["raiz"]["test"], "vitest");
    assert!(c["findings"].as_array().unwrap().iter().any(|f| f["id"] == "project.stack"));
    let exclude = fs::read_to_string(r.join(".git/info/exclude")).unwrap();
    assert!(exclude.lines().any(|l| l == "graphify-out/"));
    assert!(!r.join(".gitignore").exists());
    assert!(out.contains("Análise") && out.contains("4 nós, 4 arestas") && out.contains("alpha (3)") && out.contains("ciclos: 2"), "{out}");
    analise_graph(&r, "d09-graph", true, &[]);
    let exclude = fs::read_to_string(r.join(".git/info/exclude")).unwrap();
    assert_eq!(exclude.lines().filter(|l| *l == "graphify-out/").count(), 1);
}

#[test]
fn analise09_without_graphify_has_null_graph_and_recommended_finding() {
    let r = temp("d09-none");
    git_init(&r);
    let (_, out) = analise_graph(&r, "d09-none", false, &["--json"]);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    let f = finding(&v, "machine.graphify");
    assert_eq!((f["ok"].clone(), f["level"].clone()), (false.into(), "recommended".into()));
    assert!(f["fix"].as_str().unwrap().contains("uv tool install graphifyy"));
    assert!(contract(&r)["graph"].is_null());
    assert!(!r.join("graphify-out").exists());
}

#[test]
fn analise09_no_graph_flag_skips_graphify() {
    let r = temp("d09-skip");
    git_init(&r);
    analise_graph(&r, "d09-skip", true, &["--no-graph"]);
    assert!(contract(&r)["graph"].is_null());
    assert!(!r.join("graphify-out").exists());
}

// ---- doctor ticket 10: grafo limpo, plugins globais e atualizações ----

#[test]
fn analise10_central_ignores_tool_and_generated_folders() {
    let r = temp("d10-noise");
    git_init(&r);
    let graph = r#"{"nodes":[{"id":"s","label":"skillfn","source_file":".claude/skills/x/a.py"},{"id":"m","label":"dep","source_file":"node_modules/p/i.js"},{"id":"o","label":"out","source_file":"graphify-out/x.py"},{"id":"a","label":"alpha","source_file":"src/a.ts"}],"links":[{"source":"s","target":"a"},{"source":"m","target":"a"},{"source":"o","target":"a"}]}"#;
    let d = temp("d10-noise-bin");
    write(&d.join("claude"), "#!/bin/sh\necho 2\n");
    write(&d.join("g.json"), graph);
    write(&d.join("graphify"), &format!("#!/bin/sh\nif [ \"$1\" = update ]; then mkdir -p \"$2/graphify-out\" && cp \"{}\" \"$2/graphify-out/graph.json\"; fi\nexit 0\n", d.join("g.json").display()));
    use std::os::unix::fs::PermissionsExt;
    for b in ["claude", "graphify"] {
        fs::set_permissions(d.join(b), fs::Permissions::from_mode(0o755)).unwrap();
    }
    Command::new(env!("CARGO_BIN_EXE_fullchico")).arg("analyze").arg(&r)
        .env("PATH", std::env::join_paths([d, PathBuf::from("/usr/bin"), PathBuf::from("/bin")]).unwrap())
        .env("FULLCHICO_PLUGINS_FILE", matt("d10-noise-m")).env("FULLCHICO_HEADROOM_PORT", "1").env("HOME", temp("d10-noise-h"))
        .output().unwrap();
    let central = contract(&r)["graph"]["central"].clone();
    let labels: Vec<&str> = central.as_array().unwrap().iter().filter_map(|c| c["label"].as_str()).collect();
    assert_eq!(labels, ["alpha"]);
}

#[test]
fn analise11_openspec_with_three_signal_types_is_recommended() {
    let r = process_repo("d11-open");
    tasks_in(&r, "openspec/changes", "# t\n- [ ] faz\n");
    write(&r.join("AGENTS.md"), "# a\nTodo trabalho passa por openspec antes do código.\n");
    write(&r.join(".claude/settings.json"), r#"{"hooks":{"PreToolUse":[{"hooks":[{"type":"command","command":"python3 .claude/hooks/gate.py"}]}]}}"#);
    write(&r.join(".claude/hooks/gate.py"), "# exige change do OpenSpec\nprint('openspec change obrigatória')\n");
    let v = process_analise(&r, "d11-open");
    let f = finding(&v, "project.process");
    assert_eq!((f["level"].as_str(), f["ok"].as_bool()), (Some("recommended"), Some(false)));
    assert!(f["title"].as_str().unwrap().contains("openspec"), "{f}");
    assert!(f["detail"].as_str().unwrap().contains("openspec/changes"), "{f}");
    let doc = contract(&r);
    assert_eq!(doc["process"]["name"], "openspec");
    assert_eq!(doc["process"]["competing"], true);
    assert_eq!(types_of(&doc["process"]), ["artifacts", "hooks", "instructions"]);
    assert!(doc["process"]["signals"][0]["path"].is_string() && doc["process"]["signals"][0]["excerpt"].is_string());
}

#[test]
fn analise11_imported_instructions_and_ci_count() {
    let r = process_repo("d11-imp");
    tasks_in(&r, "openspec/changes", "- [x] ok\n");
    write(&r.join("CLAUDE.md"), "@docs/proc.md\n");
    write(&r.join("docs/proc.md"), "Sempre rode o fluxo do openspec.\n");
    write(&r.join(".github/workflows/ci.yml"), "run: openspec validate\n");
    let v = process_analise(&r, "d11-imp");
    assert_eq!(finding(&v, "project.process")["level"], "recommended");
    assert_eq!(types_of(&contract(&r)["process"]), ["artifacts", "ci", "instructions"]);
}

#[test]
fn analise11_single_signal_type_is_only_info() {
    let r = process_repo("d11-one");
    tasks_in(&r, "docs/plans", "Status: draft\n");
    let v = process_analise(&r, "d11-one");
    assert_eq!(finding(&v, "project.process")["level"], "info");
    assert!(contract(&r)["process"]["name"].is_null());
}

#[test]
fn analise11_matt_adr_folder_is_not_competing_process() {
    let r = process_repo("d11-adr");
    for i in 1..=6 {
        write(&r.join(format!("docs/adr/000{i}-x.md")), "# ADR\nStatus: accepted\n");
    }
    write(&r.join("CLAUDE.md"), "# p\nSempre rode os docs/adr antes de commitar.\n");
    let v = process_analise(&r, "d11-adr");
    assert!(!has_finding(&v, "project.process"), "{v}");
    let doc = contract(&r);
    assert_eq!(doc["process"]["competing"], false);
    assert!(doc["process"]["signals"].as_array().unwrap().is_empty(), "{doc}");
}

#[test]
fn analise11_flat_artifact_folder_is_the_parent_and_competing_needs_two_types() {
    let r = process_repo("d11-flat");
    for i in 1..=5 {
        write(&r.join(format!("docs/plans/s{i}.md")), "Status: draft\n");
    }
    process_analise(&r, "d11-flat");
    let doc = contract(&r);
    assert_eq!(doc["process"]["signals"][0]["path"], "docs/plans");
    assert_eq!(doc["process"]["competing"], false);
}

#[test]
fn analise11_mandatory_and_cycle_verb_match_whole_words() {
    let r = process_repo("d11-words");
    write(&r.join("AGENTS.md"), "mustache templates: todos usam o kiro\n");
    process_analise(&r, "d11-words");
    assert!(contract(&r)["process"]["signals"].as_array().unwrap().is_empty());
}

#[test]
fn analise11_ci_cycle_verbs_without_named_clue_are_no_signal() {
    let r = process_repo("d11-tf");
    write(&r.join(".github/workflows/infra.yml"), "steps:\n  - run: terraform plan\n  - run: terraform apply\n");
    process_analise(&r, "d11-tf");
    assert!(types_of(&contract(&r)["process"]).is_empty());
}

#[test]
fn analise11_plain_md_folder_is_no_finding() {
    let r = process_repo("d11-plain");
    for c in ["a", "b", "c", "d", "e", "f"] {
        write(&r.join(format!("docs/specs/{c}.md")), "# texto\n");
    }
    let v = process_analise(&r, "d11-plain");
    assert!(!has_finding(&v, "project.process"));
}

#[test]
fn analise11_matt_specs_does_not_count() {
    let r = process_repo("d11-specs");
    write(&r.join("docs/specs/003-demanda/spec.md"), "# spec\n");
    tasks_in(&r, "docs/specs/003-demanda/issues", "- [ ] x\nStatus: ready\n");
    let v = process_analise(&r, "d11-specs");
    assert!(!has_finding(&v, "project.process"));
}

#[test]
fn analise11_commands_and_plugins_count() {
    let r = process_repo("d11-cmd");
    write(&r.join(".agents/skills/source-command-opsx-apply/SKILL.md"), "---\nname: source-command-opsx-apply\ndescription: Implementa as tarefas de uma change\n---\ncorpo\n");
    write(&r.join(".claude/skills/rever/SKILL.md"), "---\nname: rever\ndescription: Revisa texto\n---\n");
    write(&r.join(".claude/commands/team/plan-feature.md"), "---\ndescription: Plan a feature\n---\n");
    write(&r.join(".claude/settings.json"), r#"{"enabledPlugins":{"superpowers@mkt":true}}"#);
    let v = process_analise(&r, "d11-cmd");
    assert_eq!(finding(&v, "project.process")["level"], "recommended");
    let doc = contract(&r);
    let p = &doc["process"];
    assert_eq!(types_of(p), ["commands", "plugins"]);
    let cmds: Vec<&str> = p["signals"].as_array().unwrap().iter().filter(|s| s["type"] == "commands").map(|s| s["path"].as_str().unwrap()).collect();
    assert_eq!(cmds.len(), 2, "{cmds:?}");
    assert!(!cmds.iter().any(|c| c.contains("rever")));
}

#[test]
fn analise11_user_plugin_counts_when_project_is_silent() {
    let r = process_repo("d11-user");
    write(&r.join("AGENTS.md"), "Always follow the superpowers workflow.\n");
    let home = temp("d11-user-h");
    write(&home.join(".claude/settings.json"), r#"{"enabledPlugins":{"superpowers@mkt":true}}"#);
    let (_, out) = analise(&r, &["--json"], &matt("d11-user-m"), &home);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(finding(&v, "project.process")["level"], "recommended");
    assert_eq!(types_of(&contract(&r)["process"]), ["instructions", "plugins"]);
}

#[test]
fn analise11_cycle_verb_is_whole_word() {
    let r = process_repo("d11-word");
    write(&r.join(".claude/skills/impeccable/SKILL.md"), "---\nname: impeccable\ndescription: Planning, explaining and applying polish\n---\n");
    write(&r.join(".claude/skills/proposer/SKILL.md"), "---\nname: proposer\ndescription: Tasking helper\n---\n");
    write(&r.join(".claude/skills/opsx-apply/SKILL.md"), "---\nname: opsx-apply\ndescription: x\n---\n");
    process_analise(&r, "d11-word");
    let doc = contract(&r);
    let cmds: Vec<&str> = doc["process"]["signals"].as_array().unwrap().iter().filter(|s| s["type"] == "commands").map(|s| s["path"].as_str().unwrap()).collect();
    assert_eq!(cmds, [".claude/skills/opsx-apply/SKILL.md"], "{cmds:?}");
}

#[test]
fn analise12_broken_local_reference_is_recommended() {
    let r = temp("d12-ref");
    git_init(&r);
    write(&r.join("docs/agents/issue-tracker.md"), "# t\nVeja `triage-labels.md` e [dom](domain.md) e [x](https://a.b/c.md) e [a](#ancora) e [ok](issue-tracker.md#top)\n");
    write(&r.join("docs/agents/domain.md"), "# d\n");
    write(&r.join("CLAUDE.md"), "[g](GLOSSARY.md)\n");
    let (home, m) = (temp("d12-h"), matt("d12-m"));
    let (_, out) = analise(&r, &["--json"], &m, &home);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    let f: Vec<&serde_json::Value> = v.as_array().unwrap().iter().filter(|f| f["id"] == "project.broken-ref").collect();
    assert_eq!(f.len(), 1, "{out}");
    assert_eq!(f[0]["level"], "recommended");
    let d = f[0]["detail"].as_str().unwrap();
    assert!(d.contains("docs/agents/issue-tracker.md") && d.contains("triage-labels.md") && d.contains("GLOSSARY.md"), "{d}");
    assert!(!d.contains("domain.md") && !d.contains("a.b"), "{d}");
}

fn broken_detail(name: &str, claude: &str, dot_claude: bool) -> String {
    let r = temp(name);
    git_init(&r);
    write(&r.join(if dot_claude { ".claude/CLAUDE.md" } else { "CLAUDE.md" }), claude);
    let (home, m) = (temp(&format!("{name}-h")), matt(&format!("{name}-m")));
    let (_, out) = analise(&r, &["--json"], &m, &home);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    v.as_array().unwrap().iter().find(|f| f["id"] == "project.broken-ref").map(|f| f["detail"].as_str().unwrap().to_string()).unwrap_or_default()
}

#[test]
fn scan06_refs_read_dot_claude_claude_md() {
    let d = broken_detail("s06-ref-dot", "[g](GLOSSARY.md)\n", true);
    assert!(d.contains("GLOSSARY.md"), "{d}");
}

#[test]
fn scan06_refs_see_ver_whole_word() {
    // "overview" termina em "view" e "oversee" em "see", mas não são a palavra.
    let d = broken_detail("s06-ref-word", "Faça o overview `a-exemplo.md` e oversee `b-exemplo.md`.\n", false);
    assert!(d.is_empty(), "{d}");
    let d = broken_detail("s06-ref-see", "Ver `c-real.md`.\n", false);
    assert!(d.contains("c-real.md"), "{d}");
}

#[test]
fn scan06_refs_link_with_parenthesis_in_target() {
    let d = broken_detail("s06-ref-par", "[x](docs/a(1).md)\n", false);
    assert!(d.contains("docs/a(1).md"), "{d}");
}

#[test]
fn t10_process_recall_returns_with_the_artifact_folder_as_needle() {
    let r = process_repo("t10-rfcs");
    for i in 1..=5 {
        write(&r.join(format!("rfcs/r{i}/plan.md")), "# plano\n- [ ] passo\n");
    }
    write(&r.join(".claude/settings.json"), r#"{"hooks":{"PreToolUse":[{"hooks":[{"type":"command","command":"test -d rfcs/ || exit 2"}]}]}}"#);
    write(&r.join("CLAUDE.md"), "# p\nTodo trabalho exige um rfcs/ aprovado.\n");
    let v = process_analise(&r, "t10-rfcs");
    assert_eq!(finding(&v, "project.process")["level"], "recommended", "{v}");
    assert_eq!(types_of(&contract(&r)["process"]), ["artifacts", "hooks", "instructions"]);
}

#[test]
fn doctor_reports_memory_on_index_size_and_last_dream() {
    let r = temp("doc-mem");
    git_init(&r);
    write(&r.join(".claude/settings.local.json"), &format!(r#"{{"autoMemoryDirectory":"{}"}}"#, mem_dir(&r).display()));
    write(&mem_dir(&r).join("MEMORY.md"), &"- [a](a.md) - x\n".repeat(150));
    write(&r.join(".git/fullchico/state.json"), r#"{"memory":{"closed_since_dream":2,"last_dream":"2026-12-01"}}"#);
    let (_, out) = doctor(&r, &["--json"], &matt("doc-mem-m"), &temp("doc-mem-h"));
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(finding(&v, "project.memory-enabled")["ok"], true);
    let idx = finding(&v, "project.memory-index");
    assert_eq!(idx["ok"], false);
    assert!(idx["detail"].as_str().unwrap().contains("150 linhas"), "{out}");
    assert!(finding(&v, "project.memory-dream")["title"].as_str().unwrap().contains("2026-12-01"), "{out}");
}

#[test]
fn doctor_reports_memory_off() {
    let r = temp("doc-memoff");
    git_init(&r);
    write(&r.join(".claude/settings.local.json"), r#"{"autoMemoryEnabled":false}"#);
    let (_, out) = doctor(&r, &["--json"], &matt("doc-memoff-m"), &temp("doc-memoff-h"));
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(finding(&v, "project.memory-enabled")["ok"], false);
}

#[test]
fn analise12_process_finding_points_to_the_flow_layer() {
    let r = process_repo("d12-step");
    tasks_in(&r, "openspec/changes", "- [ ] faz\n");
    write(&r.join("AGENTS.md"), "# a\nTodo trabalho passa por openspec antes do código.\n");
    let v = process_analise(&r, "d12-step");
    let fix = finding(&v, "project.process")["fix"].as_str().unwrap().to_string();
    assert!(fix.contains("/fullchico:flow") && fix.contains("só o dono dispara"), "{fix}");
    assert!(!fix.contains("Rode o scan"), "{fix}");
}

#[test]
fn analise12_process_decided_in_flow_is_info_with_history() {
    let r = process_repo("d12-done");
    tasks_in(&r, "openspec/changes", "- [ ] faz\n");
    write(&r.join("AGENTS.md"), "# a\nTodo trabalho passa por openspec antes do código.\n");
    write(&r.join(".git/fullchico/flow.json"), r#"{"version":1,"head":null,"generated_at":1764720000,"decisions":[],"demands":[]}"#);
    let v = process_analise(&r, "d12-done");
    let f = finding(&v, "project.process");
    assert_eq!(f["level"], "info");
    assert!(f["title"].as_str().unwrap().contains("decidido no fluxo (2025-12-03)"), "{f}");
    assert!(f["detail"].as_str().unwrap().contains("histórico"), "{f}");
}

#[test]
fn doctor_flags_old_format_files_and_asks_to_redo_the_layer() {
    let r = temp("doc-legacy");
    git_init(&r);
    for f in [".git/fullchico/analise.json", ".git/fullchico/fluxo.json", ".git/fullchico/registro.json", ".claude/fullchico.json"] {
        write(&r.join(f), "{}");
    }
    let (code, out) = doctor(&r, &["--json"], &matt("doc-legacy-m"), &temp("doc-legacy-h"));
    assert_eq!(code, 1, "{out}");
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    for (id, layer) in [("analyze", "fullchico analyze"), ("flow", "/fullchico:flow"), ("registry", "/fullchico:registry"), ("map", "/fullchico:registry")] {
        let f = finding(&v, &format!("project.legacy-{id}"));
        assert_eq!((f["ok"].clone(), f["level"].clone()), (serde_json::json!(false), serde_json::json!("required")), "{f}");
        assert!(f["fix"].as_str().unwrap().starts_with("formato antigo: refaça a preparação") && f["fix"].as_str().unwrap().contains(layer), "{f}");
    }
}

#[test]
fn doctor_without_old_format_files_has_no_legacy_finding() {
    let r = temp("doc-nolegacy");
    git_init(&r);
    write(&r.join(".git/fullchico/analysis.json"), "{}");
    write(&r.join(".claude/fullchico-map.json"), "{}");
    let (_, out) = doctor(&r, &["--json"], &matt("doc-nolegacy-m"), &temp("doc-nolegacy-h"));
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert!(!v.as_array().unwrap().iter().any(|f| f["id"].as_str().unwrap().starts_with("project.legacy-")), "{out}");
}

// ---- fresh: `fullchico install --fresh` ----

const V5_BLOCK: &str = "<!-- fullchico-harness:begin -->\n## FullChico harness\n\nThis project follows the tr flow.\n<!-- fullchico-harness:end -->\n";

fn git_in(r: &Path, args: &[&str]) -> String {
    let o = Command::new("git").args(["-c", "user.name=t", "-c", "user.email=t@t"]).args(args).current_dir(r).output().unwrap();
    assert!(o.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).trim().to_string()
}

/// Projeto que veio da v5: todos os restos, checkout numa branch de demanda limpa e o worktree `tr-seat-1` limpo.
fn v5_project(name: &str, ask_rule: bool) -> PathBuf {
    let r = temp(name);
    git_in(&r, &["init", "-q", "-b", "main"]);
    let ask = if ask_rule { r#","permissions":{"ask":["Bash(*install --fresh --yes*)"]}"# } else { "" };
    write(&r.join(".claude/settings.json"), &format!(r#"{{"enabledPlugins":{{"tr@fullchico":false,"memory@fullchico":true,"ponytail@ponytail":true}},"extraKnownMarketplaces":{{"fullchico":{{"source":{{"repo":"FullChico/x"}}}},"outro":{{}}}},"env":{{"Z":"1","A":"2"}}{ask}}}"#));
    write(&r.join(".claude/settings.local.json"), r#"{"enabledPlugins":{"tr@fullchico":true}}"#);
    write(&r.join(".claude/harness.json"), r#"{"gates":{}}"#);
    write(&r.join(".claude/current-demand"), "demand-x\n");
    write(&r.join(".git/harness-memory/note.md"), "x");
    write(&r.join("CLAUDE.md"), &format!("# Projeto\n\nRegras do dono.\n\n{V5_BLOCK}\n## Depois\n\nResto.\n"));
    write(&r.join(".claude/CLAUDE.md"), &format!("# Dentro\n\n{V5_BLOCK}"));
    write(&r.join("AGENTS.md"), &format!("{V5_BLOCK}"));
    write(&r.join(".codex/harness/tr/scripts/gate_cli.py"), "x");
    write(&r.join(".codex/hooks.json"), r#"{"hooks":{"PreToolUse":[{"matcher":"^Bash$","hooks":[{"type":"command","command":"python3 -I .codex/harness/tr/codex-hooks/pre.py"}]}]}}"#);
    write(&r.join(".codex/agents/tr-orchestrator.toml"), "# fullchico-managed\nname = \"tr-orchestrator\"\n");
    write(&r.join(".agents/skills/tr-codex/SKILL.md"), "x");
    write(&r.join(".agents/skills/graphify/SKILL.md"), "fica");
    write(&r.join("README.md"), "oi\n");
    write(&r.join(".gitignore"), ".claude/worktrees/\n");
    git_in(&r, &["add", "-A"]);
    git_in(&r, &["commit", "-q", "-m", "base"]);
    git_in(&r, &["checkout", "-q", "-b", "fullchico/demand-x"]);
    git_in(&r, &["worktree", "add", "-q", ".claude/worktrees/tr-seat-1", "-b", "tr-exec-1"]);
    r
}

fn fresh(r: &Path, args: &[&str]) -> (i32, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_fullchico"))
        .arg("install").args(args).arg(r)
        .env("HOME", temp("fresh-h")).env("PATH", fake_claude()).env("FULLCHICO_PLUGINS_FILE", matt("fresh-m"))
        .output().unwrap();
    (o.status.code().unwrap(), String::from_utf8_lossy(&o.stdout).to_string())
}

#[test]
fn fresh_without_yes_only_shows_the_plan_with_every_remnant() {
    let r = v5_project("fresh-plan", true);
    let before = snapshot(&r);
    let (code, out) = fresh(&r, &["--fresh"]);
    assert_eq!(code, 0, "{out}");
    for needle in [".claude/settings.json", ".claude/settings.local.json", "enabledPlugins.tr@fullchico", "enabledPlugins.memory@fullchico", "extraKnownMarketplaces.fullchico",
        ".claude/harness.json", ".claude/current-demand", "harness-memory", "CLAUDE.md: o bloco", ".claude/CLAUDE.md: o bloco", "AGENTS.md: o bloco",
        ".codex/harness/", ".codex/hooks.json", ".codex/agents/tr-orchestrator.toml", ".agents/skills/tr-codex", "fullchico/demand-x", "tr-seat-1", "--yes"] {
        assert!(out.contains(needle), "falta {needle:?} no plano:\n{out}");
    }
    assert!(!out.contains("skills/graphify"), "{out}");
    assert_eq!(snapshot(&r), before, "sem --yes nada muda");
    assert_eq!(git_in(&r, &["branch", "--show-current"]), "fullchico/demand-x");
}

#[test]
fn fresh_yes_backs_up_removes_returns_to_main_and_keeps_history() {
    let r = v5_project("fresh-yes", true);
    let (code, out) = fresh(&r, &["--fresh", "--yes"]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(git_in(&r, &["branch", "--show-current"]), "main");
    let branches = git_in(&r, &["branch", "--format=%(refname:short)"]);
    assert!(branches.contains("fullchico/demand-x") && branches.contains("tr-exec-1"), "branches nunca são apagadas: {branches}");
    assert!(!r.join(".claude/worktrees/tr-seat-1").exists());
    for gone in [".claude/harness.json", ".claude/current-demand", ".git/harness-memory", ".codex/harness", ".codex/hooks.json", ".codex/agents/tr-orchestrator.toml", ".agents/skills/tr-codex", "AGENTS.md"] {
        assert!(!r.join(gone).exists(), "{gone} devia ter saído");
    }
    assert!(r.join(".agents/skills/graphify/SKILL.md").exists());
    let claude = fs::read_to_string(r.join("CLAUDE.md")).unwrap();
    assert_eq!(claude, "# Projeto\n\nRegras do dono.\n\n## Depois\n\nResto.\n");
    assert_eq!(fs::read_to_string(r.join(".claude/CLAUDE.md")).unwrap(), "# Dentro\n");
    let s: serde_json::Value = serde_json::from_str(&fs::read_to_string(r.join(".claude/settings.json")).unwrap()).unwrap();
    assert_eq!(s["enabledPlugins"], serde_json::json!({"ponytail@ponytail": true}));
    assert_eq!(s["extraKnownMarketplaces"], serde_json::json!({"outro": {}}));
    assert_eq!(s["env"].as_object().unwrap().keys().next().unwrap(), "Z", "ordem preservada");
    let l: serde_json::Value = serde_json::from_str(&fs::read_to_string(r.join(".claude/settings.local.json")).unwrap()).unwrap();
    assert!(l.get("enabledPlugins").is_none());
    let backups: Vec<_> = fs::read_dir(r.join(".git/fullchico/fresh-backup")).unwrap().flatten().collect();
    assert_eq!(backups.len(), 1);
    let b = backups[0].path();
    assert!(fs::read_to_string(b.join("CLAUDE.md")).unwrap().contains("fullchico-harness:begin"));
    for kept in [".claude/harness.json", ".claude/current-demand", ".git/harness-memory/note.md", ".codex/harness/tr/scripts/gate_cli.py", ".codex/hooks.json", ".agents/skills/tr-codex/SKILL.md", "AGENTS.md", ".claude/settings.json"] {
        assert!(b.join(kept).exists(), "backup sem {kept}");
    }
    let (_, out) = doctor(&r, &["--json"], &matt("fresh-yes-m"), &temp("fresh-yes-h"));
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert!(remnant_ids(&v).is_empty(), "{out}");
}

#[test]
fn fresh_yes_with_uncommitted_change_does_not_switch_branch() {
    let r = v5_project("fresh-dirty", true);
    write(&r.join("README.md"), "mudei e não commitei\n");
    let (code, out) = fresh(&r, &["--fresh", "--yes"]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(git_in(&r, &["branch", "--show-current"]), "fullchico/demand-x");
    assert!(out.contains("não troquei de branch"), "{out}");
    assert_eq!(fs::read_to_string(r.join("README.md")).unwrap(), "mudei e não commitei\n");
    assert!(!r.join(".claude/harness.json").exists(), "o resto sai mesmo assim");
}

#[test]
fn fresh_yes_keeps_a_worktree_with_local_changes() {
    let r = v5_project("fresh-wt", true);
    write(&r.join(".claude/worktrees/tr-seat-1/sujo.txt"), "x");
    let (code, out) = fresh(&r, &["--fresh", "--yes"]);
    assert_eq!(code, 0, "{out}");
    assert!(r.join(".claude/worktrees/tr-seat-1").exists(), "sem --force o worktree sujo fica");
    assert!(out.contains("recusou remover o worktree"), "{out}");
}

#[test]
fn fresh_yes_without_the_ask_rule_refuses_and_install_writes_it() {
    let r = v5_project("fresh-noask", false);
    let before = snapshot(&r);
    let (code, out) = fresh(&r, &["--fresh", "--yes"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("fullchico install"), "{out}");
    assert_eq!(snapshot(&r), before);
    assert_eq!(git_in(&r, &["branch", "--show-current"]), "fullchico/demand-x");
    fresh(&r, &[]);
    let s: serde_json::Value = serde_json::from_str(&fs::read_to_string(r.join(".claude/settings.json")).unwrap()).unwrap();
    assert!(s["permissions"]["ask"].as_array().unwrap().iter().any(|x| x == "Bash(*install --fresh --yes*)"), "{s}");
}

#[test]
fn doctor_flags_v5_files_and_suggests_fresh() {
    let r = v5_project("fresh-doc", true);
    let (_, out) = doctor(&r, &["--json"], &matt("fresh-doc-m"), &temp("fresh-doc-h"));
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    let f = finding(&v, "project.v5-files");
    assert!(f["fix"].as_str().unwrap().contains("fullchico install --fresh") && f["detail"].as_str().unwrap().contains(".claude/harness.json"), "{f}");
    assert!(finding(&v, "project.v5-memory")["fix"].as_str().unwrap().contains("--fresh"));
}

// ---- plugin on|off|list: o cinto por projeto ----

const ALL_ON: &str = r#"{"enabledPlugins":{"mattpocock-skills@claude-plugins-official":true,"ponytail@ponytail":true,"headroom@headroom-marketplace":true},"env":{"Z":"1","PONYTAIL_DEFAULT_MODE":"ultra"}}"#;

fn json_of(p: &Path) -> serde_json::Value {
    serde_json::from_str(&fs::read_to_string(p).unwrap()).unwrap()
}

fn json_of_str(s: &str) -> serde_json::Value {
    serde_json::from_str(s).unwrap()
}

fn exec_bit(p: &Path) {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(p, fs::Permissions::from_mode(0o755)).unwrap();
}

#[test]
fn plugin_on_all_uses_the_native_paths_and_is_idempotent() {
    let (r, home, m, path) = (git_repo("pl-on"), temp("pl-on-h"), belt_plugins("pl-on-m"), fake_claude());
    let (code, out) = fullchico(&["plugin", "on", "all", r.to_str().unwrap()], &path, &home, &m);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("próxima sessão"), "{out}");
    let calls = fake_calls(&path);
    for key in ["mattpocock-skills@claude-plugins-official", "ponytail@ponytail", "headroom@headroom-marketplace"] {
        assert!(calls.contains(&format!("claude plugin enable {key} --scope project")), "{calls:?}");
    }
    assert!(calls.contains(&"headroom init claude".to_string()), "{calls:?}");
    assert_eq!(json_of(&r.join(".claude/settings.json"))["env"]["PONYTAIL_DEFAULT_MODE"], "ultra");
    // segunda vez, com tudo já ligado: nenhuma chamada nova de enable nem de init
    write(&r.join(".claude/settings.json"), ALL_ON);
    let before = fake_calls(&path).len();
    let (code, out) = fullchico(&["plugin", "on", "all", r.to_str().unwrap()], &path, &home, &m);
    assert_eq!(code, 0, "{out}");
    assert_eq!(fake_calls(&path).len(), before, "{out}");
    assert!(out.contains("já ligado"), "{out}");
}

#[test]
fn plugin_on_installs_a_missing_plugin_in_project_scope_and_refuses_unknown_names() {
    let (r, home, m, path) = (git_repo("pl-inst"), temp("pl-inst-h"), matt("pl-inst-m"), fake_claude());
    let (_, out) = fullchico(&["plugin", "on", "ponytail", r.to_str().unwrap()], &path, &home, &m);
    assert!(fake_calls(&path).contains(&"claude plugin install ponytail@ponytail --scope project".to_string()), "{out}");
    let (code, out) = fullchico(&["plugin", "on", "nada", r.to_str().unwrap()], &path, &home, &m);
    assert_eq!(code, 1);
    assert!(out.contains("desconhecido"), "{out}");
}

#[test]
fn plugin_off_undoes_only_what_headroom_wrote_and_never_touches_the_machine() {
    let (r, home, m, path) = (git_repo("pl-off"), temp("pl-off-h"), belt_plugins("pl-off-m"), fake_claude());
    write(&home.join(".claude/settings.json"), r#"{"hooks":{"PreToolUse":[{"hooks":[{"command":"rtk hook claude"}]}]}}"#);
    let global = fs::read_to_string(home.join(".claude/settings.json")).unwrap();
    write(&r.join(".claude/settings.json"), ALL_ON);
    let mut local = json_of_str(HEADROOM_INIT);
    local["env"]["KEEP"] = "1".into();
    local["hooks"]["PreToolUse"].as_array_mut().unwrap().push(serde_json::json!({"matcher":"Bash","hooks":[{"type":"command","command":"meu-gancho"}]}));
    write(&r.join(".claude/settings.local.json"), &local.to_string());
    // `all` inclui o Matt, que não desliga (coração do ciclo): sai 1, mas os outros desligam
    let (code, out) = fullchico(&["plugin", "off", "all", r.to_str().unwrap()], &path, &home, &m);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("não desliga"), "{out}");
    let calls = fake_calls(&path);
    // dependências do fullchico: o Claude Code recusa o disable com o fullchico ligado, então nada de `plugin disable`
    assert!(calls.iter().all(|c| !c.contains("plugin disable") && !c.contains("unwrap") && !c.contains("uninstall")), "{calls:?}");
    let s = json_of(&r.join(".claude/settings.json"));
    assert!(s["env"].get("PONYTAIL_DEFAULT_MODE").is_none() && s["env"]["Z"] == "1");
    assert_eq!((s["env"]["FULLCHICO_RTK"].as_str(), s["env"]["FULLCHICO_GRAPHIFY"].as_str()), (Some("off"), Some("off")));
    assert_eq!((s["env"]["FULLCHICO_PONYTAIL"].as_str(), s["env"]["FULLCHICO_HEADROOM"].as_str()), (Some("off"), Some("off")));
    // o doctor mostra o desligado por escolha como informação, não como falha obrigatória
    let (_, doc) = fullchico(&["doctor", r.to_str().unwrap(), "--json"], &path, &home, &m);
    let headroom = serde_json::from_str::<serde_json::Value>(&doc).ok()
        .and_then(|v| v.as_array().and_then(|a| a.iter().find(|f| f["id"] == "project.belt-headroom").cloned()));
    assert_eq!(headroom.map(|f| f["level"].clone()), Some(serde_json::json!("info")), "{doc}");
    let l = json_of(&r.join(".claude/settings.local.json"));
    assert!(l["env"].get("ANTHROPIC_BASE_URL").is_none() && l["env"].get("ENABLE_TOOL_SEARCH").is_none() && l["env"]["KEEP"] == "1", "{l}");
    assert!(l["hooks"].get("SessionStart").is_none());
    let pre = l["hooks"]["PreToolUse"].as_array().unwrap();
    assert!(pre.len() == 1 && pre[0]["hooks"][0]["command"] == "meu-gancho", "{l}");
    assert_eq!(fs::read_to_string(home.join(".claude/settings.json")).unwrap(), global, "o settings global não muda");
    // religar tira a chave de desligado
    let (code, _) = fullchico(&["plugin", "on", "rtk", r.to_str().unwrap()], &path, &home, &m);
    assert_eq!(code, 0);
    assert!(json_of(&r.join(".claude/settings.json"))["env"].get("FULLCHICO_RTK").is_none());
}

#[test]
fn rtk_hook_obeys_the_project_switch() {
    let (r, m) = (git_repo("pl-rtk"), matt("pl-rtk-m"));
    let path = fake_claude();
    let d = std::env::split_paths(&path).next().unwrap();
    write(&d.join("rtk"), "#!/bin/sh\ncat >/dev/null\necho '{\"rewritten\":true}'\n");
    exec_bit(&d.join("rtk"));
    // A primeira execução de um programa recém-criado pode demorar segundos sob carga (o gancho dá 5 s ao `rtk`): aquece antes.
    let _ = Command::new(d.join("rtk")).stdin(Stdio::null()).output();
    let payload = format!(r#"{{"hook_event_name":"PreToolUse","tool_name":"Bash","cwd":"{}","tool_input":{{"command":"git status"}}}}"#, r.display());
    let (_, out) = run_path(&["hook", "rtk"], &payload, &m, Some(&path));
    assert!(out.contains("rewritten"), "{out}");
    write(&r.join(".claude/settings.json"), r#"{"env":{"FULLCHICO_RTK":"off"}}"#);
    let (_, out) = run_path(&["hook", "rtk"], &payload, &m, Some(&path));
    assert!(out.trim().is_empty(), "{out}");
}

#[test]
fn graphify_off_skips_the_graph_keeps_the_data_and_moves_the_mcp() {
    let (r, home, m) = (git_repo("pl-gr"), temp("pl-gr-h"), matt("pl-gr-m"));
    let path = graph_path("pl-gr", true);
    let path = with_program(&path, "graphify-mcp");
    write(&r.join(".mcp.json"), r#"{"mcpServers":{"outro":{"command":"x"}}}"#);
    let (code, out) = fullchico(&["plugin", "on", "graphify", r.to_str().unwrap()], &path, &home, &m);
    assert_eq!(code, 0, "{out}");
    let mcp = json_of(&r.join(".mcp.json"));
    assert_eq!(mcp["mcpServers"]["graphify"]["command"], "graphify-mcp");
    assert!(mcp["mcpServers"]["outro"].is_object());
    fullchico(&["analyze", r.to_str().unwrap()], &path, &home, &m);
    assert!(r.join("graphify-out/graph.json").exists());
    let (code, out) = fullchico(&["plugin", "off", "graphify", r.to_str().unwrap()], &path, &home, &m);
    assert_eq!(code, 0, "{out}");
    let mcp = json_of(&r.join(".mcp.json"));
    assert!(mcp["mcpServers"].get("graphify").is_none() && mcp["mcpServers"]["outro"].is_object());
    assert!(r.join("graphify-out/graph.json").exists(), "o off não apaga o grafo");
    fs::remove_dir_all(r.join("graphify-out")).unwrap();
    let (_, out) = fullchico(&["analyze", r.to_str().unwrap()], &path, &home, &m);
    assert!(!r.join("graphify-out").exists(), "{out}");
    assert!(out.contains("plugin off graphify"), "{out}");
}

#[test]
fn plugin_list_shows_three_states_per_item() {
    let (r, home, m, path) = (git_repo("pl-list"), temp("pl-list-h"), belt_plugins("pl-list-m"), fake_claude());
    write(&r.join(".claude/settings.json"), ALL_ON);
    let (code, out) = fullchico(&["plugin", "list", r.to_str().unwrap()], &path, &home, &m);
    assert_eq!(code, 0);
    let line = |n: &str| out.lines().find(|l| l.starts_with(n)).unwrap_or_else(|| panic!("{n}: {out}")).to_string();
    let matt = line("mattpocock-skills");
    assert!(matt.contains("instalado: sim") && matt.contains("ligado: sim") && matt.contains("ativo: sim"), "{out}");
    assert!(line("ponytail").contains("ativo: sim"));
    assert!(line("headroom").contains("instalado: sim") && line("headroom").contains("ativo: não"), "{out}");
    assert!(out.contains("sem roteamento"), "{out}");
}

#[test]
fn doctor_belt_headroom_routed_without_proxy_is_required_and_explains() {
    let (r, home, m, path) = (git_repo("pl-doc"), temp("pl-doc-h"), belt_plugins("pl-doc-m"), fake_claude());
    write(&r.join(".claude/settings.json"), ALL_ON);
    write(&r.join(".claude/settings.local.json"), HEADROOM_INIT);
    let (code, out) = fullchico(&["doctor", r.to_str().unwrap(), "--json"], &path, &home, &m);
    assert_eq!(code, 1, "{out}");
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    let f = finding(&v, "project.belt-headroom");
    assert_eq!((f["level"].as_str(), f["ok"].as_bool()), (Some("required"), Some(false)));
    assert_eq!(f["fix"], "fullchico plugin on headroom");
    assert!(f["detail"].as_str().unwrap().contains("sem caminho"), "{f}");
    assert!(f["title"].as_str().unwrap().contains("instalado ✓ · ligado ✓ · ativo ✗"), "{f}");
}

#[test]
fn doctor_belt_missing_programs_show_the_install_command_and_global_rtk_is_expected() {
    let (r, home, m) = (git_repo("pl-doc2"), temp("pl-doc2-h"), belt_plugins("pl-doc2-m"));
    let bin = temp("pl-doc2-bin");
    let only = std::env::join_paths([bin.clone(), "/usr/bin".into(), "/bin".into()]).unwrap();
    write(&bin.join("claude"), "#!/bin/sh\necho 2.0.0\n");
    write(&bin.join("rtk"), "#!/bin/sh\nexit 0\n");
    exec_bit(&bin.join("claude"));
    exec_bit(&bin.join("rtk"));
    write(&home.join(".claude/settings.json"), r#"{"hooks":{"PreToolUse":[{"hooks":[{"command":"rtk hook claude"}]}]}}"#);
    let (_, out) = fullchico(&["doctor", r.to_str().unwrap(), "--json"], &only, &home, &m);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert!(finding(&v, "project.belt-headroom")["detail"].as_str().unwrap().contains("uv tool install headroom-ai"), "{out}");
    assert!(finding(&v, "project.belt-graphify")["detail"].as_str().unwrap().contains("uv tool install graphifyy"), "{out}");
    assert_eq!(finding(&v, "project.belt-rtk")["ok"], true);
    assert!(!v.as_array().unwrap().iter().any(|f| f["id"] == "project.belt-rtk-note"), "o gancho global do rtk é o esperado: {out}");
    write(&r.join(".claude/settings.json"), r#"{"env":{"FULLCHICO_RTK":"off"}}"#);
    let (_, out) = fullchico(&["doctor", r.to_str().unwrap(), "--json"], &only, &home, &m);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(finding(&v, "project.belt-rtk")["ok"], false);
}

#[test]
fn doctor_belt_graphify_older_than_head_warns() {
    let (r, home, m) = (git_repo("pl-doc3"), temp("pl-doc3-h"), matt("pl-doc3-m"));
    let path = graph_path("pl-doc3", true);
    write(&r.join("graphify-out/graph.json"), "{}");
    fs::File::options().write(true).open(r.join("graphify-out/graph.json")).unwrap().set_modified(std::time::SystemTime::UNIX_EPOCH).unwrap();
    git_in(&r, &["add", "-A"]);
    git_in(&r, &["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "-m", "x"]);
    let (_, out) = fullchico(&["doctor", r.to_str().unwrap(), "--json"], &path, &home, &m);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert!(finding(&v, "project.belt-graphify-note")["detail"].as_str().unwrap().contains("mais velho que o HEAD"), "{out}");
}

#[test]
fn install_turns_the_belt_on_and_says_it_counts_next_session() {
    let (r, home, m, path) = (git_repo("pl-install"), temp("pl-install-h"), belt_plugins("pl-install-m"), fake_claude());
    let (code, out) = fullchico(&["install", r.to_str().unwrap()], &path, &home, &m);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("próxima sessão"), "{out}");
    let calls = fake_calls(&path);
    assert!(calls.contains(&"claude plugin enable headroom@headroom-marketplace --scope project".to_string()), "{calls:?}");
    assert!(calls.contains(&"headroom init claude".to_string()), "{calls:?}");
}

#[test]
fn p1_doctor_requires_tracker_in_docs_specs() {
    let r = temp("p1-doc");
    git_init(&r);
    write(&r.join("docs/agents/issue-tracker.md"), "Specs em `.scratch/<slug>/`.\n");
    let (_, out) = doctor(&r, &["--json"], &matt("p1-doc-m"), &temp("p1-doc-h"));
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    let f = finding(&v, "project.tracker");
    assert_eq!((f["level"].as_str(), f["ok"].as_bool()), (Some("required"), Some(false)));
    assert!(f["fix"].as_str().unwrap().contains("/fullchico:flow"), "{f}");
    write(&r.join("docs/agents/issue-tracker.md"), "Specs em `docs/specs/<slug>/`.\n");
    let (_, out) = doctor(&r, &["--json"], &matt("p1-doc-m"), &temp("p1-doc-h2"));
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(finding(&v, "project.tracker")["ok"], true);
    assert!(!has_finding(&v, "project.worktreeinclude"));
}

#[test]
fn p1_v5_format_under_docs_specs_is_detected_by_format_not_by_folder_name() {
    let r = process_repo("p1-v5");
    for c in ["a", "b", "c", "d", "e"] {
        write(&r.join(format!("docs/specs/{c}/spec.md")), "Status: draft\n");
        write(&r.join(format!("docs/specs/{c}/issues/01-x.md")), "Status: ready-for-agent\n");
    }
    write(&r.join("CLAUDE.md"), "# p\nSempre siga o processo dos specs antes de commitar.\n");
    process_analise(&r, "p1-v5");
    let doc = contract(&r);
    assert!(types_of(&doc["process"]).contains(&"artifacts".to_string()), "{doc}");
    // o contrato do harness (NNN-slug com spec.md) é o ciclo do Matt, não concorrente
    let r2 = process_repo("p1-v5b");
    for c in ["001-a", "002-b", "003-c", "004-d", "005-e"] {
        write(&r2.join(format!("docs/specs/{c}/spec.md")), "Status: draft\n");
        write(&r2.join(format!("docs/specs/{c}/issues/01-x.md")), "Status: ready-for-agent\n");
    }
    process_analise(&r2, "p1-v5b");
    assert!(types_of(&contract(&r2)["process"]).is_empty(), "{}", contract(&r2));
}

#[test]
fn p1_doctor_flags_two_demand_dirs_with_the_same_nnn() {
    let r = temp("p1-nnn");
    git_init(&r);
    write(&r.join("docs/agents/issue-tracker.md"), "Specs em `docs/specs/<slug>/`.\n");
    write(&r.join("docs/specs/001-a/spec.md"), "x");
    write(&r.join("docs/specs/002-b/spec.md"), "x");
    let (_, out) = doctor(&r, &["--json"], &matt("p1-nnn-m"), &temp("p1-nnn-h"));
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(finding(&v, "project.demand-order")["ok"], true);
    write(&r.join("docs/specs/002-c/spec.md"), "x");
    let (_, out) = doctor(&r, &["--json"], &matt("p1-nnn-m"), &temp("p1-nnn-h2"));
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    let f = finding(&v, "project.demand-order");
    assert_eq!((f["level"].as_str(), f["ok"].as_bool()), (Some("required"), Some(false)));
    assert!(f["detail"].as_str().unwrap().contains("002-b, 002-c"), "{f}");
}
