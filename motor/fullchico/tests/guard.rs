mod common;
use common::reg::pre_bash;
use common::*;

#[test]
fn g1_spec_write_needs_no_skill_reading() {
    let (r, m) = (temp("g1"), matt_all("g1-m"));
    assert!(Command::new("git").args(["init", "-q"]).current_dir(&r).status().unwrap().success());
    write(&r.join("docs/agents/issue-tracker.md"), "# t\n");
    assert_eq!(pre(&r, &m, "s1", "Write", "docs/specs/003-novo/spec.md"), "");
    assert_eq!(pre(&r, &m, "s2", "Edit", "docs/specs/003-novo/spec.md"), "");
    assert_eq!(pre(&r, &m, "s2", "Write", "docs/a.md"), "");
}

#[test]
fn g2_first_ticket_after_the_spec_and_status_edit_are_allowed() {
    let (r, m) = (temp("g2"), matt_all("g2-m"));
    assert!(Command::new("git").args(["init", "-q"]).current_dir(&r).status().unwrap().success());
    write(&r.join("docs/agents/issue-tracker.md"), "# t\n");
    write(&r.join("docs/specs/001-cats-api/spec.md"), "# spec\n");
    assert_eq!(pre(&r, &m, "s1", "Write", "docs/specs/001-cats-api/issues/01-x.md"), "");
    write(&r.join("docs/specs/001-cats-api/issues/01-x.md"), "Status: ready-for-agent\n");
    assert_eq!(pre(&r, &m, "s2", "Edit", "docs/specs/001-cats-api/issues/01-x.md"), "");
}

#[test]
fn g5_subagent_events_are_not_barred() {
    let (r, m) = (temp("g5"), matt_all("g5-m"));
    write(&r.join("docs/agents/issue-tracker.md"), "# t\n");
    assert_eq!(pre_as(&r, &m, "s1", "Write", "docs/specs/003-novo/spec.md", true), "");
}

#[test]
fn g6_unbound_session_spec_write_binds() {
    let (r, m) = (git_repo("g6"), matt_all("g6-m"));
    add_demand(&r, "002-dogs-api"); // duas demandas: a sessão não está ligada
    assert_eq!(pre(&r, &m, "s1", "Write", "docs/specs/002-dogs-api/spec.md"), "");
    post_write(&r, &m, "s1", "002-dogs-api", "");
    assert!(status(&r, &m, "s1").starts_with("002-dogs-api"));
}

#[test]
fn g7_hooks_json_has_pretooluse() {
    let hooks = fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../plugins/fullchico/hooks/hooks.json")).unwrap();
    let v: serde_json::Value = serde_json::from_str(&hooks).unwrap();
    let pre = &v["hooks"]["PreToolUse"][0];
    assert_eq!(pre["matcher"], "Write|Edit|MultiEdit|NotebookEdit|Bash|AskUserQuestion");
    let post = &v["hooks"]["PostToolUse"][0];
    assert!(post["matcher"].as_str().unwrap().split('|').any(|t| t == "Bash"));
    assert!(pre["hooks"][0]["command"].as_str().unwrap().ends_with("hook PreToolUse"));
    assert_eq!(pre["hooks"][0]["timeout"], 10);
}

#[test]
fn o1_tickets_before_spec_denied() {
    let (r, m) = tracker_only("o1");
    assert_denied_with(
        &pre(&r, &m, "s1", "Write", "docs/specs/003-novo/issues/01-x.md"),
        &["a spec vem antes dos tickets", "to-spec"],
    );
    write(&r.join("docs/specs/003-novo/spec.md"), "# spec\n");
    assert_eq!(pre(&r, &m, "s1", "Write", "docs/specs/003-novo/issues/01-x.md"), "");
}

#[test]
fn o3_code_denied_in_interview_and_tickets_stages() {
    let (r, m) = tracker_only("o3");
    write(&r.join("docs/specs/003-novo/spec.md"), "# spec\n");
    assert_denied_with(&pre(&r, &m, "s2", "Edit", "src/a.rs"), &["código só depois da spec e dos tickets"]);
    assert_denied_with(&pre(&r, &m, "s2", "MultiEdit", "app/b.ts"), &["código só depois da spec e dos tickets"]);
}

#[test]
fn o4_code_denied_in_execution_stage() {
    let (r, m) = (git_repo("o4"), matt_all("o4-m"));
    assert_denied_with(
        &pre(&r, &m, "s1", "Write", "src/a.rs"),
        &["o código é dos implementadores, cada um no seu worktree, pelo implement-spec"],
    );
}

#[test]
fn o5_allowed_exceptions_in_execution() {
    let (r, m) = (git_repo("o5"), matt_all("o5-m"));
    for f in [
        "GLOSSARY.md",
        "GLOSSARY-MAP.md",
        "CLAUDE.md",
        "AGENTS.md",
        "README.md",
        ".gitignore",
        ".worktreeinclude",
        "docs/adr/0001-x.md",
        "docs/specs/001-cats-api/issues/01-x.md", // Status de ticket existente
        "docs/specs/001-cats-api/notes.md",
    ] {
        assert_eq!(pre(&r, &m, "s1", "Edit", f), "", "{f}");
    }
}

#[test]
fn o5b_project_config_is_not_code_but_worktrees_are() {
    // o que as camadas gravam (settings, mapa da fábrica, agentes) é configuração, não código de demanda
    let (r, m) = (git_repo("o5b"), matt_all("o5b-m"));
    for f in [".claude/settings.json", ".claude/fullchico-map.json", ".claude/agents/revisor.md", ".mcp.json"] {
        assert_eq!(pre(&r, &m, "s1", "Write", f), "", "{f}");
    }
    assert_denied_with(&pre(&r, &m, "s1", "Write", ".claude/worktrees/agent-x/src/a.rs"), &["implementadores"]);
}

#[test]
fn o6_subagent_writes_code_freely() {
    let (r, m) = (git_repo("o6"), matt_all("o6-m"));
    assert_eq!(pre_as(&r, &m, "s1", "Write", "src/a.rs", true), "");
}

