//! Lote 3: skill conta pelo artefato, entrega só com a prova da spec, fechamento audit → retro → memória → dreams,
//! sem Haiku, sessão principal nunca escreve código, fracasso no passo `block`, guardrail sem falso positivo comum.
mod common;
use common::*;
use serde_json::json;

fn skill_call(r: &Path, m: &Path, session: &str, name: &str) {
    tool(r, m, session, "Skill", &format!(r#"{{"skill":"{name}"}}"#));
}

fn read_text(r: &Path, m: &Path, session: &str, name: &str) {
    let path = m.parent().unwrap().join(format!("install/skills/engineering/{name}/SKILL.md"));
    tool(r, m, session, "Read", &format!(r#"{{"file_path":"{}"}}"#, path.display()));
}

// ---- I3: a skill conta quando foi lida (Read ou terminal) ou chamada, e o artefato existe ----

#[test]
fn l3_i3_read_or_cat_or_call_of_the_skill_unlocks_the_spec_write_never_the_absence() {
    let (r, m) = (temp("l3i3a"), matt_all("l3i3a-m"));
    assert!(Command::new("git").args(["init", "-q"]).current_dir(&r).status().unwrap().success());
    write(&r.join("docs/agents/issue-tracker.md"), "# t\n");
    assert_denied(&pre(&r, &m, "s1", "Write", "docs/specs/003-novo/spec.md"), "spec.md", "to-spec");
    read_text(&r, &m, "s1", "to-spec");
    assert_eq!(pre(&r, &m, "s1", "Write", "docs/specs/003-novo/spec.md"), "", "Read do SKILL.md conta");
    // o cat pelo terminal também (outra sessão)
    let cat = format!("cat {}", m.parent().unwrap().join("install/skills/engineering/to-spec/SKILL.md").display());
    assert_denied(&pre(&r, &m, "s2", "Write", "docs/specs/003-novo/spec.md"), "spec.md", "to-spec");
    let _ = bash_cycle(&r, &m, "s2", &cat, false);
    assert_eq!(pre(&r, &m, "s2", "Write", "docs/specs/003-novo/spec.md"), "", "cat do SKILL.md conta");
    // a chamada pela ferramenta Skill continua valendo
    skill_call(&r, &m, "s3", "mattpocock-skills:to-spec");
    assert_eq!(pre(&r, &m, "s3", "Write", "docs/specs/003-novo/spec.md"), "");
}

#[test]
fn l3_i3_reading_to_spec_and_to_tickets_without_the_artifact_does_not_advance() {
    let (r, m) = (temp("l3i3d"), matt_all("l3i3d-m"));
    assert!(Command::new("git").args(["init", "-q"]).current_dir(&r).status().unwrap().success());
    write(&r.join("docs/agents/issue-tracker.md"), "# t\n");
    ctx(&r, &m, "UserPromptSubmit", "s1");
    read_text(&r, &m, "s1", "to-spec");
    assert!(status(&r, &m, "s1").contains("interview"), "{}", status(&r, &m, "s1"));
    write(&r.join("docs/specs/003-novo/spec.md"), "# spec\n");
    read_text(&r, &m, "s1", "to-tickets");
    let st = status(&r, &m, "s1");
    assert!(st.contains("tickets") && !st.contains("execution"), "{st}");
    // o ticket sem Status: não é o artefato do to-tickets
    let f = format!("{}/docs/specs/003-novo/issues/01-a.md", r.display());
    let bad = pre_json(&r, &m, "s1", "Write", json!({"file_path": f, "content": "# 01\n"}), false);
    assert_denied_with(&bad, &["Status:", "01-a.md"]);
    let ok = pre_json(&r, &m, "s1", "Write", json!({"file_path": f, "content": "# 01\n\nStatus: ready-for-agent\n"}), false);
    assert_eq!(ok, "", "lida a skill e com Status: o ticket passa");
}

#[test]
fn l3_i3_a_ticket_file_without_status_is_not_the_to_tickets_artifact() {
    let (r, m) = (temp("l3i3b"), matt_all("l3i3b-m"));
    assert!(Command::new("git").args(["init", "-q"]).current_dir(&r).status().unwrap().success());
    write(&r.join("docs/agents/issue-tracker.md"), "# t\n");
    write(&r.join("docs/specs/003-novo/spec.md"), "# spec\n");
    let f = format!("{}/docs/specs/003-novo/issues/01-a.md", r.display());
    let content = json!({"file_path": f, "content": "# 01\n\nStatus: ready-for-agent\n"});
    assert_denied(&pre_json(&r, &m, "s1", "Write", content.clone(), false), "01-a.md", "to-tickets");
    skill_call(&r, &m, "s1", "mattpocock-skills:to-tickets");
    let bad = pre_json(&r, &m, "s1", "Write", json!({"file_path": f, "content": "# 01\n\nsem estado\n"}), false);
    assert_denied_with(&bad, &["Status:", "01-a.md"]);
    assert_eq!(pre_json(&r, &m, "s1", "Write", content, false), "");
}

#[test]
fn l3_i3_retro_read_without_the_file_does_not_close_read_plus_valid_file_does() {
    let (r, m) = (git_repo("l3i3c"), matt_all("l3i3c-m"));
    close(&r, &m);
    open_pr(&r);
    read_text(&r, &m, "s1", "retro");
    let out = stop_json(&r, &m, "s1", "");
    assert!(out.contains("block") && out.contains("docs/specs/001-cats-api/retro.md"), "lida sem o arquivo não fecha: {out}");
    write_retro(&r, "001-cats-api");
    memory_note(&r, &m, "s1");
    assert_eq!(stop_json(&r, &m, "s1", ""), "");
    assert!(status(&r, &m, "s1").contains("done"));
}

#[test]
fn l3_i3_retro_file_without_reading_or_calling_the_skill_does_not_close() {
    let (r, m) = (git_repo("l3i3e"), matt_all("l3i3e-m"));
    close(&r, &m);
    open_pr(&r);
    write_retro(&r, "001-cats-api");
    let out = stop_json(&r, &m, "s1", "");
    assert!(out.contains("block") && out.contains("retro/SKILL.md"), "{out}");
}

// ---- I5: a entrega só termina com a prova da spec (branch NNN-slug) ----

#[test]
fn l3_i5_calling_the_pr_skill_no_longer_ends_the_delivery() {
    let (r, m) = (git_repo("l3i5a"), matt_all("l3i5a-m"));
    close(&r, &m);
    skill_call(&r, &m, "s1", "mattpocock-skills:pr");
    read_text(&r, &m, "s1", "pr");
    let out = stop_json(&r, &m, "s1", "");
    assert!(out.contains("block") && out.contains("etapa delivery") && out.contains("a entrega não está provada pela spec"), "{out}");
    assert!(status(&r, &m, "s1").contains("delivery"));
    open_pr(&r);
    let out = stop_json(&r, &m, "s1", "");
    assert!(out.contains("etapa closing"), "{out}");
}

// ---- I6: audit → retro → memória → dreams, e o retro.md no formato ----

#[test]
fn l3_i6_closing_order_is_audit_then_retro_then_memory() {
    let (r, m) = (git_repo("l3i6a"), matt_all("l3i6a-m"));
    with_ponytail(&m);
    close(&r, &m);
    open_pr(&r);
    let out = stop_json(&r, &m, "s1", "");
    let (audit, retro, memory) = (out.find("ponytail-audit"), out.find("retro/SKILL.md"), out.find("memória do projeto"));
    assert!(audit.is_some() && retro.is_some() && memory.is_some(), "{out}");
    assert!(audit < retro && retro < memory, "ordem audit → retro → memória: {out}");
    assert!(out.starts_with("{\"decision\":\"block\"") || out.contains("Próximo: siga a skill ponytail-audit"), "o primeiro é o audit: {out}");
}

#[test]
fn l3_i6_retro_file_needs_the_title_and_the_five_sections() {
    let (r, m) = (git_repo("l3i6b"), matt_all("l3i6b-m"));
    close(&r, &m);
    open_pr(&r);
    skill_call(&r, &m, "s1", "mattpocock-skills:retro");
    memory_note(&r, &m, "s1");
    let out = stop_json(&r, &m, "s1", "");
    assert!(out.contains("retro.md") && out.contains("# Retro: 001-cats-api") && out.contains("O que funcionou"), "{out}");
    // título errado
    write(&r.join("docs/specs/001-cats-api/retro.md"), "# Retro\n\n## Resumo\n\n## O que deu errado e por quê\n\n## Mudanças propostas\n\n## Decisões\n\n## O que funcionou\n");
    assert!(stop_json(&r, &m, "s1", "").contains("# Retro: 001-cats-api"));
    // falta uma seção
    write(&r.join("docs/specs/001-cats-api/retro.md"), "# Retro: 001-cats-api\n\n## Resumo\n\n## O que deu errado e por quê\n\n## Mudanças propostas\n\n## Decisões\n");
    let out = stop_json(&r, &m, "s1", "");
    assert!(out.contains("block") && out.contains("O que funcionou"), "{out}");
    write_retro(&r, "001-cats-api");
    assert_eq!(stop_json(&r, &m, "s1", ""), "");
}

#[test]
fn l3_i6_the_closing_text_tells_how_to_write_the_retro() {
    let (r, m) = (git_repo("l3i6c"), matt_all("l3i6c-m"));
    close(&r, &m);
    open_pr(&r);
    let out = stop_json(&r, &m, "s1", "");
    assert!(out.contains("retro.md") && out.contains("caminhos relativos") && out.contains("memória local"), "{out}");
    let skill = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins/fc/skills/cycle/SKILL.md")).unwrap();
    assert!(skill.contains("retro.md") && skill.contains("caminhos relativos") && skill.contains("memória local"), "{skill}");
    assert!(skill.contains("audit → retro → memória → dreams"), "ordem na skill: {skill}");
}

// ---- I10: sem Haiku ----

#[test]
fn l3_i10_the_fc_plugin_never_suggests_haiku() {
    fn walk(d: &Path, hits: &mut Vec<String>) {
        for e in fs::read_dir(d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, hits);
            } else if fs::read_to_string(&p).is_ok_and(|t| t.to_lowercase().contains("haiku")) {
                hits.push(p.display().to_string());
            }
        }
    }
    let mut hits = vec![];
    walk(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins/fc"), &mut hits);
    assert!(hits.is_empty(), "{hits:?}");
    let skill = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins/fc/skills/cycle/SKILL.md")).unwrap();
    assert!(skill.contains("Sonnet"));
}

// ---- I4: a sessão principal nunca escreve código, em nenhuma etapa ----

#[test]
fn l3_i4_main_session_code_is_denied_in_delivery_closing_and_done_but_subagents_write() {
    let (r, m) = (git_repo("l3i4"), matt_all("l3i4-m"));
    close(&r, &m);
    assert!(status(&r, &m, "s1").contains("delivery"));
    assert_denied_with(&pre(&r, &m, "s1", "Write", "src/a.rs"), &["src/a.rs", "implementadores"]);
    open_pr(&r);
    assert!(stop_json(&r, &m, "s1", "").contains("closing"));
    assert_denied_with(&pre(&r, &m, "s1", "Edit", "src/a.rs"), &["src/a.rs"]);
    assert_eq!(pre_as(&r, &m, "s1", "Write", "src/a.rs", true), "", "subagente escreve");
    assert_eq!(pre(&r, &m, "s1", "Write", "docs/notas.md"), "", "documento passa");
    follow_pr_retro_and_memory(&r, &m);
    assert_eq!(stop_json(&r, &m, "s1", ""), "");
    assert!(status(&r, &m, "s1").contains("done"));
    assert_denied_with(&pre(&r, &m, "s1", "Write", "src/a.rs"), &["src/a.rs"]);
}

#[test]
fn l3_i4_terminal_code_in_delivery_is_blocked_after_the_command() {
    let (r, m) = (git_repo("l3i4b"), matt_all("l3i4b-m"));
    close(&r, &m);
    track(&r, "src/x.rs");
    let out = bash_cycle(&r, &m, "s1", "echo 'x' > src/b.rs", false);
    assert_bash_blocked(&out, "src/b.rs");
}

// ---- I7: o passo block esgotado é fracasso, como no teto do Stop ----

const BLOCK_STEP: &str =
    r#"{"version":1,"loop":[{"id":"testes","stage":"delivery","run":{"agent":"qualidade-fc"},"enforce":true,"on_findings":"block"}]}"#;

fn agent_reports(r: &Path, m: &Path, report: &str) -> String {
    let p = json!({
        "hook_event_name": "PostToolUse", "tool_name": "Agent", "session_id": "s1", "cwd": r.display().to_string(),
        "tool_input": {"subagent_type": "qualidade-fc", "prompt": "x"},
        "tool_response": {"content": [{"type": "text", "text": report}]},
    });
    run(&["hook", "PostToolUse"], &p.to_string(), m).1
}

#[test]
fn l3_i7_two_rounds_with_findings_mark_the_demand_as_a_failure() {
    let (r, m) = (git_repo("l3i7"), matt_all("l3i7-m"));
    write(&r.join(".claude/fc.json"), BLOCK_STEP);
    close(&r, &m);
    open_pr(&r);
    let first = agent_reports(&r, &m, "bug em x\nVERDICT: findings");
    assert!(first.contains("volta 1") && !first.contains("considerada fracasso"), "{first}");
    let second = agent_reports(&r, &m, "bug em x\nVERDICT: findings");
    assert!(second.contains("considerada fracasso") && second.contains("cancele e recomece limpo"), "{second}");
    let st = fs::read_to_string(r.join(".git/mattloop/state.json")).unwrap();
    assert!(st.contains("\"failed\"") && st.contains("001-cats-api"), "{st}");
    assert!(status(&r, &m, "s1").contains("FRACASSO"), "{}", status(&r, &m, "s1"));
    let stop = stop_json(&r, &m, "s1", "");
    assert!(stop.contains("considerada fracasso") && !stop.contains("\"block\""), "{stop}");
    assert_denied_with(&pre(&r, &m, "s1", "Write", "docs/specs/001-cats-api/spec.md"), &["fracasso"]);
}

#[test]
fn l3_i7_the_red_baseline_alone_still_only_warns() {
    let (r, m) = (git_repo("l3i7b"), matt_all("l3i7b-m"));
    write(&r.join(".claude/fc.json"), BLOCK_STEP);
    close(&r, &m);
    open_pr(&r);
    let out = agent_reports(&r, &m, "tudo certo\nVERDICT: ok");
    assert!(!out.contains("fracasso"), "{out}");
    let st = fs::read_to_string(r.join(".git/mattloop/state.json")).unwrap_or_default();
    assert!(!st.contains("considerada fracasso") && !st.contains("\"failed\": {\n    \"001"), "{st}");
}

// ---- guardrail sem falso positivo comum ----

#[test]
fn l3_guardrail_env_only_secret_named_variables_count() {
    let (r, m) = tracker_only("l3x1");
    write(
        &r.join(".env"),
        "NODE_ENV=development\nAPP_URL=http://localhost:3000\nLOG_LEVEL=verbose-debug\napi_key=abcd1234efgh\nJWT_SECRET=\"longsecretvalue\"\nDB_PASSWORD=passw0rd-long\nSENTRY_DSN=https://abc@o1.ingest.sentry.io/1\nPRIVATE_THING=privatevalue1\nSTRIPE_TOKEN=short\n",
    );
    let w = |text: &str| pre_json(&r, &m, "s1", "Write", json!({"file_path": format!("{}/docs/a.md", r.display()), "content": text}), false);
    for ok in ["usa development", "em http://localhost:3000", "nível verbose-debug", "tok short"] {
        assert_eq!(w(ok), "", "{ok}");
    }
    for bad in ["k abcd1234efgh", "s longsecretvalue", "p passw0rd-long", "d https://abc@o1.ingest.sentry.io/1", "x privatevalue1"] {
        assert_denied_with(&w(bad), &["achei:"]);
    }
}

#[test]
fn l3_guardrail_ssh_remote_url_is_not_an_email_but_a_real_email_is() {
    let (r, m) = tracker_only("l3x2");
    let w = |text: &str| pre_json(&r, &m, "s1", "Write", json!({"file_path": format!("{}/docs/a.md", r.display()), "content": text}), false);
    assert_eq!(w("git remote add origin git@github.com:dono/repo.git"), "");
    assert_eq!(w("clone git@gitlab.example.com:a/b.git"), "");
    assert_denied_with(&w("fale com fulano@exemplo.com.br"), &["e-mail"]);
    assert_denied_with(&w("fale com agit@exemplo.com"), &["e-mail"]);
}

// ---- 9: sessão sem vínculo com várias demandas abertas ----

fn prompt(r: &Path, m: &Path, session: &str, text: &str) -> String {
    let p = json!({"hook_event_name": "UserPromptSubmit", "session_id": session, "cwd": r.display().to_string(), "prompt": text});
    run(&["hook", "UserPromptSubmit"], &p.to_string(), m).1
}

#[test]
fn l3_9_unbound_session_with_several_open_demands_cannot_write_code() {
    let (r, m) = (git_repo("l3n9"), matt_all("l3n9-m"));
    add_demand(&r, "002-dogs-api");
    let out = prompt(&r, &m, "s9", "implemente o cadastro de gatos");
    assert!(out.contains("mais de uma demanda em aberto"), "{out}");
    assert_denied_with(&pre(&r, &m, "s9", "Write", "src/a.ts"), &["src/a.ts", "mais de uma demanda"]);
    assert_eq!(pre(&r, &m, "s9", "Write", "docs/notas.md"), "");
    assert_eq!(pre_as(&r, &m, "s9", "Write", "src/a.ts", true), "", "subagente livre");
}

// ---- 10: o fracasso impede avançar de verdade ----

fn mark_failed_in_state(r: &Path) {
    let f = r.join(".git/mattloop/state.json");
    let mut v: serde_json::Value = fs::read_to_string(&f).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(json!({}));
    v["failed"] = json!({"001-cats-api": "o ciclo parou"});
    write(&f, &v.to_string());
}

#[test]
fn l3_10_a_failed_demand_is_frozen_for_follow_marks_subagent_code_and_pr_commands() {
    let (r, m) = (git_repo("l3n10"), matt_all("l3n10-m"));
    set_ticket(&r, "resolved");
    mark_failed_in_state(&r);
    dispatch_implementer(&r, &m, "s1");
    let st = fs::read_to_string(r.join(".git/mattloop/state.json")).unwrap();
    assert!(!st.contains("implement-spec"), "nenhum follow em demanda em fracasso: {st}");
    assert_denied_with(&pre_as(&r, &m, "s1", "Write", "src/a.rs", true), &["src/a.rs", "fracasso"]);
    assert_denied_with(&pre(&r, &m, "s1", "Write", "src/a.rs"), &["fracasso"]);
    for cmd in ["gh pr create --fill", "gh pr merge 3 --squash", "cd x && gh pr create"] {
        assert_denied_with(&pre_json(&r, &m, "s1", "Bash", json!({"command": cmd}), false), &["fracasso"]);
        assert_denied_with(&pre_json(&r, &m, "s1", "Bash", json!({"command": cmd}), true), &["fracasso"]);
    }
    assert_eq!(pre_json(&r, &m, "s1", "Bash", json!({"command": "gh pr view"}), false), "");
}

#[test]
fn l3_10_delivery_refuses_a_failed_demand_even_with_an_open_pr() {
    let (r, m) = (git_repo("l3n10b"), matt_all("l3n10b-m"));
    close(&r, &m);
    open_pr(&r);
    assert!(status(&r, &m, "s1").contains("closing"));
    mark_failed_in_state(&r);
    assert!(status(&r, &m, "s1").contains("delivery"), "{}", status(&r, &m, "s1"));
}

// ---- 11: o guardrail olha o conteúdo final ----

fn edit_doc(r: &Path, m: &Path, file: &str, old: &str, new: &str) -> String {
    pre_json(r, m, "s1", "Edit", json!({"file_path": format!("{}/{file}", r.display()), "old_string": old, "new_string": new}), false)
}

#[test]
fn l3_11_split_edits_and_multiedit_fragments_are_checked_by_the_final_content() {
    let (r, m) = tracker_only("l3x11a");
    write(&r.join("docs/a.md"), "contato fulano@exemplo agora\n");
    assert_denied_with(&edit_doc(&r, &m, "docs/a.md", "exemplo", "exemplo.com.br"), &["e-mail"]);
    write(&r.join("docs/b.md"), "fulano@ZZ\n");
    let f = format!("{}/docs/b.md", r.display());
    let edits = json!([{"old_string": "ZZ", "new_string": "exemplo"}, {"old_string": "exemplo", "new_string": "exemplo.com"}]);
    assert_denied_with(&pre_json(&r, &m, "s1", "MultiEdit", json!({"file_path": f, "edits": edits}), false), &["e-mail"]);
    write(&r.join(".env"), "API_KEY=abcd1234efgh\n");
    write(&r.join("docs/c.md"), "tok abcd1234 fim\n");
    assert_denied_with(&edit_doc(&r, &m, "docs/c.md", "abcd1234 fim", "abcd1234efgh"), &[".env"]);
    assert_eq!(edit_doc(&r, &m, "docs/c.md", "fim", "fim ok"), "");
}

#[test]
fn l3_11_machine_path_without_trailing_slash_uppercase_docs_and_jwt() {
    let (r, m) = tracker_only("l3x11b");
    let w = |file: &str, text: &str| pre_json(&r, &m, "s1", "Write", json!({"file_path": format!("{}/{file}", r.display()), "content": text}), false);
    assert_denied_with(&w("docs/a.md", "o dono é /Users/maria"), &["caminho absoluto"]);
    assert_denied_with(&w("docs/a.md", "em /Users/maria."), &["caminho absoluto"]);
    assert_eq!(w("docs/a.md", "rota /home/profile e src/Users/x e a pasta /Users/ sozinha"), "");
    assert_denied_with(&w("Docs/a.md", "fulano@exemplo.com.br"), &["e-mail"]);
    assert_denied_with(&w("DOCS/a.md", "fulano@exemplo.com.br"), &["e-mail"]);
    let jwt = "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV_adQssw5c";
    assert_denied_with(&w("docs/a.md", &format!("Authorization: Bearer {jwt}")), &["JWT"]);
    assert_eq!(w("docs/a.md", "eyJ solto e eyJabc.def"), "");
}

#[test]
fn l3_11_post_tool_use_scans_the_file_on_disk_as_a_net() {
    let (r, m) = tracker_only("l3x11c");
    write(&r.join("docs/a.md"), "veja /Users/maria/x\n");
    let p = json!({"hook_event_name": "PostToolUse", "tool_name": "Write", "session_id": "s1", "cwd": r.display().to_string(),
        "tool_input": {"file_path": format!("{}/docs/a.md", r.display()), "content": "ok"}});
    let out = run(&["hook", "PostToolUse"], &p.to_string(), &m).1;
    assert!(out.contains("\"block\"") && out.contains("docs/a.md") && out.contains("caminho absoluto"), "{out}");
    let p2 = json!({"hook_event_name": "PostToolUse", "tool_name": "Edit", "session_id": "s1", "agent_id": "a1", "cwd": r.display().to_string(),
        "tool_input": {"file_path": format!("{}/docs/a.md", r.display()), "old_string": "a", "new_string": "b"}});
    assert!(run(&["hook", "PostToolUse"], &p2.to_string(), &m).1.contains("\"block\""), "subagente também");
    write(&r.join("docs/a.md"), "limpo\n");
    assert_eq!(run(&["hook", "PostToolUse"], &p.to_string(), &m).1, "");
}

#[test]
fn l3_11_delivery_refuses_the_pr_while_docs_hold_an_exposure() {
    let (r, m) = (git_repo("l3x11d"), matt_all("l3x11d-m"));
    close(&r, &m);
    open_pr(&r);
    write(&r.join("docs/leak.md"), "fale com fulano@exemplo.com.br\n");
    let out = stop_json(&r, &m, "s1", "");
    assert!(out.contains("etapa delivery") && out.contains("docs/leak.md") && out.contains("e-mail"), "{out}");
    assert!(status(&r, &m, "s1").contains("delivery"));
    fs::remove_file(r.join("docs/leak.md")).unwrap();
    assert!(stop_json(&r, &m, "s1", "").contains("etapa closing"));
}
