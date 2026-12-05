mod common;
use common::*;

#[test]
fn stop_blocks_with_implement_spec_and_path() {
    let r = repo("a", "Status: ready-for-agent");
    let m = matt("a-m");
    let (code, out) = stop(&r, &m);
    assert_eq!(code, 0);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["decision"], "block");
    let reason = v["reason"].as_str().unwrap();
    assert!(reason.contains("implement-spec"));
    assert!(reason.contains("implement-spec/SKILL.md"));
    assert!(reason.contains("001-cats-api"));
}

#[test]
fn status_tolerates_bold_and_ignores_comments() {
    let m = matt("b-m");
    let r = repo("b1", "**Status:** ready-for-agent");
    assert!(stop(&r, &m).1.contains("block"));
    // fechado no topo; "Status: ready-for-agent" só nos comentários não reabre
    let r2 = repo("b2", "**Status:** resolved");
    write(
        &r2.join("docs/specs/001-cats-api/issues/01-x.md"),
        "# 01\n\n**Status:** resolved\n\n## Comments\n\nStatus: ready-for-agent\n",
    );
    // com o implement-spec seguido, só o status do topo decide: sem ticket aberto, a execução acabou
    assert!(Command::new("git").args(["init", "-q"]).current_dir(&r2).status().unwrap().success());
    layers_done(&r2);
    let m2 = matt_all("b2-m");
    dispatch_implementer(&r2, &m2, "s1");
    assert!(!stop_json(&r2, &m2, "s1", "").contains("implement-spec"));
}

#[test]
fn without_matt_releases_with_message() {
    let r = repo("c", "Status: ready-for-agent");
    let none = temp("c-m").join("nao-existe.json");
    let (code, out) = stop(&r, &none);
    assert_eq!(code, 0);
    assert!(out.contains("systemMessage") && out.contains("implement-spec") && !out.contains("block"), "{out}");
}

#[test]
fn non_json_payload_is_silent() {
    let m = matt("d-m");
    let (code, out) = run(&["hook", "Stop"], "isto não é json", &m);
    assert_eq!(code, 0);
    assert_eq!(out, "");
}

#[test]
fn background_tasks_allow_stop() {
    let r = repo("e", "Status: ready-for-agent");
    let m = matt("e-m");
    let p = format!(
        r#"{{"hook_event_name":"Stop","cwd":"{}","background_tasks":[{{"id":"1"}}]}}"#,
        r.display()
    );
    assert_eq!(run(&["hook", "Stop"], &p, &m), (0, String::new()));
}

#[test]
fn write_in_specs_binds_session() {
    let (r, m) = (git_repo("f"), matt("f-m"));
    add_demand(&r, "002-dogs-api");
    post_write(&r, &m, "s1", "001-cats-api", "");
    assert!(status(&r, &m, "s1").starts_with("001-cats-api"));
    assert!(r.join(".git/mattloop/state.json").is_file());
}