#[test]
fn o7_project_without_matt_setup_and_paths_outside_root_pass() {
    let (r, m) = (temp("o7"), matt_all("o7-m"));
    // fora de um repositório Git o portão falha fechado: código não se escreve
    assert_denied_with(&pre(&r, &m, "s1", "Write", "src/a.rs"), &["git init"]);
    let (r2, m2) = (git_repo("o7b"), matt_all("o7b-m"));
    let outside = temp("o7-out").join("x.rs");
    assert_eq!(pre(&r2, &m2, "s1", "Write", outside.to_str().unwrap()), "");
    // sem o Matt o guard fecha (antes ficava em silêncio): dentro da raiz nega e manda rodar o doctor; fora da raiz segue livre
    let none = no_matt("o7-none");
    assert_denied_with(&pre(&r2, &none, "s1", "Write", "src/a.rs"), &["o Matt (mattpocock-skills) não está instalado", "fullchico doctor"]);
    assert_eq!(pre(&r2, &none, "s1", "Write", outside.to_str().unwrap()), "");
}

#[test]
fn o8_main_session_code_is_denied_in_delivery_and_closing_too() {
    let (r, m) = (git_repo("o8"), matt_all("o8-m"));
    close(&r, &m);
    assert_denied_with(&pre(&r, &m, "s1", "Write", "src/a.rs"), &["src/a.rs", "pelo implement-spec"]);
    follow_pr_and_retro(&r, &m);
    assert_denied_with(&pre(&r, &m, "s1", "Write", "src/a.rs"), &["src/a.rs", "nunca da sessão principal"]);
    assert_eq!(pre_as(&r, &m, "s1", "Write", "src/a.rs", true), "", "o subagente (implementador, merger) escreve");
}

#[test]
fn d1_not_code_rule_covers_nested_docs_glossaries_root_md_and_dotfiles() {
    let (r, m) = (git_repo("d1"), matt_all("d1-m"));
    for f in [
        "src/ordering/docs/adr/0001-x.md",
        "src/GLOSSARY.md",
        "a/b/GLOSSARY-MAP.md",
        "NOTES.md",
        ".env.example",
        ".eslintrc",
        "docs/specs/001-cats-api/notes.md",
    ] {
        assert_eq!(pre(&r, &m, "s1", "Write", f), "", "{f}");
    }
    for f in ["src/notes.md", "src/.hidden", "app/CLAUDE.md", "src/a.rs"] {
        assert_denied_with(&pre(&r, &m, "s1", "Write", f), &[NO_CODE_YET]);
    }
}

#[test]
fn n1_terminal_writes_to_specs_docs_and_ticket_status_pass_silently() {
    let (r, m) = (git_repo("n1"), matt_all("n1-m"));
    write(&r.join("docs/a.md"), "x\n");
    assert_eq!(bash_cycle(&r, &m, "s1", "cd docs/specs/001-cats-api && sed -i.bak 's/ready-for-agent/resolved/' issues/01-x.md", false), "");
    assert_eq!(bash_cycle(&r, &m, "s1", "echo x >> docs/a.md; echo y > GLOSSARY.md", false), "");
}

#[test]
fn n2_command_that_creates_code_is_blocked_after_naming_the_file_any_way_it_wrote() {
    let (r, m) = (git_repo("n2"), matt_all("n2-m"));
    track(&r, "src/keep.ts");
    assert_bash_blocked(&bash_cycle(&r, &m, "s1", "mkdir -p src && echo x > src/a.ts", false), "src/a.ts");
    // o que o leitor de texto não via: cp, mv, python
    assert_bash_blocked(&bash_cycle(&r, &m, "s1", "cp src/a.ts src/b.ts", false), "src/b.ts");
    assert_bash_blocked(&bash_cycle(&r, &m, "s1", "mv src/b.ts src/c.ts", false), "src/c.ts");
    assert_bash_blocked(&bash_cycle(&r, &m, "s1", "python3 -c \"open('src/d.py','w').write('x')\"", false), "src/d.py");
    // alterar de novo um arquivo de código que já estava sujo também conta
    assert_bash_blocked(&bash_cycle(&r, &m, "s1", "echo more >> src/a.ts", false), "src/a.ts");
}

#[test]
fn n3_ignored_files_and_commands_that_change_nothing_pass() {
    let (r, m) = (git_repo("n3"), matt_all("n3-m"));
    write(&r.join(".gitignore"), "*.log\n");
    assert_eq!(bash_cycle(&r, &m, "s1", "echo built > build.log", false), "");
    // texto que parecia escrita e não foi: o falso positivo do leitor de comandos
    assert_eq!(bash_cycle(&r, &m, "s1", "echo \"a > src/a.rs\"; cat <<'EOF'\necho x > src/b.rs\nEOF", false), "");
    assert_eq!(bash_cycle(&r, &m, "s1", "git status", false), "");
}

#[test]
fn n4_subagent_and_session_without_demand_or_outside_execution_are_not_checked() {
    let (r, m) = (git_repo("n4"), matt_all("n4-m"));
    assert_eq!(bash_cycle(&r, &m, "s1", "mkdir -p src && echo x > src/a.ts", true), "");
    close(&r, &m);
    assert_eq!(bash_cycle(&r, &m, "s1", "echo x > src/b.ts", false), "");
    let (t, m2) = tracker_only("n4b");
    assert_eq!(bash_cycle(&t, &m2, "s1", "mkdir -p src && echo x > src/a.ts", false), "");
}

#[test]
fn d2_notebook_edit_follows_the_write_rules_and_hooks_json_lists_new_tools() {
    let (r, m) = (git_repo("d2n"), matt_all("d2n-m"));
    let nb = format!("{}/src/n.ipynb", r.display());
    assert_denied_with(
        &pre_json(&r, &m, "s1", "NotebookEdit", serde_json::json!({"notebook_path": nb}), false),
        &[NO_CODE_YET],
    );
    let ok = format!("{}/docs/n.ipynb", r.display());
    assert_eq!(pre_json(&r, &m, "s1", "NotebookEdit", serde_json::json!({"notebook_path": ok}), false), "");
}

