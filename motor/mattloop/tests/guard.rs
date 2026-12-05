mod common;
use common::*;

#[test]
fn g1_spec_write_denied_until_to_spec_text_is_read() {
    let (r, m) = (temp("g1"), matt_all("g1-m"));
    assert!(Command::new("git").args(["init", "-q"]).current_dir(&r).status().unwrap().success());
    write(&r.join("docs/agents/issue-tracker.md"), "# t\n");
    let out = pre(&r, &m, "s1", "Write", "docs/specs/003-novo/spec.md");
    assert_denied(&out, "docs/specs/003-novo/spec.md", "to-spec");
    read_skill(&r, &m, "s1", "to-spec");
    assert_eq!(pre(&r, &m, "s1", "Write", "docs/specs/003-novo/spec.md"), "");
    // outra sessão não herda a leitura
    assert_denied(&pre(&r, &m, "s2", "Edit", "docs/specs/003-novo/spec.md"), "spec.md", "to-spec");
    // arquivo fora do ciclo passa
    assert_eq!(pre(&r, &m, "s2", "Write", "docs/a.md"), "");
}

#[test]
fn g2_first_ticket_denied_status_edit_allowed() {
    let (r, m) = (temp("g2"), matt_all("g2-m"));
    assert!(Command::new("git").args(["init", "-q"]).current_dir(&r).status().unwrap().success());
    write(&r.join("docs/agents/issue-tracker.md"), "# t\n");
    write(&r.join("docs/specs/001-cats-api/spec.md"), "# spec\n");
    assert_denied(&pre(&r, &m, "s1", "Write", "docs/specs/001-cats-api/issues/01-x.md"), "issues/01-x.md", "to-tickets");
    read_skill(&r, &m, "s1", "to-tickets");
    assert_eq!(pre(&r, &m, "s1", "Write", "docs/specs/001-cats-api/issues/01-x.md"), "");
    // com ticket já existente, outra sessão só muda o Status: permitido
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
fn g6_unbound_session_spec_write_binds_and_is_checked() {
    let (r, m) = (git_repo("g6"), matt_all("g6-m"));
    add_demand(&r, "002-dogs-api"); // duas demandas: a sessão não está ligada
    assert_denied(&pre(&r, &m, "s1", "Write", "docs/specs/002-dogs-api/spec.md"), "002-dogs-api/spec.md", "to-spec");
    read_skill(&r, &m, "s1", "to-spec");
    assert_eq!(pre(&r, &m, "s1", "Write", "docs/specs/002-dogs-api/spec.md"), "");
    post_write(&r, &m, "s1", "002-dogs-api", "");
    assert!(status(&r, &m, "s1").starts_with("002-dogs-api"));
}

#[test]
fn g7_guided_text_demands_reading_first_and_hooks_json_has_pretooluse() {
    let (r, m) = (git_repo("g7"), matt_all("g7-m"));
    let t = ctx(&r, &m, "UserPromptSubmit", "s1");
    assert!(t.contains("Leia o texto da skill antes, mesmo que ache que já sabe, e siga à risca"), "{t}");
    let hooks = fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../plugins/fc/hooks/hooks.json")).unwrap();
    let v: serde_json::Value = serde_json::from_str(&hooks).unwrap();
    let pre = &v["hooks"]["PreToolUse"][0];
    assert_eq!(pre["matcher"], "Write|Edit|MultiEdit|NotebookEdit|Bash");
    let post = &v["hooks"]["PostToolUse"][0];
    assert!(post["matcher"].as_str().unwrap().split('|').any(|t| t == "Bash"));
    assert!(pre["hooks"][0]["command"].as_str().unwrap().ends_with("hook PreToolUse"));
    assert_eq!(pre["hooks"][0]["timeout"], 10);
}

#[test]
fn o1_tickets_before_spec_denied_even_after_reading_to_tickets() {
    let (r, m) = tracker_only("o1");
    read_skill(&r, &m, "s1", "to-tickets");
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
}

#[test]
fn o8_main_session_code_is_denied_in_delivery_and_closing_too() {
    let (r, m) = (git_repo("o8"), matt_all("o8-m"));
    close(&r, &m);
    assert_denied_with(&pre(&r, &m, "s1", "Write", "src/a.rs"), &["src/a.rs", "nunca da sessão principal"]);
    open_pr(&r);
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
fn d3_missing_skill_warns_the_model_and_lets_the_write_pass() {
    let (r, m) = tracker_only("d3");
    let none = m.parent().unwrap().join("nao-existe.json");
    let out = pre(&r, &none, "s1", "Write", "docs/specs/003-novo/spec.md");
    let v: serde_json::Value = serde_json::from_str(&out).unwrap_or_else(|_| panic!("sem aviso: {out:?}"));
    let h = &v["hookSpecificOutput"];
    assert_eq!(h["hookEventName"], "PreToolUse");
    assert!(h.get("permissionDecision").is_none(), "{out}");
    assert_eq!(
        h["additionalContext"],
        "Ciclo Matt — não achei a skill to-spec instalada (mattpocock-skills); seguindo sem a leitura."
    );
}

#[test]
fn d4_main_session_writes_under_claude_worktrees_count_as_code() {
    let (r, m) = (git_repo("d4"), matt_all("d4-m"));
    assert_denied_with(&pre(&r, &m, "s1", "Write", ".claude/worktrees/wt1/src/a.rs"), &[NO_CODE_YET]);
    assert_denied_with(&pre(&r, &m, "s1", "Write", ".claude/worktrees/wt1/docs/a.md"), &[NO_CODE_YET]);
    assert_eq!(pre_as(&r, &m, "s1", "Write", ".claude/worktrees/wt1/src/a.rs", true), "");
}

#[test]
fn d5_interview_text_also_demands_reading_the_skill_first() {
    let (r, m) = tracker_only("d5");
    let t = ctx(&r, &m, "SessionStart", "s1");
    assert!(t.contains("leia o texto da skill antes, mesmo que ache que já sabe"), "{t}");
}

#[test]
fn f1_bridge_finds_matt_in_any_mattpocock_skills_key() {
    let (r, _) = tracker_only("f1");
    let m = matt_key_only("f1-m", "mattpocock-skills@meu-marketplace");
    assert_denied_with(&pre(&r, &m, "s1", "Write", "docs/specs/003-novo/spec.md"), &["to-spec/SKILL.md"]);
}

#[test]
fn f2_bridge_finds_matt_in_project_skills() {
    let (r, _) = tracker_only("f2");
    write(&r.join(".claude/skills/to-spec/SKILL.md"), "skill");
    let none = temp("f2-m").join("nao-existe.json");
    assert_denied_with(&pre(&r, &none, "s1", "Write", "docs/specs/003-novo/spec.md"), &[".claude/skills/to-spec/SKILL.md"]);
}

#[test]
fn f3_bridge_finds_matt_in_home_skills() {
    let (r, _) = tracker_only("f3");
    let home = temp("f3-home");
    write(&home.join(".claude/skills/to-spec/SKILL.md"), "skill");
    let none = temp("f3-m").join("nao-existe.json");
    let p = serde_json::json!({
        "hook_event_name": "PreToolUse", "tool_name": "Write", "session_id": "s1",
        "cwd": r.display().to_string(),
        "tool_input": {"file_path": format!("{}/docs/specs/003-novo/spec.md", r.display())}
    });
    let mut c = Command::new(env!("CARGO_BIN_EXE_mattloop"))
        .args(["hook", "PreToolUse"])
        .env("MATTLOOP_PLUGINS_FILE", &none)
        .env("HOME", &home)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    c.stdin.take().unwrap().write_all(p.to_string().as_bytes()).unwrap();
    let out = String::from_utf8_lossy(&c.wait_with_output().unwrap().stdout).to_string();
    assert_denied_with(&out, &[".claude/skills/to-spec/SKILL.md"]);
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
    let path = m.parent().unwrap().join("install/skills/engineering/to-spec/SKILL.md");
    let kids: Vec<_> = (0..12)
        .map(|i| {
            let p = serde_json::json!({
                "hook_event_name": "PostToolUse", "tool_name": "Read", "session_id": format!("c{i}"),
                "cwd": r.display().to_string(), "tool_input": {"file_path": path.display().to_string()}
            });
            let mut c = Command::new(env!("CARGO_BIN_EXE_mattloop"))
                .args(["hook", "PostToolUse"])
                .env("MATTLOOP_PLUGINS_FILE", &m)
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
    let saved = fs::read_to_string(r.join(".git/mattloop/state.json")).unwrap();
    for i in 0..12 {
        assert!(saved.contains(&format!("\"c{i}\"")), "c{i} perdido: {saved}");
    }
}

#[test]
fn f7_two_writes_in_a_row_keep_binding_and_read() {
    let (r, m) = (git_repo("f7"), matt_all("f7-m"));
    post_write(&r, &m, "s1", "001-cats-api", "");
    read_skill(&r, &m, "s1", "to-spec");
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
    let dir = r.join(".git/mattloop");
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
fn t1_cat_of_to_spec_marks_it_read_and_the_spec_write_passes() {
    let (r, m) = tracker_only("t1");
    assert!(pre(&r, &m, "s1", "Write", "docs/specs/003-novo/spec.md").contains("deny"));
    assert_eq!(bash_cycle(&r, &m, "s1", &format!("cat {} > /dev/null", skill_file(&m, "to-spec")), false), "");
    assert_eq!(pre(&r, &m, "s1", "Write", "docs/specs/003-novo/spec.md"), "");
    // ler com o terminal e escrever com o terminal na mesma sessão: nada a dizer
    assert_eq!(bash_cycle(&r, &m, "s1", "mkdir -p docs/specs/003-novo && echo '# spec' > docs/specs/003-novo/spec.md", false), "");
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
fn p6_cd_plus_relative_cat_of_two_skills_marks_both_read() {
    let (r, m) = tracker_only("p6");
    let dir = m.parent().unwrap().join("install/skills/engineering");
    let cmd = format!("cd {} && cat to-spec/SKILL.md; echo ======; cat to-tickets/SKILL.md; cat {}/docs/agents/issue-tracker.md", dir.display(), r.display());
    assert!(pre(&r, &m, "s1", "Write", "docs/specs/003-novo/spec.md").contains("deny"));
    assert_eq!(bash_cycle(&r, &m, "s1", &cmd, false), "");
    assert_eq!(pre(&r, &m, "s1", "Write", "docs/specs/003-novo/spec.md"), "", "to-spec lida pelo terminal");
    write(&r.join("docs/specs/003-novo/spec.md"), "# spec\n");
    assert_eq!(pre(&r, &m, "s1", "Write", "docs/specs/003-novo/issues/01-x.md"), "");
    // o nome só vale inteiro: `xto-spec/SKILL.md` não é a skill
    let (r2, m2) = tracker_only("p6b");
    let dir2 = m2.parent().unwrap().join("install/skills/engineering");
    write(&dir2.join("xto-spec/SKILL.md"), "outra");
    assert_eq!(bash_cycle(&r2, &m2, "s1", &format!("cd {} && cat xto-spec/SKILL.md", dir2.display()), false), "");
    assert!(pre(&r2, &m2, "s1", "Write", "docs/specs/003-novo/spec.md").contains("deny"));
}

#[test]
fn t2_cat_of_pr_in_delivery_does_not_move_to_closing_only_the_open_pr_does() {
    let (r, m) = (git_repo("t2"), matt_all("t2-m"));
    close(&r, &m);
    assert!(stop_json(&r, &m, "s1", "").contains("pr/SKILL.md"));
    assert_eq!(bash_cycle(&r, &m, "s1", &format!("cat {}", skill_file(&m, "pr")), false), "");
    assert!(stop_json(&r, &m, "s1", "").contains("etapa delivery"));
    open_pr(&r);
    assert!(stop_json(&r, &m, "s1", "").contains("retro/SKILL.md"));
}

#[test]
fn t3_spec_created_by_the_terminal_without_reading_to_spec_is_blocked() {
    let (r, m) = tracker_only("t3");
    let out = bash_cycle(&r, &m, "s1", "mkdir -p docs/specs/003-novo && printf '# spec\\n' > docs/specs/003-novo/spec.md", false);
    assert_bash_unread(&out, "docs/specs/003-novo/spec.md", "to-spec", &m);
}

#[test]
fn t4_first_ticket_by_terminal_needs_to_tickets_and_a_spec_first() {
    let (r, m) = tracker_only("t4");
    // sem spec: bloqueio de ordem
    let out = bash_cycle(&r, &m, "s1", "mkdir -p docs/specs/003-novo/issues && echo '# 01' > docs/specs/003-novo/issues/01-x.md", false);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["decision"], "block");
    let why = v["reason"].as_str().unwrap();
    assert!(why.contains("a spec vem antes dos tickets") && why.contains("docs/specs/003-novo/issues/01-x.md"), "{out}");
    // com spec, sem ler o to-tickets: bloqueio de leitura
    fs::remove_file(r.join("docs/specs/003-novo/issues/01-x.md")).unwrap();
    write(&r.join("docs/specs/003-novo/spec.md"), "# spec\n");
    let out = bash_cycle(&r, &m, "s1", "echo '# 01' > docs/specs/003-novo/issues/01-x.md", false);
    assert_bash_unread(&out, "docs/specs/003-novo/issues/01-x.md", "to-tickets", &m);
    // lido o to-tickets, o primeiro ticket passa; o segundo nunca é o "primeiro"
    fs::remove_file(r.join("docs/specs/003-novo/issues/01-x.md")).unwrap();
    read_skill(&r, &m, "s1", "to-tickets");
    assert_eq!(bash_cycle(&r, &m, "s1", "echo '# 01' > docs/specs/003-novo/issues/01-x.md", false), "");
    assert_eq!(bash_cycle(&r, &m, "s1", "echo '# 02' > docs/specs/003-novo/issues/02-y.md", false), "");
}

#[test]
fn t5_status_change_of_existing_ticket_and_subagent_say_nothing() {
    let (r, m) = (git_repo("t5"), matt_all("t5-m"));
    assert_eq!(bash_cycle(&r, &m, "s1", "sed -i.bak 's/ready-for-agent/resolved/' docs/specs/001-cats-api/issues/01-x.md", false), "");
    let (t, m2) = tracker_only("t5b");
    let cmd = "mkdir -p docs/specs/003-novo && echo '# spec' > docs/specs/003-novo/spec.md";
    assert_eq!(bash_cycle(&t, &m2, "s1", cmd, true), "");
}

#[test]
fn t6_missing_skill_in_terminal_check_warns_instead_of_going_silent() {
    let (r, m) = tracker_only("t6");
    let none = m.parent().unwrap().join("nao-existe.json");
    let out = bash_cycle(&r, &none, "s1", "mkdir -p docs/specs/003-novo && printf '# spec\\n' > docs/specs/003-novo/spec.md", false);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap_or_else(|_| panic!("sem aviso: {out:?}"));
    let h = &v["hookSpecificOutput"];
    assert_eq!(h["hookEventName"], "PostToolUse");
    assert_eq!(
        h["additionalContext"],
        "Ciclo Matt — não achei a skill to-spec instalada (mattpocock-skills); seguindo sem a leitura."
    );
}

#[test]
fn t7_every_demand_with_a_problem_is_reported_in_one_message() {
    let (r, m) = tracker_only("t7");
    let cmd = "mkdir -p docs/specs/005-a docs/specs/004-b && echo s > docs/specs/005-a/spec.md && echo s > docs/specs/004-b/spec.md";
    let v: serde_json::Value = serde_json::from_str(&bash_cycle(&r, &m, "s1", cmd, false)).unwrap();
    assert_eq!(v["decision"], "block");
    let why = v["reason"].as_str().unwrap();
    assert!(why.contains("docs/specs/005-a/spec.md") && why.contains("docs/specs/004-b/spec.md"), "{why}");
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

#[test]
fn u3_closed_tickets_without_implement_spec_stay_in_execution() {
    let (r, m) = (git_repo("u3"), matt_all("u3-m"));
    set_ticket(&r, "resolved");
    assert!(status(&r, &m, "s1").contains("execution"), "{}", status(&r, &m, "s1"));
    let out = stop_json(&r, &m, "s1", "");
    assert!(out.contains("block") && out.contains("implement-spec/SKILL.md"), "{out}");
    // o código do terminal continua barrado enquanto o implement-spec não foi seguido
    track(&r, "src/keep.ts");
    assert_bash_blocked(&bash_cycle(&r, &m, "s1", "echo y > src/a.ts", false), "src/a.ts");
}

#[test]
fn u4_reading_implement_spec_by_any_door_does_not_follow_it_but_a_worktree_agent_does() {
    for (i, door) in ["read", "cat", "skill"].into_iter().enumerate() {
        let (r, m) = (git_repo(&format!("u4{i}")), matt_all(&format!("u4{i}-m")));
        set_ticket(&r, "resolved");
        let file = skill_file(&m, "implement-spec");
        match door {
            "read" => tool(&r, &m, "s1", "Read", &format!(r#"{{"file_path":"{file}"}}"#)),
            "cat" => assert_eq!(bash_cycle(&r, &m, "s1", &format!("cat {file} > /dev/null"), false), ""),
            _ => tool(&r, &m, "s1", "Skill", r#"{"skill":"mattpocock-skills:implement-spec"}"#),
        }
        assert!(status(&r, &m, "s1").contains("execution"), "{door}: ler não é seguir");
        let out = stop_json(&r, &m, "s1", "");
        assert!(out.contains("block") && out.contains("implement-spec/SKILL.md"), "{door}: {out}");
        dispatch_implementer(&r, &m, "s1");
        let out = stop_json(&r, &m, "s1", "");
        assert!(out.contains("block") && out.contains("pr/SKILL.md"), "{door}: {out}");
        assert!(status(&r, &m, "s1").contains("delivery"), "{door}");
    }
}

#[test]
fn u5_implement_spec_followed_with_tickets_still_open_counts_for_the_demand() {
    let (r, m) = (git_repo("u5"), matt_all("u5-m"));
    dispatch_implementer(&r, &m, "s1");
    set_ticket(&r, "resolved");
    assert!(stop_json(&r, &m, "s1", "").contains("pr/SKILL.md"));
    // outra demanda não herda
    add_demand(&r, "002-dogs-api");
    write(&r.join("docs/specs/002-dogs-api/issues/01-x.md"), "Status: done\n");
    post_write(&r, &m, "s2", "002-dogs-api", "");
    assert!(stop_json(&r, &m, "s2", "").contains("implement-spec/SKILL.md"));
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
fn v3_agent_from_a_subagent_does_not_follow() {
    let (r, m) = (git_repo("v3"), matt_all("v3-m"));
    set_ticket(&r, "resolved");
    let p = format!(
        r#"{{"hook_event_name":"PostToolUse","tool_name":"Agent","session_id":"s1","agent_id":"a1","cwd":"{}","tool_input":{{"isolation":"worktree"}}}}"#,
        r.display()
    );
    run(&["hook", "PostToolUse"], &p, &m);
    assert!(status(&r, &m, "s1").contains("execution"));
    dispatch_implementer(&r, &m, "s1");
    assert!(status(&r, &m, "s1").contains("delivery"));
}

#[test]
fn t15_agent_without_isolation_in_execution_follows_implement_spec() {
    for (i, input) in [r#"{"prompt":"x"}"#, r#"{"isolation":"none","prompt":"x"}"#].into_iter().enumerate() {
        let (r, m) = (git_repo(&format!("t15a{i}")), matt_all(&format!("t15a{i}-m")));
        set_ticket(&r, "resolved");
        assert!(status(&r, &m, "s1").contains("execution"));
        tool(&r, &m, "s1", "Agent", input);
        assert!(status(&r, &m, "s1").contains("delivery"), "{}", status(&r, &m, "s1"));
    }
}

#[test]
fn t15_agent_in_the_interview_stage_does_not_follow() {
    let (r, m) = (temp("t15b"), matt_all("t15b-m"));
    write(&r.join("docs/agents/issue-tracker.md"), "# t\n");
    write(&r.join("docs/specs/001-cats-api/notes.md"), "x");
    tool(&r, &m, "s1", "Agent", r#"{"prompt":"x"}"#);
    write(&r.join("docs/specs/001-cats-api/spec.md"), "# spec\n");
    set_ticket(&r, "resolved");
    assert!(status(&r, &m, "s1").contains("execution"), "{}", status(&r, &m, "s1"));
}

#[test]
fn v4_session_bound_to_a_demand_stays_bound_when_creating_another_spec() {
    let (r, m) = (git_repo("v4"), matt_all("v4-m"));
    track(&r, "src/keep.ts");
    post_write(&r, &m, "s1", "001-cats-api", "");
    bash_cycle(&r, &m, "s1", "mkdir -p docs/specs/004-b && echo '# spec' > docs/specs/004-b/spec.md", false);
    assert!(status(&r, &m, "s1").contains("001-cats-api"), "{}", status(&r, &m, "s1"));
}

#[test]
fn v5_hooks_json_post_tool_use_matcher_lists_agent() {
    let hooks = fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../plugins/fc/hooks/hooks.json")).unwrap();
    let v: serde_json::Value = serde_json::from_str(&hooks).unwrap();
    let matcher = v["hooks"]["PostToolUse"][0]["matcher"].as_str().unwrap();
    assert!(matcher.split('|').any(|t| t == "Agent"), "{matcher}");
}

/// O matcher do Claude Code é uma regex; a gramática do `hooks.json` é só `A|B|prefixo.*`, que isto casa por inteiro.
fn matcher_hits(matcher: &str, tool: &str) -> bool {
    matcher.split('|').any(|alt| alt.strip_suffix(".*").map_or(alt == tool, |prefix| tool.starts_with(prefix)))
}

#[test]
fn p4_hooks_json_post_tool_use_matcher_matches_the_graphify_mcp_tools() {
    let hooks = fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../plugins/fc/hooks/hooks.json")).unwrap();
    let v: serde_json::Value = serde_json::from_str(&hooks).unwrap();
    let matcher = v["hooks"]["PostToolUse"][0]["matcher"].as_str().unwrap();
    for tool in ["mcp__graphify__get_neighbors", "mcp__graphify__affected", "Bash", "Agent"] {
        assert!(matcher_hits(matcher, tool), "{tool} não casa com {matcher}");
    }
    assert!(!matcher_hits(matcher, "mcp__outro__get_neighbors"), "{matcher}");
    // e o gancho registra a chamada de verdade (o tool_name que o Claude Code manda)
    let (r, m) = tracker_only("p4-matcher");
    ctx(&r, &m, "UserPromptSubmit", "s1");
    tool(&r, &m, "s1", "mcp__graphify__get_neighbors", "{}");
    assert!(fs::read_to_string(r.join(".git/mattloop/state.json")).unwrap().contains("graph_calls"));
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
    assert!(status(&wt, &m, "s1").contains("closing"), "{}", status(&wt, &m, "s1"));
    write_retro(&r, "001-cats-api");
    let p = serde_json::json!({"hook_event_name": "PostToolUse", "tool_name": "Skill", "session_id": "s1",
        "cwd": wt.display().to_string(), "tool_input": {"skill": "mattpocock-skills:retro"}});
    run(&["hook", "PostToolUse"], &p.to_string(), &m);
    memory_note(&r, &m, "s1");
    assert!(status(&wt, &m, "s1").contains("done"), "{}", status(&wt, &m, "s1"));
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
    let hooks = fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../plugins/fc/hooks/hooks.json")).unwrap();
    let v: serde_json::Value = serde_json::from_str(&hooks).unwrap();
    for e in ["SubagentStart", "SubagentStop"] {
        let c = v["hooks"][e][0]["hooks"][0]["command"].as_str().unwrap();
        assert!(c.ends_with(&format!("hook {e}")), "{c}");
    }
}

#[test]
fn t10_registro_file_cannot_be_written_by_write_edit_bash_or_subagent() {
    let (r, m) = (git_repo("t10-reg"), matt_all("t10-reg-m"));
    let file = format!("{}/.git/mattloop/registry.json", r.display());
    let denied = |out: &str| assert_denied_with(out, &["registry.json", "--save"]);
    denied(&pre(&r, &m, "s1", "Write", &file));
    denied(&pre(&r, &m, "s1", "Edit", ".git/mattloop/registry.json"));
    denied(&pre_as(&r, &m, "s1", "Write", &file, true));
    let bash = |c: &str| pre_json(&r, &m, "s1", "Bash", serde_json::json!({ "command": c }), false);
    denied(&bash("echo '{}' > .git/mattloop/registry.json"));
    denied(&bash("cp /tmp/x \"$(git rev-parse --git-common-dir)/mattloop/registry.json\""));
    // o caminho legítimo e a leitura passam
    assert_eq!(bash("echo '{}' | mattloop registry --save"), "");
    assert_eq!(bash("cat .git/mattloop/registry.json"), "");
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
    // sessão de camada (/fc:flow): livre
    prompt_ctx(&r, &m, "s3", "/fc:scan");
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