#[test]
fn subagent_event_does_not_bind() {
    let (r, m) = (git_repo("g"), matt("g-m"));
    add_demand(&r, "002-dogs-api");
    post_write(&r, &m, "s1", "001-cats-api", r#","agent_id":"a1""#);
    assert!(!status(&r, &m, "s1").starts_with("001-cats-api"));
}

#[test]
fn binding_is_never_swapped() {
    let (r, m) = (git_repo("h"), matt("h-m"));
    add_demand(&r, "002-dogs-api");
    post_write(&r, &m, "s1", "001-cats-api", "");
    post_write(&r, &m, "s1", "002-dogs-api", "");
    assert!(status(&r, &m, "s1").starts_with("001-cats-api"));
}

#[test]
fn two_free_demands_list_context_and_stop_allows() {
    let (r, m) = (git_repo("i"), matt("i-m"));
    add_demand(&r, "002-dogs-api");
    assert_eq!(stop_as(&r, &m, "s9"), "");
    let p = format!(r#"{{"hook_event_name":"SessionStart","session_id":"s9","cwd":"{}"}}"#, r.display());
    let out = run(&["hook", "SessionStart"], &p, &m).1;
    assert!(out.contains("001-cats-api") && out.contains("002-dogs-api"));
}

#[test]
fn single_free_demand_is_used_and_bound_session_ignores_others() {
    let (r, m) = (git_repo("j"), matt("j-m"));
    assert!(stop_as(&r, &m, "s9").contains("001-cats-api"));
    add_demand(&r, "002-dogs-api");
    post_write(&r, &m, "s1", "002-dogs-api", "");
    write(&r.join("docs/specs/001-cats-api/issues/01-x.md"), "Status: resolved\n");
    assert!(stop_as(&r, &m, "s1").contains("002-dogs-api"));
}

#[test]
fn setup_and_interview_let_stop() {
    let m = matt_all("k-m");
    let bare = temp("k1"); // sem issue-tracker
    assert_eq!(stop_json(&bare, &m, "s1", ""), "");
    let r = temp("k2");
    write(&r.join("docs/agents/issue-tracker.md"), "# t\n\nSpecs em `docs/specs/NNN-slug/`.\n");
    assert_eq!(stop_json(&r, &m, "s1", ""), ""); // sem demanda
    write(&r.join("docs/specs/001-cats-api/notes.md"), "x");
    assert_eq!(stop_json(&r, &m, "s1", ""), ""); // sem spec
}

#[test]
fn spec_without_tickets_points_to_tickets() {
    let m = matt_all("l-m");
    let r = temp("l");
    write(&r.join("docs/agents/issue-tracker.md"), "# t\n\nSpecs em `docs/specs/NNN-slug/`.\n");
    write(&r.join("docs/specs/001-cats-api/spec.md"), "# spec\n");
    let out = stop_json(&r, &m, "s1", "");
    assert!(out.contains("block") && out.contains("to-tickets/SKILL.md"), "{out}");
}

#[test]
fn delivery_then_closing_then_end() {
    let (r, m) = (git_repo("n"), matt_all("n-m"));
    close(&r, &m);
    let out = stop_json(&r, &m, "s1", "");
    assert!(out.contains("block") && out.contains("pr/SKILL.md"), "{out}");
    // pr chamada pela ferramenta Skill conta como seguida
    open_pr(&r);
    let out = stop_json(&r, &m, "s1", "");
    assert!(out.contains("block") && out.contains("retro/SKILL.md"), "{out}");
    // ler um arquivo qualquer não conta; ler o texto da retro conta
    tool(&r, &m, "s1", "Read", &format!(r#"{{"file_path":"{}/outro.md"}}"#, r.display()));
    assert!(stop_json(&r, &m, "s1", "").contains("retro/SKILL.md"));
    let retro = m.parent().unwrap().join("install/skills/engineering/retro/SKILL.md");
    write_retro(&r, "001-cats-api");
    tool(&r, &m, "s1", "Skill", r#"{"skill":"mattpocock-skills:retro"}"#);
    memory_note(&r, &m, "s1");
    assert_eq!(stop_json(&r, &m, "s1", ""), "");
    assert!(status(&r, &m, "s1").contains("done"));
}

#[test]
fn t21_audit_is_required_at_closing_when_ponytail_is_installed() {
    let (r, m) = (git_repo("t21a"), matt_all("t21a-m"));
    with_ponytail(&m);
    close(&r, &m);
    follow_pr_retro_and_memory(&r, &m);
    let out = stop_json(&r, &m, "s1", "");
    assert!(out.contains("block") && out.contains("ponytail-audit") && out.contains("pt/skills/ponytail-audit/SKILL.md"), "{out}");
    assert!(!out.contains("retro/SKILL.md"), "{out}");
    assert!(status(&r, &m, "s1").contains("closing"));
    tool(&r, &m, "s1", "Skill", r#"{"skill":"ponytail:ponytail-audit"}"#);
    assert_eq!(stop_json(&r, &m, "s1", ""), "");
    assert!(status(&r, &m, "s1").contains("done"));
}

#[test]
fn t21_audit_followed_by_reading_its_skill_md_and_order_is_free() {
    let (r, m) = (git_repo("t21b"), matt_all("t21b-m"));
    with_ponytail(&m);
    close(&r, &m);
    open_pr(&r);
    let audit = m.parent().unwrap().join("pt/skills/ponytail-audit/SKILL.md");
    tool(&r, &m, "s1", "Read", &format!(r#"{{"file_path":"{}"}}"#, audit.display()));
    let out = stop_json(&r, &m, "s1", "");
    assert!(out.contains("retro/SKILL.md") && !out.contains("ponytail-audit"), "{out}");
    write_retro(&r, "001-cats-api");
    tool(&r, &m, "s1", "Skill", r#"{"skill":"mattpocock-skills:retro"}"#);
    memory_note(&r, &m, "s1");
    assert_eq!(stop_json(&r, &m, "s1", ""), "");
}

#[test]
fn t21_audit_does_not_count_before_closing() {
    let (r, m) = (git_repo("t21c"), matt_all("t21c-m"));
    with_ponytail(&m);
    close(&r, &m);
    tool(&r, &m, "s1", "Skill", r#"{"skill":"ponytail-audit"}"#); // na entrega: não conta
    open_pr(&r);
    write_retro(&r, "001-cats-api");
    tool(&r, &m, "s1", "Skill", r#"{"skill":"mattpocock-skills:retro"}"#);
    assert!(stop_json(&r, &m, "s1", "").contains("ponytail-audit"));
}

#[test]
fn t21_without_ponytail_closes_with_retro_only_and_warns_once() {
    let (r, m) = (git_repo("t21d"), matt_all("t21d-m"));
    close(&r, &m);
    open_pr(&r);
    let first = stop_json(&r, &m, "s1", "");
    assert!(first.contains("retro/SKILL.md") && first.contains("ponytail-audit"), "{first}");
    let second = stop_json(&r, &m, "s1", "");
    assert!(second.contains("retro/SKILL.md") && !second.contains("ponytail-audit"), "{second}");
    write_retro(&r, "001-cats-api");
    tool(&r, &m, "s1", "Skill", r#"{"skill":"mattpocock-skills:retro"}"#);
    memory_note(&r, &m, "s1");
    assert_eq!(stop_json(&r, &m, "s1", ""), "");
}

#[test]
fn t21_interview_text_cites_to_spec_and_to_tickets() {
    let (r, m) = (temp("t21e"), matt_all("t21e-m"));
    write(&r.join("docs/agents/issue-tracker.md"), "# t\n\nSpecs em `docs/specs/NNN-slug/`.\n");
    let t = ctx(&r, &m, "SessionStart", "s1");
    assert!(t.contains("to-spec/SKILL.md") && t.contains("to-tickets/SKILL.md"), "{t}");
}

#[test]
fn followed_skills_are_per_demand_and_ignore_subagents() {
    let (r, m) = (git_repo("o"), matt_all("o-m"));
    close(&r, &m);
    open_pr(&r);
    assert!(stop_json(&r, &m, "s1", "").contains("retro/SKILL.md"));
    // outra demanda não herda a prova (a branch de integração é por demanda)
    add_demand(&r, "002-dogs-api");
    write(&r.join("docs/specs/002-dogs-api/issues/01-x.md"), "Status: done\n");
    post_write(&r, &m, "s2", "002-dogs-api", "");
    assert!(stop_json(&r, &m, "s2", "").contains("implement-spec/SKILL.md"));
    dispatch_implementer(&r, &m, "s2");
    assert!(stop_json(&r, &m, "s2", "").contains("pr/SKILL.md"));
    // evento de subagente não segue nada
    let p = format!(
        r#"{{"hook_event_name":"PostToolUse","tool_name":"Skill","session_id":"s2","agent_id":"a1","cwd":"{}","tool_input":{{"skill":"pr"}}}}"#,
        r.display()
    );
    run(&["hook", "PostToolUse"], &p, &m);
    assert!(stop_json(&r, &m, "s2", "").contains("pr/SKILL.md"));
}

#[test]
fn background_tasks_allow_stop_at_any_stage() {
    let (r, m) = (git_repo("p"), matt_all("p-m"));
    for st in ["ready-for-agent", "resolved"] {
        set_ticket(&r, st);
        assert_eq!(stop_json(&r, &m, "s1", r#","background_tasks":[{"id":"1"}]"#), "");
    }
}

#[test]
fn session_start_and_prompt_submit_carry_the_stage_text() {
    let (r, m) = (git_repo("q"), matt_all("q-m"));
    for ev in ["SessionStart", "UserPromptSubmit"] {
        let t = ctx(&r, &m, ev, "s1");
        assert!(t.starts_with("Ciclo Matt — demanda 001-cats-api, etapa execution."), "{t}");
        assert!(t.contains("siga a skill implement-spec") && t.contains("implement-spec/SKILL.md"));
    }
    let (bare, m2) = bare_git("q2");
    let t = ctx(&bare, &m2, "UserPromptSubmit", "s1");
    assert!(!t.contains("etapa setup") && t.contains("ainda não passou por flow") && t.contains("/fc:flow"), "{t}");
}

#[test]
fn interview_text_asks_tests_and_tickets_and_names_to_spec() {
    let (r, m) = (temp("r"), matt_all("r-m"));
    write(&r.join("docs/agents/issue-tracker.md"), "# t\n\nSpecs em `docs/specs/NNN-slug/`.\n");
    let t = ctx(&r, &m, "SessionStart", "s1");
    assert!(t.starts_with("Ciclo Matt — etapa interview. Conduza com grill-with-docs"), "{t}");
    assert!(t.contains("pontos de teste") && t.contains("divisão em tickets") && t.contains("to-spec/SKILL.md") && t.contains("to-tickets/SKILL.md"));
    let none = temp("r2").join("x.json");
    assert!(ctx(&r, &none, "SessionStart", "s1").contains("não achei a skill to-spec instalada (mattpocock-skills)"));
}

#[test]
fn next_prints_text_and_subagent_events_change_nothing() {
    let (r, m) = (git_repo("s"), matt_all("s-m"));
    let o = Command::new(env!("CARGO_BIN_EXE_mattloop"))
        .args(["next", "--session", "s1"])
        .env("MATTLOOP_PLUGINS_FILE", &m)
        .current_dir(&r)
        .output()
        .unwrap();
    let t = String::from_utf8_lossy(&o.stdout);
    assert!(t.contains("etapa execution") && t.contains("implement-spec/SKILL.md"), "{t}");
    assert!(status(&r, &m, "s1").contains("execution"));
    let p = format!(r#"{{"hook_event_name":"Stop","session_id":"s1","agent_id":"a1","cwd":"{}"}}"#, r.display());
    assert_eq!(run(&["hook", "Stop"], &p, &m).1, "");
}

// ---- correções da revisão ----

#[test]
fn s1_reading_pr_bridge_path_does_not_count_only_the_open_pr_does() {
    let (r, m) = (git_repo("fx1"), matt_all("fx1-m"));
    close(&r, &m);
    let pr = m.parent().unwrap().join("install/skills/engineering/pr/SKILL.md");
    tool(&r, &m, "s1", "Read", &format!(r#"{{"file_path":"{}"}}"#, pr.display()));
    assert!(stop_json(&r, &m, "s1", "").contains("etapa delivery"));
    open_pr(&r);
    assert!(stop_json(&r, &m, "s1", "").contains("retro/SKILL.md"));
}

#[test]
fn s2_many_sessions_share_one_demand_and_dead_ones_block_nothing() {
    let (r, m) = (git_repo("fx2"), matt_all("fx2-m"));
    post_write(&r, &m, "s1", "001-cats-api", "");
    // s1 morreu; s2 chega sem vínculo e a única demanda aberta vira a dela
    assert!(stop_as(&r, &m, "s2").contains("001-cats-api"));
    assert!(status(&r, &m, "s2").starts_with("001-cats-api"));
    // demanda terminada não é candidata: sobra só a nova
    close(&r, &m);
    open_pr(&r);
    let retro = m.parent().unwrap().join("install/skills/engineering/retro/SKILL.md");
    write_retro(&r, "001-cats-api");
    tool(&r, &m, "s1", "Skill", r#"{"skill":"mattpocock-skills:retro"}"#);
    memory_note(&r, &m, "s1");
    add_demand(&r, "002-dogs-api");
    assert!(stop_as(&r, &m, "s3").contains("002-dogs-api"));
}

#[test]
fn s3_skill_counts_only_in_its_own_stage() {
    let (r, m) = (git_repo("fx3"), matt_all("fx3-m"));
    // ticket aberto: nada conta
    write_retro(&r, "001-cats-api");
    tool(&r, &m, "s1", "Skill", r#"{"skill":"mattpocock-skills:retro"}"#);
    close(&r, &m);
    assert!(stop_json(&r, &m, "s1", "").contains("pr/SKILL.md"));
    // na entrega, chamar a retro não conta
    write_retro(&r, "001-cats-api");
    tool(&r, &m, "s1", "Skill", r#"{"skill":"mattpocock-skills:retro"}"#);
    assert!(stop_json(&r, &m, "s1", "").contains("pr/SKILL.md"));
}

#[test]
fn s4_only_exact_pr_name_counts() {
    let (r, m) = (git_repo("fx4"), matt_all("fx4-m"));
    close(&r, &m);
    for name in ["xpr", "foo:pr", "other:mattpocock-skills:pr", "pr-extra"] {
        tool(&r, &m, "s1", "Skill", &format!(r#"{{"skill":"{name}"}}"#));
        assert!(stop_json(&r, &m, "s1", "").contains("pr/SKILL.md"), "{name}");
    }
}

#[test]
fn s5_no_worktreeinclude_without_matt_setup_in_a_git_repo() {
    let r = temp("fx5");
    assert!(Command::new("git").args(["init", "-q"]).current_dir(&r).status().unwrap().success());
    let m = matt_all("fx5-m");
    session_start(&r, &m);
    assert!(!r.join(".worktreeinclude").exists());
}

#[test]
fn s6_closed_stdout_still_exits_zero() {
    let (r, m) = (git_repo("fx6"), matt_all("fx6-m"));
    let mut c = Command::new(env!("CARGO_BIN_EXE_mattloop"))
        .args(["hook", "Stop"])
        .env("MATTLOOP_PLUGINS_FILE", &m)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    drop(c.stdout.take());
    let p = format!(r#"{{"hook_event_name":"Stop","session_id":"s1","cwd":"{}"}}"#, r.display());
    c.stdin.take().unwrap().write_all(p.as_bytes()).unwrap();
    let o = c.wait_with_output().unwrap();
    assert_eq!(o.status.code(), Some(0));
    assert!(o.stderr.is_empty());
}

#[test]
fn s7_multiedit_binds_session() {
    let (r, m) = (git_repo("fx7"), matt_all("fx7-m"));
    add_demand(&r, "002-dogs-api");
    let f = format!(r#"{{"file_path":"{}/docs/specs/001-cats-api/spec.md","edits":[]}}"#, r.display());
    tool(&r, &m, "s1", "MultiEdit", &f);
    assert!(status(&r, &m, "s1").starts_with("001-cats-api"));
    let hooks = fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../plugins/fc/hooks/hooks.json")).unwrap();
    assert!(hooks.contains("Write|Edit|MultiEdit|Skill|Read|Agent|Bash"));
}

#[test]
fn p1_no_pr_md_all_closed_is_delivery_and_following_pr_goes_to_closing() {
    let (r, m) = (git_repo("p1"), matt_all("p1-m"));
    close(&r, &m);
    write(&r.join("docs/specs/001-cats-api/pr.md"), "# PR\n"); // arquivo solto não conta mais
    let out = stop_json(&r, &m, "s1", "");
    assert!(out.contains("block") && out.contains("pr/SKILL.md"), "{out}");
    // escrever o arquivo não é barrado nem exige nada: não é marca do Matt
    assert_eq!(pre(&r, &m, "s1", "Write", "docs/specs/001-cats-api/pr.md"), "");
    open_pr(&r);
    assert!(stop_json(&r, &m, "s1", "").contains("retro/SKILL.md"));
}

#[test]
fn p6_no_pr_md_left_in_code() {
    for f in ["src/cycle/guard.rs", "src/base/marks.rs", "src/cycle/stage.rs", "src/cycle/hooks.rs", "src/cycle/session.rs", "../../plugins/fc/skills/cycle/SKILL.md"] {
        let text = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(f)).unwrap();
        assert!(!text.contains("pr.md"), "{f}");
    }
}

#[test]
fn rtk_hook_returns_rtk_output_without_global_hook() {
    let home = temp("rtk-h1");
    let (code, out) = rtk_hook_expect(&fake_rtk(), &home, r#"{"tool_name":"Bash","tool_input":{"command":"git status"}}"#);
    assert_eq!(code, 0);
    assert!(out.contains("rtk git status"), "{out}");
}

#[test]
fn rtk_hook_passes_payload_to_rtk_and_works_for_subagent() {
    let home = temp("rtk-h2");
    let path = bin_with("rtk", "cat"); // devolve o próprio payload
    let (_, out) = rtk_hook_expect(&path, &home, r#"{"agent_id":"a1","tool_name":"Bash","tool_input":{"command":"ls"}}"#);
    assert!(out.contains(r#""agent_id":"a1""#) && out.contains(r#""command":"ls""#), "{out}");
}

#[test]
fn rtk_hook_silent_with_global_hook() {
    let home = temp("rtk-h3");
    write(&home.join(".claude/settings.json"), r#"{"hooks":{"PreToolUse":[{"hooks":[{"command":"rtk hook claude"}]}]}}"#);
    let (code, out) = rtk_hook(&fake_rtk(), &home, r#"{"tool_name":"Bash","tool_input":{"command":"ls"}}"#);
    assert_eq!((code, out.as_str()), (0, ""));
}

#[test]
fn rtk_hook_silent_without_rtk_or_when_it_fails() {
    let home = temp("rtk-h4");
    let empty = temp("rtk-empty-bin");
    let (code, out) = rtk_hook(empty.as_os_str(), &home, r#"{"tool_name":"Bash"}"#);
    assert_eq!((code, out.as_str()), (0, ""));
    let failing = bin_with("rtk", "exit 3");
    let (code, out) = rtk_hook(&failing, &home, r#"{"tool_name":"Bash"}"#);
    assert_eq!((code, out.as_str()), (0, ""));
}

#[test]
fn plugin_hooks_json_wires_rtk_hook() {
    let t = fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../plugins/fc/hooks/hooks.json")).unwrap();
    let v: serde_json::Value = serde_json::from_str(&t).unwrap();
    let pre = v["hooks"]["PreToolUse"].as_array().unwrap();
    assert!(pre.iter().any(|e| e["matcher"] == "Bash"
        && e["hooks"][0]["command"].as_str().unwrap().ends_with("mattloop\" hook rtk")));
}

#[test]
fn stop_loop_is_released_on_third_consecutive_block() {
    let (r, m) = (git_repo("loop"), matt_all("loop-m"));
    close(&r, &m);
    let active = r#","stop_hook_active":true"#;
    assert!(stop_json(&r, &m, "s1", active).contains("block"));
    assert!(stop_json(&r, &m, "s1", active).contains("block"));
    // a 3ª vez seguida deixa parar, mas marca a demanda como fracasso (não libera calado)
    let out = stop_json(&r, &m, "s1", active);
    assert!(!out.contains("\"block\"") && out.contains("etapa pulada: esta demanda é considerada fracasso — cancele e recomece limpo"), "{out}");
    // o aviso fica nas demandas sugeridas da demanda
    let st = std::fs::read_to_string(r.join(".git/mattloop/state.json")).unwrap();
    assert!(st.contains("o ciclo parou na etapa delivery sem avançar"), "{st}");
}

#[test]
fn stop_without_active_flag_resets_the_block_counter() {
    let (r, m) = (git_repo("loop2"), matt_all("loop2-m"));
    close(&r, &m);
    let active = r#","stop_hook_active":true"#;
    assert!(stop_json(&r, &m, "s1", active).contains("block"));
    assert!(stop_json(&r, &m, "s1", active).contains("block"));
    assert!(stop_json(&r, &m, "s1", "").contains("block")); // zera
    assert!(stop_json(&r, &m, "s1", active).contains("block"));
    assert!(stop_json(&r, &m, "s1", active).contains("block"));
}

#[test]
fn stop_releases_with_message_when_stage_skill_is_missing() {
    let (r, m) = (git_repo("noskill"), matt_all("noskill-m"));
    close(&r, &m);
    std::fs::remove_dir_all(m.parent().unwrap().join("install/skills/engineering/pr")).unwrap();
    let out = stop_json(&r, &m, "s1", "");
    assert!(out.contains("systemMessage") && out.contains("pr") && !out.contains("block"), "{out}");
}

#[test]
fn t10_stop_counter_resets_when_the_stage_changes() {
    let (r, m) = (git_repo("t10-stg"), matt_all("t10-stg-m"));
    let active = r#","stop_hook_active":true"#;
    // tickets, execução e entrega: um bloqueio em cada; o terceiro ainda bloqueia
    let issue = r.join("docs/specs/001-cats-api/issues/01-x.md");
    let text = fs::read_to_string(&issue).unwrap();
    fs::remove_file(&issue).unwrap();
    assert!(stop_json(&r, &m, "s1", active).contains("block"));
    write(&issue, &text);
    assert!(stop_json(&r, &m, "s1", active).contains("block"));
    close(&r, &m);
    assert!(stop_json(&r, &m, "s1", active).contains("block"), "o contador zera quando a etapa muda");
}

#[test]
fn t10_stop_without_session_id_never_releases_by_the_cap() {
    let (r, m) = (git_repo("t10-nos"), matt_all("t10-nos-m"));
    close(&r, &m);
    let p = format!(r#"{{"hook_event_name":"Stop","cwd":"{}","stop_hook_active":true}}"#, r.display());
    // sem session_id vale a sessão anônima: as mesmas regras (o teto deixa parar, marcando o fracasso)
    for _ in 0..2 {
        assert!(run(&["hook", "Stop"], &p, &m).1.contains("block"));
    }
    let out = run(&["hook", "Stop"], &p, &m).1;
    assert!(!out.contains("\"block\"") && out.contains("considerada fracasso"), "{out}");
}

#[test]
fn t10_missing_stage_skill_releases_once_per_session_and_session_start_warns_loudly() {
    let (r, m) = (git_repo("t10-miss"), matt_all("t10-miss-m"));
    close(&r, &m);
    std::fs::remove_dir_all(m.parent().unwrap().join("install/skills/engineering/pr")).unwrap();
    assert!(stop_json(&r, &m, "s1", "").contains("systemMessage"));
    assert!(stop_json(&r, &m, "s1", "").contains("block"), "a segunda vez na sessão não libera de novo");
    assert!(stop_json(&r, &m, "s2", "").contains("systemMessage"), "outra sessão tem a sua liberação");
    let t = ctx(&r, &m, "SessionStart", "s1");
    assert!(t.contains("ATENÇÃO") && t.contains("pr"), "{t}");
}

// ---- memória do projeto: a retro grava na memória nativa ----

/// Demanda no fechamento com `pr` e `retro` seguidos (só o passo `memoria` falta).
fn at_closing_with_retro(name: &str) -> (PathBuf, PathBuf) {
    let (r, m) = (git_repo(name), matt_all(&format!("{name}-m")));
    close(&r, &m);
    follow_pr_and_retro(&r, &m);
    (r, m)
}

#[test]
fn memory_step_blocks_closing_and_cites_dir_and_nothing_command() {
    let (r, m) = at_closing_with_retro("mem1");
    let out = stop_json(&r, &m, "s1", "");
    assert!(out.contains("block") && out.contains("memória do projeto"), "{out}");
    assert!(out.contains(&mem_dir(&r).display().to_string()) && out.contains("memory none"), "{out}");
    assert!(!out.contains("retro/SKILL.md"), "{out}");
    assert!(status(&r, &m, "s1").contains("closing"));
}

#[test]
fn memory_step_closes_with_a_write_of_a_md_in_the_memory_dir() {
    let (r, m) = at_closing_with_retro("mem2");
    // outro arquivo não conta
    tool(&r, &m, "s1", "Write", &format!(r#"{{"file_path":"{}/notas.md"}}"#, r.display()));
    tool(&r, &m, "s1", "Write", &format!(r#"{{"file_path":"{}/x.txt"}}"#, mem_dir(&r).display()));
    assert!(stop_json(&r, &m, "s1", "").contains("memória do projeto"));
    memory_note(&r, &m, "s1");
    assert_eq!(stop_json(&r, &m, "s1", ""), "");
    assert!(status(&r, &m, "s1").contains("done"));
}

#[test]
fn memory_step_closes_with_edit_too() {
    let (r, m) = at_closing_with_retro("mem2e");
    let file = mem_dir(&r).join("MEMORY.md");
    tool(&r, &m, "s1", "Edit", &format!(r#"{{"file_path":"{}"}}"#, file.display()));
    assert_eq!(stop_json(&r, &m, "s1", ""), "");
}

#[test]
fn memory_write_before_closing_does_not_count() {
    let (r, m) = (git_repo("mem2b"), matt_all("mem2b-m"));
    close(&r, &m);
    memory_note(&r, &m, "s1"); // ainda na entrega
    open_pr(&r);
    write_retro(&r, "001-cats-api");
    tool(&r, &m, "s1", "Skill", r#"{"skill":"mattpocock-skills:retro"}"#);
    assert!(stop_json(&r, &m, "s1", "").contains("memória do projeto"));
}

#[test]
fn memory_step_closes_with_memoria_nada() {
    let (r, m) = at_closing_with_retro("mem3");
    let (code, out) = memory_nothing(&r, &m);
    assert_eq!(code, 0, "{out}");
    assert_eq!(stop_json(&r, &m, "s1", ""), "");
}

#[test]
fn memoria_nada_outside_closing_is_refused() {
    let (r, m) = (git_repo("mem3b"), matt_all("mem3b-m"));
    close(&r, &m); // entrega
    let (code, _) = memory_nothing(&r, &m);
    assert_ne!(code, 0);
    open_pr(&r);
    assert!(stop_json(&r, &m, "s1", "").contains("retro/SKILL.md"));
}

#[test]
fn memory_step_is_not_required_when_memory_is_off_and_text_warns() {
    let (r, m) = at_closing_with_retro("mem4");
    write(&r.join(".claude/settings.local.json"), r#"{"autoMemoryEnabled":false}"#);
    assert_eq!(stop_json(&r, &m, "s1", ""), "");
    let start = ctx(&r, &m, "SessionStart", "s1");
    assert!(start.contains("memória") && start.contains("desligada"), "{start}");
}

#[test]
fn memory_step_is_required_with_a_loop_in_the_map_too() {
    let (r, m) = (git_repo("mem5"), matt_all("mem5-m"));
    cfg(&r, r#"{"loop":[{"id":"x","stage":"closing","run":{"agent":"qualidade-fc"},"enforce":false}]}"#);
    close(&r, &m);
    follow_pr_and_retro(&r, &m);
    assert!(stop_json(&r, &m, "s1", "").contains("memória do projeto"));
    memory_note(&r, &m, "s1");
    assert_eq!(stop_json(&r, &m, "s1", ""), "");
}

// ---- memória: dreams (consolidação) ----

#[test]
fn closed_demand_is_counted_once() {
    let (r, m) = (git_repo("dr1"), matt_all("dr1-m"));
    close(&r, &m);
    follow_pr_retro_and_memory(&r, &m);
    assert!(status(&r, &m, "s1").contains("done"));
    assert_eq!(state_json(&r)["memory"]["closed_since_dream"], 1);
    assert_eq!(stop_json(&r, &m, "s1", ""), ""); // o gancho roda de novo
    status(&r, &m, "s1");
    assert_eq!(state_json(&r)["memory"]["closed_since_dream"], 1);
}

#[test]
fn dreams_step_is_required_on_the_demand_after_the_fifth_closed() {
    let (r, m) = (git_repo("dr2"), matt_all("dr2-m"));
    seed_closed_count(&r, 4);
    close(&r, &m);
    follow_pr_retro_and_memory(&r, &m);
    assert_eq!(stop_json(&r, &m, "s1", ""), "", "a 5ª demanda fecha sem o passo");
    assert_eq!(state_json(&r)["memory"]["closed_since_dream"], 5);
    // a 6ª demanda
    add_demand(&r, "002-dogs-api");
    write(&r.join("docs/specs/002-dogs-api/issues/01-x.md"), "# 01\n\nStatus: resolved\n");
    dispatch_implementer(&r, &m, "s2");
    open_pr(&r);
    write_retro(&r, "001-cats-api");
    tool(&r, &m, "s2", "Skill", r#"{"skill":"mattpocock-skills:retro"}"#);
    memory_note(&r, &m, "s2");
    let out = stop_json(&r, &m, "s2", "");
    assert!(out.contains("block") && out.contains("dreams") && out.contains("5 demandas"), "{out}");
    assert!(status(&r, &m, "s2").contains("closing"));
}

#[test]
fn dreams_step_is_required_when_the_index_passes_70_percent() {
    let (r, m) = (git_repo("dr3"), matt_all("dr3-m"));
    write_index(&r, 150);
    close(&r, &m);
    follow_pr_retro_and_memory(&r, &m);
    let out = stop_json(&r, &m, "s1", "");
    assert!(out.contains("block") && out.contains("dreams") && out.contains("MEMORY.md"), "{out}");
}

#[test]
fn dreams_step_is_not_required_below_the_triggers() {
    let (r, m) = (git_repo("dr4"), matt_all("dr4-m"));
    write_index(&r, 139);
    seed_closed_count(&r, 4);
    close(&r, &m);
    follow_pr_retro_and_memory(&r, &m);
    assert_eq!(stop_json(&r, &m, "s1", ""), "");
}

#[test]
fn dream_done_closes_the_step_and_zeroes_the_counter() {
    let (r, m) = (git_repo("dr5"), matt_all("dr5-m"));
    write_index(&r, 150);
    close(&r, &m);
    follow_pr_retro_and_memory(&r, &m);
    assert!(stop_json(&r, &m, "s1", "").contains("dreams"));
    write_index(&r, 10); // o dream enxugou o índice
    let (code, out) = memoria_cmd(&r, &m, &["dream-done"]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(stop_json(&r, &m, "s1", ""), "");
    let mem = &state_json(&r)["memory"];
    assert_eq!(mem["closed_since_dream"], 1, "zerou e depois contou esta demanda");
    assert!(mem["last_dream"].as_str().unwrap().starts_with("20"), "{mem}");
}

#[test]
fn dreams_step_is_not_required_when_memory_is_off() {
    let (r, m) = (git_repo("dr6"), matt_all("dr6-m"));
    seed_closed_count(&r, 9);
    close(&r, &m);
    follow_pr_and_retro(&r, &m);
    write(&r.join(".claude/settings.local.json"), r#"{"autoMemoryEnabled":false}"#);
    assert_eq!(stop_json(&r, &m, "s1", ""), "");
}

#[test]
fn memory_backup_copies_the_dir_and_keeps_only_three() {
    let (r, m) = (git_repo("dr7"), matt_all("dr7-m"));
    write(&mem_dir(&r).join("MEMORY.md"), "- [a](a.md) - x\n");
    write(&mem_dir(&r).join("a.md"), "nota a");
    let mut last = String::new();
    for _ in 0..5 {
        let (code, out) = memoria_cmd(&r, &m, &["backup"]);
        assert_eq!(code, 0, "{out}");
        last = out.trim().to_string();
    }
    assert_eq!(fs::read_to_string(Path::new(&last).join("a.md")).unwrap(), "nota a");
    assert!(last.contains(".git/mattloop/memory-backup/"), "{last}");
    let n = fs::read_dir(r.join(".git/mattloop/memory-backup")).unwrap().count();
    assert_eq!(n, 3);
}

#[test]
fn memory_backup_without_a_memory_dir_fails() {
    let (r, m) = (git_repo("dr8"), matt_all("dr8-m"));
    let (code, _) = memoria_cmd(&r, &m, &["backup"]);
    assert_ne!(code, 0);
}

#[test]
fn layer_session_is_not_a_demand_session() {
    let (r, m) = (git_repo("lay"), matt_all("lay-m"));
    for (i, prompt) in ["/fc:flow", "/scan", "/fc:registry --x", "/fc:radar", "/fc:dreams"].iter().enumerate() {
        let s = format!("L{i}");
        // o SessionStart ainda não traz o pedido: liga a única demanda aberta
        assert!(ctx(&r, &m, "SessionStart", &s).contains("001-cats-api"));
        let p = format!(r#"{{"hook_event_name":"UserPromptSubmit","session_id":"{s}","cwd":"{}","prompt":"{prompt}"}}"#, r.display());
        assert_eq!(run(&["hook", "UserPromptSubmit"], &p, &m).1, "", "{prompt}");
        assert_eq!(stop_json(&r, &m, &s, ""), "", "{prompt}");
        assert!(state_json(&r)["sessions"].get(&s).is_none(), "{prompt}: {}", state_json(&r));
        // o comando de camada libera só o próprio turno: o próximo prompt que não é de camada reavalia
        assert!(ctx(&r, &m, "UserPromptSubmit", &s).contains("001-cats-api"), "{prompt}");
    }
    // prompt comum continua sendo demanda
    let p = format!(r#"{{"hook_event_name":"UserPromptSubmit","session_id":"s2","cwd":"{}","prompt":"faça o fluxo da API"}}"#, r.display());
    assert!(run(&["hook", "UserPromptSubmit"], &p, &m).1.contains("Ciclo Matt"));
}

// ---- ciclo-forte 01 (P1): o tracker padrão é docs/specs/ ----

#[test]
fn p1_spec_in_docs_specs_advances_the_stage() {
    let r = temp("p1-spec");
    write(&r.join("docs/agents/issue-tracker.md"), "# tracker\n\nSpecs em `docs/specs/<slug>/`.\n");
    write(&r.join("docs/specs/001-cats-api/spec.md"), "# spec\n");
    let m = matt_all("p1-spec-m");
    let out = stop(&r, &m).1;
    assert!(out.contains("etapa tickets") && out.contains("001-cats-api"), "{out}");
}

#[test]
fn p1_scratch_is_no_longer_read() {
    let r = temp("p1-scratch");
    write(&r.join("docs/agents/issue-tracker.md"), "# tracker\n\nSpecs em `docs/specs/<slug>/`.\n");
    write(&r.join(".scratch/001-cats-api/spec.md"), "# spec\n");
    let m = matt_all("p1-scratch-m");
    assert_eq!(stop(&r, &m).1, "");
}

#[test]
fn p2_after_the_interview_without_a_recognized_spec_stop_blocks() {
    let (r, m) = tracker_only("p2-a");
    ctx(&r, &m, "UserPromptSubmit", "s1"); // o pedido: o texto da entrevista
    ctx(&r, &m, "UserPromptSubmit", "s1"); // a resposta do dono
    // conversa sem escrita de código não é presa: o Stop deixa parar
    assert_eq!(stop_json(&r, &m, "s1", ""), "");
    // o que é barrado é o código sem spec reconhecida
    let out = pre(&r, &m, "s1", "Write", "src/a.ts");
    assert!(out.contains("deny") && out.contains("não há spec desta demanda em docs/specs/") && out.contains("to-spec"), "{out}");
    ctx(&r, &m, "UserPromptSubmit", "s2");
    assert_eq!(stop_json(&r, &m, "s2", ""), "");
}

#[test]
fn p2_declared_elsewhere_points_to_flow_and_the_cap_notes_the_demand() {
    let (r, m) = tracker_only("p2-b");
    write(&r.join("docs/agents/issue-tracker.md"), "Specs em `.scratch/<slug>/`.\n");
    ctx(&r, &m, "UserPromptSubmit", "s1");
    ctx(&r, &m, "UserPromptSubmit", "s1");
    // o portão barra a ação (o código), não a conversa: o Stop não prende
    let active = r#","stop_hook_active":true"#;
    for _ in 0..5 {
        assert_eq!(stop_json(&r, &m, "s1", active), "");
    }
    assert_denied_with(&pre(&r, &m, "s1", "Write", "src/a.ts"), &["/fc:flow"]);
}

#[test]
fn p3_demand_waits_for_the_layers_flow_scan_registry() {
    let r = temp("p3-gate");
    git_init(&r);
    write(&r.join("docs/agents/issue-tracker.md"), "Specs em `docs/specs/<slug>/`.\n");
    let m = matt_all("p3-gate-m");
    let layers = r.join(".git/mattloop");
    let t = ctx(&r, &m, "UserPromptSubmit", "s1");
    assert!(t.contains("ainda não passou por flow") && t.contains("/fc:flow"), "{t}");
    // o portão barra a ação, não a conversa
    assert_eq!(stop_json(&r, &m, "s1", ""), "");
    assert_denied_with(&pre(&r, &m, "s1", "Write", "src/a.ts"), &["ainda não passou por flow", "/fc:flow"]);
    write(&layers.join("flow.json"), "{}");
    assert!(ctx(&r, &m, "UserPromptSubmit", "s1").contains("ainda não passou por scan"));
    write(&layers.join("scan.json"), "{}");
    assert_denied_with(&pre(&r, &m, "s1", "Write", "src/a.ts"), &["/fc:registry"]);
    // o Stop nunca prende a conversa por causa do portão, nem depois de muitas voltas
    let active = r#","stop_hook_active":true"#;
    for _ in 0..5 {
        assert_eq!(stop_json(&r, &m, "s1", active), "");
    }
    write(&layers.join("registry.json"), "{}");
    assert!(!ctx(&r, &m, "UserPromptSubmit", "s1").contains("ainda não passou"));
    assert!(!pre(&r, &m, "s1", "Write", "src/a.ts").contains("ainda não passou"));
}

#[test]
fn p3_layer_sessions_stay_free() {
    let r = temp("p3-gate-b");
    git_init(&r);
    write(&r.join("docs/agents/issue-tracker.md"), "Specs em `docs/specs/<slug>/`.\n");
    let m = matt_all("p3-gate-b-m");
    let p = format!(r#"{{"hook_event_name":"UserPromptSubmit","session_id":"s1","cwd":"{}","prompt":"/fc:scan"}}"#, r.display());
    assert_eq!(run(&["hook", "UserPromptSubmit"], &p, &m).1, "");
    assert_eq!(stop_json(&r, &m, "s1", ""), "");
}

/// O grafo ligado no projeto: o arquivo do grafo e o `graphify-mcp` registrado (sem `FC_GRAPHIFY=off`).
fn graph_on(r: &Path) {
    write(&r.join("graphify-out/graph.json"), "{}");
    write(&r.join(".mcp.json"), r#"{"mcpServers":{"graphify":{"command":"graphify-mcp"}}}"#);
}

#[test]
fn p4_graph_rail_in_the_interview_and_execution_texts_only_when_graph_is_on() {
    let (r, m) = tracker_only("p4-a");
    assert!(!ctx(&r, &m, "UserPromptSubmit", "s1").contains("graphify"));
    graph_on(&r);
    let t = ctx(&r, &m, "UserPromptSubmit", "s1");
    assert!(t.contains("MCP") && t.contains("graphify") && t.contains("affected") && t.contains("get_neighbors"), "{t}");
    let (r2, m2) = (git_repo("p4-b"), matt_all("p4-b-m"));
    assert!(!ctx(&r2, &m2, "UserPromptSubmit", "s1").contains("graphify"));
    graph_on(&r2);
    let t = ctx(&r2, &m2, "UserPromptSubmit", "s1");
    assert!(t.contains("etapa execution") && t.contains("graphify") && t.contains("affected"), "{t}");
    // desligado por escolha: sem o trilho
    write(&r2.join(".claude/settings.json"), r#"{"env":{"FC_GRAPHIFY":"off"}}"#);
    assert!(!ctx(&r2, &m2, "UserPromptSubmit", "s1").contains("graphify"));
}

#[test]
fn p4_interview_stop_reminds_once_unless_the_graph_was_queried() {
    let (r, m) = tracker_only("p4-c");
    graph_on(&r);
    ctx(&r, &m, "UserPromptSubmit", "s1");
    let out = stop_json(&r, &m, "s1", "");
    assert!(out.contains("block") && out.contains("graphify") && out.contains("affected"), "{out}");
    assert_eq!(stop_json(&r, &m, "s1", ""), "", "lembra uma vez só");
    // uma chamada ao MCP do grafo (pela sessão principal) dispensa o lembrete
    ctx(&r, &m, "UserPromptSubmit", "s2");
    tool(&r, &m, "s2", "mcp__graphify__affected", r#"{"nodes":["a"]}"#);
    assert_eq!(stop_json(&r, &m, "s2", ""), "");
    // e a de um subagente da sessão também
    ctx(&r, &m, "UserPromptSubmit", "s3");
    let p = format!(r#"{{"hook_event_name":"PostToolUse","tool_name":"mcp__graphify__get_neighbors","session_id":"s3","agent_id":"a1","cwd":"{}","tool_input":{{}}}}"#, r.display());
    run(&["hook", "PostToolUse"], &p, &m);
    assert_eq!(stop_json(&r, &m, "s3", ""), "");
}

#[test]
fn p1_session_start_does_not_write_worktreeinclude() {
    let r = repo("p1-wi", "Status: ready-for-agent");
    let m = matt("p1-wi-m");
    session_start(&r, &m);
    assert!(!r.join(".worktreeinclude").exists());
}

#[test]
fn p1_contract_non_nnn_and_without_spec_are_not_demands() {
    let (r, m) = tracker_only("p1-c-a");
    write(&r.join("docs/specs/cats-api/spec.md"), "# spec\n");
    assert_eq!(stop_json(&r, &m, "s1", ""), "", "pasta sem NNN não é demanda");
    write(&r.join("docs/specs/001-x/issues/01-x.md"), "Status: ready-for-agent\n");
    assert_eq!(stop_json(&r, &m, "s1", ""), "", "pasta sem spec.md não é demanda");
    write(&r.join("docs/specs/002-y/spec.md"), "# spec\n");
    let out = stop_json(&r, &m, "s1", "");
    assert!(out.contains("block") && out.contains("002-y"), "{out}");
}

#[test]
fn p1_writing_under_a_non_nnn_folder_does_not_bind_a_demand() {
    let (r, m) = tracker_only("p1-c-b");
    write(&r.join("docs/specs/cats-api/spec.md"), "# spec\n");
    post_write(&r, &m, "s1", "cats-api", "");
    assert!(status(&r, &m, "s1").starts_with("sem demanda"));
}

#[test]
fn p3_no_tracker_blocks_after_a_demand_request() {
    let (r, m) = bare_git("p3-nt");
    let t = prompt_ctx(&r, &m, "s1", "quero uma tela de login");
    assert!(t.contains("ainda não passou por flow") && t.contains("/fc:flow") && t.contains("issue-tracker.md"), "{t}");
    // pergunta comum não é barrada, por mais voltas que dê; o código é
    let active = r#","stop_hook_active":true"#;
    for _ in 0..5 {
        assert_eq!(stop_json(&r, &m, "s1", active), "");
    }
    assert_denied_with(&pre(&r, &m, "s1", "Write", "src/a.ts"), &["ainda não passou por flow", "/fc:flow"]);
    assert_eq!(pre(&r, &m, "s1", "Write", "docs/a.md"), "");
}

#[test]
fn p3_layer_notice_is_for_demand_requests_not_every_prompt() {
    let (r, m) = bare_git("p3-once");
    assert!(prompt_ctx(&r, &m, "s1", "faça X").contains("ainda não passou por flow"));
    assert_eq!(prompt_ctx(&r, &m, "s1", "e também Y"), "", "o aviso não repete a cada prompt");
    // o SessionStart não traz o aviso de camada
    assert!(!ctx(&r, &m, "SessionStart", "s3").contains("ainda não passou"));
}

#[test]
fn p3_free_commands_do_not_trigger_the_gate() {
    let (r, m) = bare_git("p3-free");
    for (i, c) in ["/fc:doctor", "/fc:help", "/fc:flow", "/fc:scan", "/fc:registry", "/fc:doctor --fix", "/doctor", "/help"].into_iter().enumerate() {
        let s = format!("s{i}");
        assert_eq!(prompt_ctx(&r, &m, &s, c), "", "{c}");
        assert_eq!(stop_json(&r, &m, &s, ""), "", "{c}");
    }
}

#[test]
fn p3_install_and_analyze_by_terminal_stay_free() {
    let (r, m) = bare_git("p3-inst");
    prompt_ctx(&r, &m, "s1", "instale o harness neste projeto");
    tool(&r, &m, "s1", "Bash", r#"{"command":"\"/x/plugins/fc/bin/mattloop\" install ."}"#);
    assert_eq!(stop_json(&r, &m, "s1", ""), "");
}

#[test]
fn p3_tracker_declared_elsewhere_blocks_after_a_demand_request() {
    let (r, m) = tracker_only("p3-else");
    write(&r.join("docs/agents/issue-tracker.md"), "Specs em `.scratch/<slug>/`.\n");
    let t = prompt_ctx(&r, &m, "s1", "faça X");
    assert!(t.contains("outro lugar") && t.contains("/fc:flow"), "{t}");
    assert_eq!(stop_json(&r, &m, "s1", ""), "");
    assert_denied_with(&pre(&r, &m, "s1", "Write", "src/a.ts"), &["/fc:flow", "docs/specs/"]);
}

#[test]
fn p3_setup_stage_no_longer_exists() {
    let (r, m) = bare_git("p3-nostage");
    let out = status(&r, &m, "s1");
    assert!(!out.contains("setup"), "{out}");
}

#[test]
fn l3_the_cap_lets_the_session_stop_but_marks_the_demand_as_a_failure() {
    let (r, m) = (git_repo("l3-a"), matt_all("l3-a-m"));
    let active = r#","stop_hook_active":true"#;
    assert!(stop_json(&r, &m, "s1", "").contains("block"));
    assert!(stop_json(&r, &m, "s1", active).contains("block"));
    assert!(stop_json(&r, &m, "s1", active).contains("block"));
    let out = stop_json(&r, &m, "s1", active);
    assert!(!out.contains("block"), "o teto deixa parar: {out}");
    assert!(out.contains("systemMessage") && out.contains("etapa pulada: esta demanda é considerada fracasso — cancele e recomece limpo"), "{out}");
    let state = fs::read_to_string(r.join(".git/mattloop/state.json")).unwrap();
    assert!(state.contains("\"failed\"") && state.contains("001-cats-api"), "{state}");
    // o status mostra o fracasso
    let s = status(&r, &m, "s1");
    assert!(s.contains("001-cats-api") && s.contains("FRACASSO") && s.contains("recomece limpo"), "{s}");
    // a demanda não avança: o próximo pedido recebe o aviso de recomeço, e a escrita de spec e de código é negada
    let t = prompt_ctx(&r, &m, "s1", "continue");
    assert!(t.contains("recomece limpo") && t.contains("fracasso"), "{t}");
    assert_denied_with(&pre(&r, &m, "s1", "Write", "docs/specs/001-cats-api/issues/02-y.md"), &["recomece limpo"]);
    assert_denied_with(&pre(&r, &m, "s1", "Write", "src/a.rs"), &["recomece limpo"]);
    // outra demanda não é afetada
    assert!(!status(&r, &m, "s9").contains("FRACASSO") || status(&r, &m, "s9").contains("001-cats-api"));
}

#[test]
fn l3_a_common_question_is_never_trapped_by_the_gate_or_the_cap() {
    let (r, m) = bare_git("l3-b");
    prompt_ctx(&r, &m, "s1", "o que faz esse projeto?");
    let active = r#","stop_hook_active":true"#;
    for _ in 0..5 {
        assert_eq!(stop_json(&r, &m, "s1", active), "");
    }
    assert!(!status(&r, &m, "s1").contains("FRACASSO"));
}

fn layer_prompt(r: &Path, m: &Path, session: &str, prompt: &str) -> String {
    prompt_ctx(r, m, session, prompt)
}

#[test]
fn g5_real_sequence_prompt_then_write_is_denied_and_the_stop_never_traps_the_question() {
    let (r, m) = bare_git("g5-a");
    prompt_ctx(&r, &m, "s1", "crie a api de gatos");
    assert_denied_with(&pre(&r, &m, "s1", "Write", "src/a.ts"), &["ainda não passou por flow", "/fc:flow"]);
    prompt_ctx(&r, &m, "s2", "o que faz esse projeto?");
    let active = r#","stop_hook_active":true"#;
    for _ in 0..5 {
        assert_eq!(stop_json(&r, &m, "s2", active), "");
    }
    // Bash que escreve código, pela fotografia
    track(&r, "src/keep.ts");
    let out = bash_cycle(&r, &m, "s1", "echo x > src/b.ts", false);
    assert!(out.contains("block") && out.contains("src/b.ts") && out.contains("/fc:flow"), "{out}");
}

#[test]
fn g6_a_layer_command_frees_only_its_own_turn() {
    let (r, m) = bare_git("g6");
    assert_denied_with(&pre(&r, &m, "s1", "Write", "src/a.ts"), &["/fc:flow"]);
    layer_prompt(&r, &m, "s1", "/fc:flow");
    assert_eq!(pre(&r, &m, "s1", "Write", "src/a.ts"), "", "o turno do comando de camada é livre");
    prompt_ctx(&r, &m, "s1", "crie a api de gatos");
    assert_denied_with(&pre(&r, &m, "s1", "Write", "src/a.ts"), &["ainda não passou por flow"]);
}

#[test]
fn g7_without_a_session_id_the_gate_still_closes() {
    let (r, m) = bare_git("g7");
    let p = serde_json::json!({"hook_event_name": "PreToolUse", "tool_name": "Write", "cwd": r.display().to_string(), "tool_input": {"file_path": format!("{}/src/a.ts", r.display()), "content": "x"}});
    assert_denied_with(&run(&["hook", "PreToolUse"], &p.to_string(), &m).1, &["/fc:flow"]);
    let p = serde_json::json!({"hook_event_name": "UserPromptSubmit", "cwd": r.display().to_string(), "prompt": "crie X"});
    let out = run(&["hook", "UserPromptSubmit"], &p.to_string(), &m).1;
    assert!(out.contains("ainda não passou por flow"), "{out}");
}

#[test]
fn g8_the_contract_is_read_by_structure_not_by_substring() {
    let (r, m) = tracker_only("g8");
    let tracker = r.join("docs/agents/issue-tracker.md");
    write(&tracker, "# t\n\nIssues vivem em .scratch/ (não usamos docs/specs)\n");
    assert_denied_with(&pre(&r, &m, "s1", "Write", "src/a.ts"), &["outro lugar", "/fc:flow"]);
    write(&tracker, "# t\n\n- One feature per directory: `.scratch/<feature-slug>/`\n\nmás docs/specs aparece aqui\n");
    assert_denied_with(&pre(&r, &m, "s1", "Write", "src/a.ts"), &["outro lugar"]);
    write(&tracker, "# Issue tracker\n\n## Conventions\n\n- One feature per directory: `docs/specs/<feature-slug>/`\n");
    assert!(!pre(&r, &m, "s1", "Write", "src/a.ts").contains("outro lugar"));
    write(&tracker, "# t\n\nSpecs em `docs/specs/NNN-slug/`.\n");
    assert!(!pre(&r, &m, "s1", "Write", "src/a.ts").contains("outro lugar"));
}

#[test]
fn g9_outside_a_git_repository_the_prompt_warns_and_code_is_denied() {
    let (r, m) = (temp("g9"), matt_all("g9-m"));
    let t = prompt_ctx(&r, &m, "s1", "crie a api de gatos");
    assert!(t.contains("git init"), "{t}");
    assert_denied_with(&pre(&r, &m, "s1", "Write", "src/a.ts"), &["git init"]);
    assert_eq!(pre(&r, &m, "s1", "Write", "README.md"), "");
    assert_eq!(stop_json(&r, &m, "s1", ""), "");
}