#[test]
fn d4_main_session_writes_under_claude_worktrees_count_as_code() {
    let (r, m) = (git_repo("d4"), matt_all("d4-m"));
    assert_denied_with(&pre(&r, &m, "s1", "Write", ".claude/worktrees/wt1/src/a.rs"), &[NO_CODE_YET]);
    assert_denied_with(&pre(&r, &m, "s1", "Write", ".claude/worktrees/wt1/docs/a.md"), &[NO_CODE_YET]);
    assert_eq!(pre_as(&r, &m, "s1", "Write", ".claude/worktrees/wt1/src/a.rs", true), "");
}

#[test]
fn f4_session_without_demand_writes_code_freely() {
    let (r, m) = tracker_only("f4");
    assert_eq!(pre(&r, &m, "s1", "Write", "src/a.ts"), "");
    assert_eq!(bash_cycle(&r, &m, "s1", "mkdir -p src && echo x > src/a.ts", false), "");
}

#[test]
fn f5_docs_free_only_at_root_and_dotdot_is_normalized() {
    let (r, m) = (git_repo("f5"), matt_all("f5-m"));
    for f in ["docs/x.md", "src/ordering/docs/adr/0001-x.md", "src/GLOSSARY.md", "docs/adr/0001-x.md"] {
        assert_eq!(pre(&r, &m, "s1", "Write", f), "", "{f}");
    }
    for f in ["src/docs/handler.ts", "docs/specs/../../src/a.ts", "docs/../src/a.ts"] {
        assert_denied_with(&pre(&r, &m, "s1", "Write", f), &[NO_CODE_YET]);
    }
    assert_eq!(pre(&r, &m, "s1", "Write", "src/../docs/x.md"), "");
}

#[test]
fn f6_concurrent_state_writes_lose_nothing() {
    let (r, m) = (git_repo("f6"), matt_all("f6-m"));
    let spec = format!("{}/docs/specs/001-cats-api/spec.md", r.display());
    let kids: Vec<_> = (0..12)
        .map(|i| {
            let p = serde_json::json!({
                "hook_event_name": "PostToolUse", "tool_name": "Write", "session_id": format!("c{i}"),
                "cwd": r.display().to_string(), "tool_input": {"file_path": spec}
            });
            let mut c = Command::new(env!("CARGO_BIN_EXE_fullchico"))
                .args(["hook", "PostToolUse"])
                .env("FULLCHICO_PLUGINS_FILE", &m)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
                .unwrap();
            c.stdin.take().unwrap().write_all(p.to_string().as_bytes()).unwrap();
            c
        })
        .collect();
    for c in kids {
        c.wait_with_output().unwrap();
    }
    let saved = fs::read_to_string(r.join(".git/fullchico/state.json")).unwrap();
    for i in 0..12 {
        assert!(saved.contains(&format!("\"c{i}\"")), "c{i} perdido: {saved}");
    }
}

#[test]
fn f7_two_writes_in_a_row_keep_the_binding() {
    let (r, m) = (git_repo("f7"), matt_all("f7-m"));
    post_write(&r, &m, "s1", "001-cats-api", "");
    post_write(&r, &m, "s1", "001-cats-api", "");
    assert!(status(&r, &m, "s1").starts_with("001-cats-api"));
    assert_eq!(pre(&r, &m, "s1", "Write", "docs/specs/001-cats-api/spec.md"), "");
}

#[test]
fn r1_new_file_counts_as_code_only_in_a_folder_git_already_tracks() {
    let (r, m) = (git_repo("r1"), matt_all("r1-m"));
    track(&r, "src/keep.ts");
    // pasta nova de build: não conta
    assert_eq!(bash_cycle(&r, &m, "s1", "mkdir -p dist && echo x > dist/a.js", false), "");
    assert_eq!(bash_cycle(&r, &m, "s1", "mkdir -p build/out && echo x > build/out/b.js", false), "");
    // pasta que o Git já conhece: conta
    assert_bash_blocked(&bash_cycle(&r, &m, "s1", "echo x > src/new.ts", false), "src/new.ts");
    // arquivo rastreado alterado continua contando
    assert_bash_blocked(&bash_cycle(&r, &m, "s1", "echo more >> src/keep.ts", false), "src/keep.ts");
}

#[test]
fn r2_only_markdown_is_free_under_nested_adr_folders() {
    let (r, m) = (git_repo("r2"), matt_all("r2-m"));
    assert_eq!(pre(&r, &m, "s1", "Write", "src/docs/adr/x.md"), "");
    assert_eq!(pre(&r, &m, "s1", "Write", "docs/adr/x.md"), "");
    assert_denied_with(&pre(&r, &m, "s1", "Write", "src/docs/adr/x.ts"), &[NO_CODE_YET]);
}

#[test]
fn r3_busy_state_lock_waits_then_writes_anyway() {
    let (r, m) = (git_repo("r3"), matt_all("r3-m"));
    let dir = r.join(".git/fullchico");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("state.json.lock"), "").unwrap(); // trava de outro processo, ainda viva
    post_write(&r, &m, "s-busy", "001-cats-api", "");
    let saved = fs::read_to_string(dir.join("state.json")).expect("a escrita foi perdida");
    assert!(saved.contains("s-busy"), "{saved}");
}

#[test]
fn r4_rewriting_a_dirty_code_file_with_same_size_and_mtime_is_still_seen() {
    let (r, m) = (git_repo("r4"), matt_all("r4-m"));
    track(&r, "src/keep.ts");
    let refdir = temp("r4-ref");
    let re = refdir.join("ref");
    assert_bash_blocked(&bash_cycle(&r, &m, "s1", "echo x > src/a.ts", false), "src/a.ts");
    let cmd = format!(
        "touch -r src/a.ts '{re}'; echo y > src/a.ts; touch -r '{re}' src/a.ts",
        re = re.display()
    );
    assert_bash_blocked(&bash_cycle(&r, &m, "s1", &cmd, false), "src/a.ts");
}

#[test]
fn t1_spec_by_the_terminal_binds_and_says_nothing() {
    let (r, m) = tracker_only("t1");
    assert_eq!(bash_cycle(&r, &m, "s1", "mkdir -p docs/specs/003-novo && echo '# spec' > docs/specs/003-novo/spec.md", false), "");
    assert!(status(&r, &m, "s1").starts_with("003-novo"), "{}", status(&r, &m, "s1"));
}

#[test]
fn p5_terminal_code_write_after_the_interview_without_a_recognized_spec_is_blocked() {
    let (r, m) = tracker_only("p5");
    track(&r, "src/keep.ts");
    // sessão que não fez pedido de demanda nenhum: nada a dizer
    assert_eq!(bash_cycle(&r, &m, "s9", "python3 -c \"open('src/n.ts','w').write('x')\"", false), "");
    fs::remove_file(r.join("src/n.ts")).unwrap();
    // passou pela entrevista (o texto e a resposta do dono) e nenhuma spec foi reconhecida
    ctx(&r, &m, "UserPromptSubmit", "s1");
    ctx(&r, &m, "UserPromptSubmit", "s1");
    let out = bash_cycle(&r, &m, "s1", "python3 -c \"open('src/a.ts','w').write('x')\"", false);
    assert_bash_blocked(&out, "src/a.ts");
}

#[test]
fn t4_tickets_by_terminal_pass_silently() {
    let (r, m) = tracker_only("t4");
    write(&r.join("docs/specs/003-novo/spec.md"), "# spec\n");
    assert_eq!(bash_cycle(&r, &m, "s1", "mkdir -p docs/specs/003-novo/issues && echo 'Status: ready-for-agent' > docs/specs/003-novo/issues/01-x.md", false), "");
    assert_eq!(bash_cycle(&r, &m, "s1", "echo 'Status: ready-for-agent' > docs/specs/003-novo/issues/02-y.md", false), "");
}

#[test]
fn t5_status_change_of_existing_ticket_and_subagent_say_nothing() {
    let (r, m) = (git_repo("t5"), matt_all("t5-m"));
    assert_eq!(bash_cycle(&r, &m, "s1", "sed -i.bak 's/ready-for-agent/resolved/' docs/specs/001-cats-api/issues/01-x.md", false), "");
    let (t, m2) = tracker_only("t5b");
    let cmd = "mkdir -p docs/specs/003-novo && echo '# spec' > docs/specs/003-novo/spec.md";
    assert_eq!(bash_cycle(&t, &m2, "s1", cmd, true), "");
}

// ---- ticket 12: a sessão não pula o miolo do Matt (implement-spec) ----

#[test]
fn u1_command_that_creates_the_demand_and_the_code_together_is_blocked() {
    let (r, m) = tracker_only("u1");
    track(&r, "src/keep.ts");
    let cmd = "mkdir -p docs/specs/006-x && echo '# spec' > docs/specs/006-x/spec.md && echo y > src/a.ts";
    assert_bash_blocked(&bash_cycle(&r, &m, "s1", cmd, false), "src/a.ts");
}

#[test]
fn u2_session_without_demand_before_and_after_writes_code_freely_by_terminal() {
    let (r, m) = tracker_only("u2");
    track(&r, "src/keep.ts");
    assert_eq!(bash_cycle(&r, &m, "s1", "echo y > src/a.ts", false), "");
    assert_eq!(bash_cycle(&r, &m, "s1", "echo z >> src/a.ts", false), "");
}

// ---- ticket 13: ajustes do review do ticket 12 ----

#[test]
fn v1_removing_a_new_code_file_in_execution_is_not_blocked() {
    let (r, m) = (git_repo("v1"), matt_all("v1-m"));
    track(&r, "src/keep.ts");
    assert_bash_blocked(&bash_cycle(&r, &m, "s1", "echo x > src/a.ts", false), "src/a.ts");
    assert_eq!(bash_cycle(&r, &m, "s1", "rm src/a.ts", false), "");
    // apagar arquivo de código rastreado também é só desfazer
    assert_eq!(bash_cycle(&r, &m, "s1", "rm src/keep.ts", false), "");
}

#[test]
fn v2_code_and_commit_in_the_same_command_is_blocked_by_the_new_commits() {
    let (r, m) = (git_repo("v2"), matt_all("v2-m"));
    track(&r, "src/keep.ts");
    let git = "git -c user.name=t -c user.email=t@t";
    let cmd = format!("echo x > src/a.ts && git add -A && {git} commit -q -m c");
    // árvore limpa depois e o HEAD andou: igual a um merge, a mensagem é a do commit
    assert_bash_blocked_merge(&bash_cycle(&r, &m, "s1", &cmd, false), "src/a.ts", None);
    // um commit só de docs passa
    let cmd = format!("echo y > docs/n.md && git add -A && {git} commit -q -m d");
    assert_eq!(bash_cycle(&r, &m, "s1", &cmd, false), "");
}

#[test]
fn v4_session_bound_to_a_demand_stays_bound_when_creating_another_spec() {
    let (r, m) = (git_repo("v4"), matt_all("v4-m"));
    track(&r, "src/keep.ts");
    post_write(&r, &m, "s1", "001-cats-api", "");
    bash_cycle(&r, &m, "s1", "mkdir -p docs/specs/004-b && echo '# spec' > docs/specs/004-b/spec.md", false);
    assert!(status(&r, &m, "s1").contains("001-cats-api"), "{}", status(&r, &m, "s1"));
}

/// O matcher do Claude Code é uma regex; a gramática do `hooks.json` é só `A|B|prefixo.*`, que isto casa por inteiro.
fn matcher_hits(matcher: &str, tool: &str) -> bool {
    matcher.split('|').any(|alt| alt.strip_suffix(".*").map_or(alt == tool, |prefix| tool.starts_with(prefix)))
}

#[test]
fn p4_hooks_json_post_tool_use_matcher_matches_the_graphify_mcp_tools() {
    let hooks = fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../plugins/fullchico/hooks/hooks.json")).unwrap();
    let v: serde_json::Value = serde_json::from_str(&hooks).unwrap();
    let matcher = v["hooks"]["PostToolUse"][0]["matcher"].as_str().unwrap();
    for tool in ["mcp__graphify__get_neighbors", "mcp__graphify__affected", "Bash"] {
        assert!(matcher_hits(matcher, tool), "{tool} não casa com {matcher}");
    }
    assert!(!matcher_hits(matcher, "mcp__outro__get_neighbors"), "{matcher}");
    // e o gancho registra a chamada de verdade (o tool_name que o Claude Code manda)
    let (r, m) = tracker_only("p4-matcher");
    ctx(&r, &m, "UserPromptSubmit", "s1");
    tool(&r, &m, "s1", "mcp__graphify__get_neighbors", "{}");
    assert!(fs::read_to_string(r.join(".git/fullchico/state.json")).unwrap().contains("graph_calls"));
}

#[test]
fn w1_reset_hard_back_to_the_commit_before_a_merge_is_not_blocked() {
    let (r, m, before) = repo_with_feature_branch("w1");
    let merge = format!("{GIT_ID} merge -q --no-ff -m m feat");
    assert_bash_blocked_merge(&bash_cycle(&r, &m, "s1", &merge, false), "src/a.ts", Some(&before));
    assert_eq!(bash_cycle(&r, &m, "s1", &format!("git reset -q --hard {before}"), false), "");
}

#[test]
fn w3_merge_message_without_a_head_before_omits_the_reset_command() {
    let (r, m) = (git_repo("w3"), matt_all("w3-m"));
    track(&r, "src/keep.ts");
    let cmd = format!("{GIT_ID} commit -q -m c");
    assert_bash_blocked_merge(&bash_cycle(&r, &m, "s1", &cmd, false), "src/keep.ts", None);
}

#[test]
fn w4_dirty_code_written_by_the_command_keeps_the_current_message() {
    let (r, m, _) = repo_with_feature_branch("w4");
    assert_bash_blocked(&bash_cycle(&r, &m, "s1", "echo y > src/b.ts", false), "src/b.ts");
}

#[test]
fn t16_cwd_in_a_linked_worktree_without_specs_uses_the_main_root() {
    let (r, m) = repo_t16("t16a");
    let wt = linked_worktree(&r, "t16a-wt");
    assert!(!wt.join("docs/specs").exists() && wt.join("docs/agents/issue-tracker.md").is_file());
    close(&r, &m);
    open_pr(&r);
    review_ok(&r, "001-cats-api");
    assert!(status(&wt, &m, "s1").contains("closing"), "{}", status(&wt, &m, "s1"));
    write_retro(&r, "001-cats-api");
    memory_note(&r, &m, "s1");
    assert!(status(&wt, &m, "s1").contains("end"), "{}", status(&wt, &m, "s1"));
}

#[test]
fn t16_merge_in_a_linked_worktree_bringing_code_is_blocked_naming_the_file() {
    let (r, m) = repo_t16("t16b");
    let wt = linked_worktree(&r, "t16b-wt");
    let out = bash_cycle(&r, &m, "s1", &format!("cd {} && {GIT_ID} merge -q --no-ff -m m feat", wt.display()), false);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap_or_else(|_| panic!("sem bloqueio: {out:?}"));
    let why = v["reason"].as_str().unwrap();
    assert_eq!(v["decision"], "block");
    assert!(why.contains("src/a.ts") && why.contains("integ") && why.contains("merge"), "{why}");
    assert!(why.contains("git update-ref refs/heads/integ ") && !why.contains("--hard"), "{why}");
}

#[test]
fn t16_commit_tree_plus_update_ref_into_the_integration_branch_is_blocked() {
    let (r, m) = repo_t16("t16c");
    let cmd = format!(
        "c=$({GIT_ID} commit-tree feat^{{tree}} -p integ -m x) && git update-ref refs/heads/integ $c"
    );
    assert_bash_blocked_other(&bash_cycle(&r, &m, "s1", &cmd, false), "src/a.ts", "integ");
}

#[test]
fn t16_new_branch_with_code_committed_and_left_is_blocked() {
    let (r, m) = repo_t16("t16d");
    let cmd = format!("git checkout -q -b x && echo y > src/b.ts && git add -A && {GIT_ID} commit -q -m c && git checkout -q -");
    assert_bash_blocked_other(&bash_cycle(&r, &m, "s1", &cmd, false), "src/b.ts", "x");
}

#[test]
fn t16_active_subagent_commit_on_another_branch_is_not_blocked_until_it_stops() {
    let (r, m) = repo_t16("t16e");
    let cmd = format!("c=$({GIT_ID} commit-tree feat^{{tree}} -p integ -m x) && git update-ref refs/heads/integ $c");
    subagent_event(&r, &m, "SubagentStart", "s1", "a1");
    assert_eq!(bash_cycle(&r, &m, "s1", &cmd, false), "");
    subagent_event(&r, &m, "SubagentStop", "s1", "a1");
    let cmd2 = format!("c=$({GIT_ID} commit-tree feat^{{tree}} -p main -m y) && git update-ref refs/heads/other $c");
    assert_bash_blocked_other(&bash_cycle(&r, &m, "s1", &cmd2, false), "src/a.ts", "other");
}

#[test]
fn t16_undo_read_only_and_branch_at_existing_commit_do_not_block() {
    let (r, m) = repo_t16("t16f");
    // criar branch apontando para commit existente, e comandos que só leem
    assert_eq!(bash_cycle(&r, &m, "s1", "git branch y feat && git log --all --oneline && git status", false), "");
    // avançar `integ` (fora do alvo do teste) e depois desfazer: voltar a ponta não cria commit
    sh(&r, &format!("git update-ref refs/heads/z feat"));
    assert_eq!(bash_cycle(&r, &m, "s1", "git update-ref refs/heads/z integ", false), "");
}

#[test]
fn t16_hooks_json_registers_subagent_events() {
    let hooks = fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../plugins/fullchico/hooks/hooks.json")).unwrap();
    let v: serde_json::Value = serde_json::from_str(&hooks).unwrap();
    for e in ["SubagentStart", "SubagentStop"] {
        let c = v["hooks"][e][0]["hooks"][0]["command"].as_str().unwrap();
        assert!(c.ends_with(&format!("hook {e}")), "{c}");
    }
}

#[test]
fn t10_registro_file_cannot_be_written_by_write_edit_or_subagent_and_the_terminal_is_checked_after() {
    let (r, m) = (git_repo("t10-reg"), matt_all("t10-reg-m"));
    let file = format!("{}/.git/fullchico/registry.json", r.display());
    let denied = |out: &str| assert_denied_with(out, &["registry.json", "--save"]);
    denied(&pre(&r, &m, "s1", "Write", &file));
    denied(&pre(&r, &m, "s1", "Edit", ".git/fullchico/registry.json"));
    denied(&pre_as(&r, &m, "s1", "Write", &file, true));
    denied(&pre_json(&r, &m, "s1", "NotebookEdit", serde_json::json!({ "notebook_path": file }), false));
    let bash = |c: &str| pre_json(&r, &m, "s1", "Bash", serde_json::json!({ "command": c }), false);
    // o terminal não se confere pelo texto do comando: o PostToolUse desfaz a escrita (tests/registry_core.rs)
    // o caminho legítimo vai ao prompt do dono (nunca ao classificador); a leitura passa
    assert!(bash("echo '{}' | fullchico registry --save").contains("\"permissionDecision\":\"ask\""));
    assert_eq!(bash("cat .git/fullchico/registry.json"), "");
}

const NO_SPEC: &str = "não há spec desta demanda em docs/specs/: faça a entrevista e escreva a spec pela skill to-spec antes de código";

#[test]
fn l2_after_a_demand_request_without_a_recognized_spec_every_code_write_is_denied() {
    let (r, m) = tracker_only("l2-a");
    prompt_ctx(&r, &m, "s1", "quero uma tela de login");
    prompt_ctx(&r, &m, "s1", "sim, pode ser assim"); // a resposta do dono: o antigo "passou pela entrevista"
    for tool_name in ["Write", "Edit", "MultiEdit"] {
        assert_denied_with(&pre(&r, &m, "s1", tool_name, "src/login.ts"), &[NO_SPEC]);
    }
    let nb = format!("{}/src/n.ipynb", r.display());
    assert_denied_with(&pre_json(&r, &m, "s1", "NotebookEdit", serde_json::json!({"notebook_path": nb}), false), &[NO_SPEC]);
    // artefatos do processo e subagentes seguem livres
    assert_eq!(pre(&r, &m, "s1", "Write", "docs/notas.md"), "");
    assert_eq!(pre(&r, &m, "s1", "Write", "GLOSSARY.md"), "");
    assert_eq!(pre_as(&r, &m, "s1", "Write", "src/login.ts", true), "");
}

#[test]
fn l2_one_request_is_enough_and_conversation_or_layer_sessions_are_not_trapped() {
    let (r, m) = tracker_only("l2-b");
    prompt_ctx(&r, &m, "s1", "quero uma tela de login");
    assert_denied_with(&pre(&r, &m, "s1", "Write", "src/login.ts"), &[NO_SPEC]);
    // sessão que não fez pedido nenhum: não é presa
    assert_eq!(pre(&r, &m, "s2", "Write", "src/login.ts"), "");
    // sessão de camada (/fullchico:flow): livre
    prompt_ctx(&r, &m, "s3", "/fullchico:scan");
    assert_eq!(pre(&r, &m, "s3", "Write", "src/login.ts"), "");
    // conversa sem escrita de código não é barrada pelo Stop
    prompt_ctx(&r, &m, "s4", "o que é um use case?");
    prompt_ctx(&r, &m, "s4", "e um adapter?");
    assert_eq!(stop_json(&r, &m, "s4", ""), "");
}

#[test]
fn l2_once_the_spec_is_recognized_the_stage_rules_apply() {
    let (r, m) = tracker_only("l2-c");
    prompt_ctx(&r, &m, "s1", "quero uma tela de login");
    write(&r.join("docs/specs/001-login/spec.md"), "# spec\n");
    post_write(&r, &m, "s1", "001-login", "");
    assert_denied_with(&pre(&r, &m, "s1", "Write", "src/login.ts"), &["código só depois da spec e dos tickets"]);
}

#[test]
fn l2_terminal_code_after_a_demand_request_without_a_spec_is_blocked() {
    let (r, m) = tracker_only("l2-d");
    track(&r, "src/keep.ts");
    prompt_ctx(&r, &m, "s1", "quero uma tela de login");
    let out = bash_cycle(&r, &m, "s1", "mkdir -p src && echo x > src/login.ts", false);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap_or_else(|_| panic!("sem bloqueio: {out:?}"));
    assert_eq!(v["decision"], "block");
    let why = v["reason"].as_str().unwrap();
    assert!(why.contains("src/login.ts") && why.contains(NO_SPEC) && why.contains("implementadores"), "{why}");
}

#[test]
fn l2_main_session_never_writes_code_with_a_demand_in_progress() {
    let (r, m) = (git_repo("l2-e"), matt_all("l2-e-m"));
    track(&r, "src/keep.ts");
    for tool_name in ["Write", "Edit", "MultiEdit"] {
        assert_denied_with(&pre(&r, &m, "s1", tool_name, "src/a.rs"), &[NO_CODE_YET]);
    }
    assert_eq!(pre_as(&r, &m, "s1", "Edit", "src/a.rs", true), "");
    assert_bash_blocked(&bash_cycle(&r, &m, "s1", "mkdir -p src && echo x > src/a.ts", false), "src/a.ts");
}

// ---- o terminal da sessão principal que grava código é negado ANTES (PreToolUse), não só conferido depois ----

fn bash_pre(r: &Path, m: &Path, session: &str, cmd: &str, agent: bool) -> String {
    pre_json(r, m, session, "Bash", serde_json::json!({ "command": cmd }), agent)
}

#[test]
fn b1_terminal_writes_to_code_are_denied_before_the_command_runs() {
    let (r, m) = (git_repo("b1"), matt_all("b1-m"));
    track(&r, "src/keep.ts");
    for cmd in [
        "cat >> test/a.test.ts <<'EOF'\nx\nEOF",
        "cat <<'EOF' > src/a.ts\nx > y\nEOF",
        "echo x > src/a.ts",
        "echo x>src/a.ts",
        "echo x &> src/a.ts",
        "echo x 2> src/a.ts",
        "echo x | tee src/a.ts",
        "echo x | tee -a src/a.ts",
        "sed -i '' s/a/b/ src/a.ts",
        "sed -i.bak -e s/a/b/ src/a.ts",
        "perl -pi -e 's/a/b/' src/a.ts",
        "cp /tmp/x src/a.ts",
        "mv /tmp/x src/a.ts",
        "install -m 644 /tmp/x src/a.ts",
        "ln -s /tmp/x src/a.ts",
        "touch src/a.ts",
        "bash -c \"echo x > src/a.ts\"",
        "sh -c 'cp /tmp/x src/a.ts'",
        "cd src && echo x > a.ts",
        "git status && echo x > src/a.ts",
    ] {
        assert_denied_with(&bash_pre(&r, &m, "s1", cmd, false), &[NO_CODE_YET]);
    }
}

#[test]
fn b1_terminal_denial_names_the_missing_spec_after_a_request() {
    let (r, m) = tracker_only("b1-spec");
    prompt_ctx(&r, &m, "s1", "quero uma tela de login");
    assert_denied_with(&bash_pre(&r, &m, "s1", "echo x > src/login.ts", false), &[NO_SPEC, "src/login.ts"]);
}

#[test]
fn b1_terminal_commands_that_do_not_write_code_are_free() {
    let (r, m) = (git_repo("b1-free"), matt_all("b1-free-m"));
    track(&r, "src/keep.ts");
    for cmd in [
        "echo x > /dev/null",
        "npm test > /tmp/out.txt 2>&1",
        "npm test 2>/dev/null",
        "echo x > docs/notas.md",
        "echo x > .claude/settings.json",
        "echo x > NOTAS.md",
        "echo x > $TMPDIR/a.ts",
        "echo x > ../fora/a.ts",
        "cp src/a.ts /tmp/a.ts",
        "touch docs/a.txt",
        "git status",
        "cat src/a.ts",
        "grep -r x src",
        "grep 'a > b' src/a.ts",
        "sed -n 1,5p src/a.ts",
        "echo x | tee /tmp/a.ts",
        "bash -c \"echo x > /dev/null\"",
        "cd /tmp && echo x > a.ts",
        "cat <<'EOF' > /tmp/a.txt\nx > src/a.ts\nEOF",
    ] {
        assert_eq!(bash_pre(&r, &m, "s1", cmd, false), "", "{cmd}");
    }
}

#[test]
fn b1_subagent_conversation_and_layer_sessions_keep_the_terminal_free() {
    let (r, m) = (git_repo("b1-agent"), matt_all("b1-agent-m"));
    track(&r, "src/keep.ts");
    assert_eq!(bash_pre(&r, &m, "s1", "echo x > src/a.ts", true), "");
    let (r2, m2) = tracker_only("b1-conv");
    assert_eq!(bash_pre(&r2, &m2, "s1", "echo x > src/a.ts", false), ""); // conversa: sem pedido nem demanda
    prompt_ctx(&r2, &m2, "s3", "/fullchico:scan");
    assert_eq!(bash_pre(&r2, &m2, "s3", "echo x > src/a.ts", false), "");
}

// ---- produto e stack só se decidem depois das camadas (a entrevista é do Matt, na demanda) ----

fn ask_q(r: &Path, m: &Path, session: &str) -> String {
    pre_json(r, m, session, "AskUserQuestion", serde_json::json!({"questions":[{"question":"Qual stack usar?","header":"Stack","multiSelect":false,"options":[{"label":"A","description":"a"},{"label":"B","description":"b"}]}]}), false)
}

#[test]
fn q1_worst_before_the_layers_a_product_question_outside_a_layer_skill_is_denied() {
    let (r, m) = (temp("q1-before"), matt_all("q1-before-m"));
    assert!(Command::new("git").args(["init", "-q"]).current_dir(&r).status().unwrap().success());
    prompt_ctx(&r, &m, "s1", "quero criar projeto para clinica de gatos");
    let out = ask_q(&r, &m, "s1");
    assert!(out.contains("\"deny\"") && out.contains("/fullchico:flow"), "{out}");
}

#[test]
fn q1_happy_inside_a_layer_skill_the_interview_asks_freely() {
    let (r, m) = (temp("q1-layer"), matt_all("q1-layer-m"));
    assert!(Command::new("git").args(["init", "-q"]).current_dir(&r).status().unwrap().success());
    prompt_ctx(&r, &m, "s1", "/fullchico:flow");
    assert_eq!(ask_q(&r, &m, "s1"), "");
}

#[test]
fn q1_medium_after_the_layers_the_demand_interview_asks_freely() {
    let (r, m) = (git_repo("q1-after"), matt_all("q1-after-m"));
    prompt_ctx(&r, &m, "s1", "quero uma clínica de gatos");
    assert_eq!(ask_q(&r, &m, "s1"), "");
}

// ---- guards falham fechados sem o Matt ----

const NO_MATT_TEXT: &str = "o Matt (mattpocock-skills) não está instalado: rode `fullchico doctor`/`fullchico setup .`";

#[test]
fn matt_worst_without_the_matt_the_main_session_cannot_write_code() {
    let (r, _) = tracker_only("nm1");
    let m = no_matt("nm1-m");
    assert_denied_with(&pre(&r, &m, "s1", "Write", "src/a.rs"), &["src/a.rs", NO_MATT_TEXT]);
    assert_denied_with(&pre(&r, &m, "s1", "Edit", "app/b.ts"), &[NO_MATT_TEXT]);
    assert_denied_with(&pre_bash(&r, &m, "echo x > src/a.rs"), &[NO_MATT_TEXT]);
    // o que não é código segue livre, e o subagente não chega a este guard
    assert_eq!(pre(&r, &m, "s1", "Write", "docs/a.md"), "");
    assert_eq!(pre_as(&r, &m, "s1", "Write", "src/a.rs", true), "");
}

#[test]
fn matt_worst_without_the_matt_a_terminal_that_wrote_code_is_blocked_after() {
    let (r, _) = tracker_only("nm2");
    let m = no_matt("nm2-m");
    write(&r.join("src/keep.rs"), "x\n");
    assert!(Command::new("git").args(["add", "src/keep.rs"]).current_dir(&r).status().unwrap().success()); // pasta já rastreada
    let out = bash_cycle(&r, &m, "s1", "echo x > src/a.rs", false);
    assert!(out.contains("\"block\"") && out.contains("o Matt (mattpocock-skills) não está instalado"), "{out}");
}

#[test]
fn matt_worst_without_the_matt_the_exposure_guard_in_docs_still_holds() {
    let (r, _) = tracker_only("nm3");
    let m = no_matt("nm3-m");
    let out = pre_json(&r, &m, "s1", "Write", serde_json::json!({"file_path": format!("{}/docs/n.md", r.display()), "content": "veja /Users/maria/projeto/a.ts"}), false);
    assert_denied_with(&out, &["achei:", "caminho absoluto"]);
}

#[test]
fn matt_happy_with_the_matt_installed_the_behavior_is_unchanged() {
    let (r, m) = tracker_only("nm4"); // sem demanda e sem entrevista: o código não é barrado
    assert_eq!(pre(&r, &m, "s1", "Write", "src/a.rs"), "");
    assert_eq!(pre_bash(&r, &m, "echo x > src/a.rs"), "");
}

#[test]
fn matt_medium_a_layer_session_writes_even_without_the_matt() {
    let (r, _) = tracker_only("nm5");
    let m = no_matt("nm5-m");
    prompt_ctx(&r, &m, "s1", "/fullchico:flow");
    assert_eq!(pre(&r, &m, "s1", "Write", "src/a.rs"), "");
}

// ---- tickets pelo terminal antes da spec ----

#[test]
fn tickets_worst_a_terminal_creating_tickets_without_the_spec_is_undone_and_blocked() {
    let (r, m) = tracker_only("tk1");
    let out = bash_cycle(&r, &m, "s1", "mkdir -p docs/specs/003-novo/issues && echo 'Status: ready-for-agent' > docs/specs/003-novo/issues/01-x.md", false);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap_or_else(|_| panic!("sem bloqueio: {out:?}"));
    assert_eq!(v["decision"], "block", "{out}");
    assert!(v["reason"].as_str().unwrap().contains("a spec vem antes dos tickets"), "{out}");
    assert!(!r.join("docs/specs/003-novo/issues/01-x.md").exists(), "o ticket criado foi apagado");
}

#[test]
fn tickets_medium_with_the_spec_a_terminal_ticket_passes() {
    let (r, m) = tracker_only("tk2");
    write(&r.join("docs/specs/003-novo/spec.md"), "# spec\n");
    let out = bash_cycle(&r, &m, "s1", "mkdir -p docs/specs/003-novo/issues && echo 'Status: ready-for-agent' > docs/specs/003-novo/issues/01-x.md", false);
    assert_eq!(out, "");
    assert!(r.join("docs/specs/003-novo/issues/01-x.md").exists());
}

/// O `npx skills add` grava a trava `skills-lock.json` na raiz e a cópia canônica em `.agents/skills/`: configuração da
/// skill importada, não código de demanda (achado no roteiro real da clínica: o motor acusava "não há spec").
#[test]
fn skills_import_files_are_config_not_code() {
    let (r, m) = (git_repo("sk-lock"), matt_all("sk-lock-m"));
    for f in ["skills-lock.json", ".agents/skills/fastify/SKILL.md"] {
        let out = pre(&r, &m, "s-nova", "Write", f);
        assert!(!out.contains("deny"), "{f}: {out}");
    }
    let out = pre(&r, &m, "s-nova", "Write", "src/app.ts");
    assert!(out.contains("deny"), "código continua barrado antes da spec: {out}");
}

/// Em `.agents/` só o texto da skill importada é configuração; um script lá é código (spec antes, e muda o `Commit:`).
#[test]
fn skills_import_scripts_in_agents_are_code() {
    let (r, m) = (git_repo("sk-script"), matt_all("sk-script-m"));
    let out = pre(&r, &m, "s-nova", "Write", ".agents/skills/fastify/scripts/run.sh");
    assert!(out.contains("deny"), "script em .agents é código: {out}");
    let out = pre(&r, &m, "s-nova", "Write", ".agents/skills/fastify/rules/plugins.md");
    assert!(!out.contains("deny"), "regra .md da skill é configuração: {out}");
}

/// Caso real (clínica): o espelho do Claude para o Codex grava `.agents/skills/<s>/tile.json`, `.codex/config.toml`,
/// `.codex/hooks.json` e `.codex/agents/*.toml`. Dado de configuração de agente (md, json, toml, yaml) não é código; script é.
#[test]
fn agent_tool_config_data_is_config_but_scripts_there_are_code() {
    let (r, m) = (git_repo("sk-mirror"), matt_all("sk-mirror-m"));
    for f in [".agents/skills/fastify/tile.json", ".codex/config.toml", ".codex/hooks.json", ".codex/agents/revisor.toml", ".codex/x.yaml"] {
        let out = pre(&r, &m, "s-nova", "Write", f);
        assert!(!out.contains("deny"), "{f}: {out}");
    }
    for f in [".codex/scripts/run.sh", ".agents/skills/fastify/bin/tool.js"] {
        assert!(pre(&r, &m, "s-nova", "Write", f).contains("deny"), "{f} é código");
    }
}
