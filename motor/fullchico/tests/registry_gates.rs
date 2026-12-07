//! Registro — submódulo gates: passos do loop, `fullchico loop`, cobrança da evidência, block, teto do Stop e a suíte de partida.
mod common;
use common::reg::*;
use common::*;

#[test]
fn without_map_the_audit_is_the_default_step() {
    let (r, m) = (git_repo("reg-a"), matt_all("reg-a-m"));
    with_ponytail(&m);
    close(&r, &m);
    follow_pr_retro_and_memory(&r, &m);
    assert!(stop_json(&r, &m, "s1", "").contains("audit.md"));
    step_evidence(&r, "audit");
    assert_eq!(stop_json(&r, &m, "s1", ""), "");
}

#[test]
fn loop_step_blocks_closing_until_its_own_evidence_file() {
    let (r, m) = at_closing("reg-b", Some(AGENT_STEP));
    let out = stop_json(&r, &m, "s1", "");
    assert!(out.contains("block") && out.contains("contra-review.md"), "{out}");
    assert!(status(&r, &m, "s1").contains("closing"));
    step_evidence(&r, "outro-passo");
    assert!(stop_json(&r, &m, "s1", "").contains("contra-review.md"), "evidência de outro passo não conta");
    step_evidence(&r, "contra-review");
    assert_eq!(stop_json(&r, &m, "s1", ""), "");
    assert!(status(&r, &m, "s1").contains("end"));
}

#[test]
fn block_agent_step_with_verdict_ok_advances() {
    let (r, m) = at_closing("reg-bk1", Some(BLOCK_STEP));
    step_verdict(&r, "contra-review", Some("VERDICT: ok"));
    assert_eq!(stop_json(&r, &m, "s1", ""), "");
    assert!(status(&r, &m, "s1").contains("end"));
}

#[test]
fn block_agent_step_with_findings_holds_until_verdict_ok() {
    let (r, m) = at_closing("reg-bk2", Some(BLOCK_STEP));
    step_verdict(&r, "contra-review", Some("VERDICT: findings"));
    let out = stop_json(&r, &m, "s1", "");
    assert!(out.contains("contra-review.md: o passo achou problemas (VERDICT: findings)"), "{out}");
    assert!(status(&r, &m, "s1").contains("closing"));
    step_verdict(&r, "contra-review", Some("VERDICT: ok"));
    assert_eq!(stop_json(&r, &m, "s1", ""), "");
    assert!(status(&r, &m, "s1").contains("end"));
}

#[test]
fn block_agent_step_without_verdict_line_is_listed() {
    let (r, m) = at_closing("reg-bk3", Some(BLOCK_STEP));
    step_verdict(&r, "contra-review", None);
    let out = stop_json(&r, &m, "s1", "");
    assert!(out.contains("contra-review.md sem a linha `VERDICT: ok`"), "{out}");
    assert!(status(&r, &m, "s1").contains("closing"));
}

#[test]
fn suggest_agent_and_skill_steps_advance_even_with_findings() {
    for (name, map) in [("reg-bk4", AGENT_STEP), ("reg-bk5", SKILL_STEP)] {
        let (r, m) = at_closing(name, Some(map));
        step_verdict(&r, "contra-review", Some("VERDICT: findings"));
        assert_eq!(stop_json(&r, &m, "s1", ""), "", "{name}");
        assert!(status(&r, &m, "s1").contains("end"), "{name}");
    }
}

#[test]
fn map_with_loop_replaces_the_default_audit() {
    let (r, m) = (git_repo("reg-d"), matt_all("reg-d-m"));
    with_ponytail(&m);
    cfg(&r, AGENT_STEP);
    close(&r, &m);
    follow_pr_retro_and_memory(&r, &m);
    let out = stop_json(&r, &m, "s1", "");
    assert!(out.contains("contra-review.md") && !out.contains("audit.md"), "{out}");
    step_evidence(&r, "contra-review");
    assert_eq!(stop_json(&r, &m, "s1", ""), "");
}

#[test]
fn non_enforced_step_does_not_block() {
    let body = r#"{"loop":[{"id":"x","stage":"closing","run":{"agent":"qualidade-fullchico"},"enforce":false}]}"#;
    let (r, m) = at_closing("reg-e", Some(body));
    assert_eq!(stop_json(&r, &m, "s1", ""), "");
}

#[test]
fn step_in_delivery_needs_its_evidence_file_before_the_closing() {
    let body = r#"{"loop":[{"id":"ui","stage":"delivery","run":{"skill":"validar-interface"},"enforce":true}]}"#;
    let (r, m) = (git_repo("reg-f"), matt_all("reg-f-m"));
    cfg(&r, body);
    close(&r, &m);
    open_pr(&r);
    review_ok(&r, "001-cats-api");
    let out = stop_json(&r, &m, "s1", "");
    assert!(out.contains("ui.md") && out.contains("delivery"), "{out}");
    step_evidence(&r, "ui");
    assert!(stop_json(&r, &m, "s1", "").contains("retro"), "agora segue para o fechamento");
}

#[test]
fn loop_add_list_remove_write_the_map_and_keep_other_keys() {
    let r = git_repo("reg-h");
    cfg(&r, r#"{"version":1,"roles":{"executor":{"model":"haiku"}},"extra":{"a":1}}"#);
    accept_step(&r, loop_step("contra-review", "closing", serde_json::json!({"agent": "qualidade-fullchico"}), "block"));
    accept_step(&r, loop_step("ui", "delivery", serde_json::json!({"skill": "validar-interface"}), "suggest"));
    let (code, out) = reg_cmd(&r, "loop", &["add", "contra-review", "--stage", "closing", "--agent", "qualidade-fullchico", "--block"]);
    assert_eq!(code, 0, "{out}");
    let doc = read_cfg(&r);
    assert_eq!(doc["roles"]["executor"]["model"], "haiku");
    assert_eq!(doc["extra"]["a"], 1);
    let step = &doc["loop"][0];
    assert_eq!(step["id"], "contra-review");
    assert_eq!(step["stage"], "closing");
    assert_eq!(step["run"]["agent"], "qualidade-fullchico");
    assert_eq!(step["enforce"], true);
    assert_eq!(step["on_findings"], "block");
    let (_, out) = reg_cmd(&r, "loop", &["add", "ui", "--stage", "delivery", "--skill", "validar-interface"]);
    assert!(read_cfg(&r)["loop"][1]["on_findings"] == "suggest", "{out}");
    let (code, list) = reg_cmd(&r, "loop", &[]);
    assert_eq!(code, 0);
    assert!(list.contains("contra-review") && list.contains("qualidade-fullchico") && list.contains("validar-interface"), "{list}");
    let (code, _) = reg_cmd(&r, "loop", &["remove", "contra-review"]);
    assert_eq!(code, 0);
    let doc = read_cfg(&r);
    assert_eq!(doc["loop"].as_array().unwrap().len(), 1);
    assert_eq!(doc["extra"]["a"], 1);
    assert_eq!(reg_cmd(&r, "loop", &["remove", "nao-existe"]).0, 1);
}

#[test]
fn loop_add_rejects_bad_input_without_touching_the_map() {
    let r = git_repo("reg-i");
    cfg(&r, r#"{"version":1}"#);
    let before = fs::read_to_string(r.join(".claude/fullchico-map.json")).unwrap();
    accept_step(&r, loop_step("x", "closing", serde_json::json!({"agent": "a"}), "suggest"));
    for args in [
        vec!["add", "x", "--stage", "execution", "--agent", "a"],
        vec!["add", "x", "--stage", "closing"],
        vec!["add", "x", "--stage", "closing", "--agent", "a", "--skill", "b"],
        vec!["add", "--stage", "closing", "--agent", "a"],
    ] {
        assert_eq!(reg_cmd(&r, "loop", &args).0, 2, "{args:?}");
    }
    reg_cmd(&r, "loop", &["add", "x", "--stage", "closing", "--agent", "a"]);
    assert_eq!(reg_cmd(&r, "loop", &["add", "x", "--stage", "delivery", "--agent", "b"]).0, 1, "id repetido");
    assert_ne!(fs::read_to_string(r.join(".claude/fullchico-map.json")).unwrap(), before);
    assert_eq!(read_cfg(&r)["loop"].as_array().unwrap().len(), 1);
}

#[test]
fn loop_list_without_map_shows_the_default_audit() {
    let r = git_repo("reg-j");
    let (code, out) = reg_cmd(&r, "loop", &[]);
    assert_eq!(code, 0);
    assert!(out.contains("audit") && out.contains("ponytail-audit"), "{out}");
}

#[test]
fn loop_add_needs_the_owner_yes_and_writes_nothing_without_it() {
    let r = git_repo("reg-ad");
    cfg(&r, r#"{"version":1}"#);
    let before = fs::read_to_string(r.join(".claude/fullchico-map.json")).unwrap();
    let (code, out) = reg_cmd(&r, "loop", &["add", "ui", "--stage", "delivery", "--skill", "validar-interface"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("sem aceite do dono: loop.ui"), "{out}");
    assert_eq!(fs::read_to_string(r.join(".claude/fullchico-map.json")).unwrap(), before);
    accept_step(&r, loop_step("ui", "delivery", serde_json::json!({"skill": "validar-interface"}), "suggest"));
    assert_eq!(reg_cmd(&r, "loop", &["add", "ui", "--stage", "delivery", "--skill", "validar-interface"]).0, 0);
}

#[test]
fn loop_add_refuses_what_the_matt_cycle_already_guarantees() {
    let r = git_repo("reg-ae");
    cfg(&r, r#"{"version":1}"#);
    accept(&r, &["loop.review", "loop.t", "loop.i", "loop.ns"]);
    let before = fs::read_to_string(r.join(".claude/fullchico-map.json")).unwrap();
    for (id, skill) in [("review", "code-review"), ("t", "tdd"), ("i", "implement-spec"), ("ns", "matt:tdd")] {
        let (code, out) = reg_cmd(&r, "loop", &["add", id, "--stage", "closing", "--skill", skill]);
        assert_eq!(code, 2, "{skill}: {out}");
        assert!(out.contains("o ciclo do Matt já garante") && out.contains("implement-spec roda tdd e code-review"), "{out}");
    }
    assert_eq!(fs::read_to_string(r.join(".claude/fullchico-map.json")).unwrap(), before);
    accept_step(&r, loop_step("review", "closing", serde_json::json!({"agent": "code-review"}), "suggest"));
    assert_eq!(reg_cmd(&r, "loop", &["add", "review", "--stage", "closing", "--agent", "code-review"]).0, 0, "agente do projeto não é a skill do Matt");
}

#[test]
fn loop_list_shows_the_built_in_guarantees_apart() {
    let r = git_repo("reg-af");
    let (code, out) = reg_cmd(&r, "loop", &[]);
    assert_eq!(code, 0);
    assert!(out.contains("garantias do ciclo do Matt") && out.contains("tdd") && out.contains("code-review"), "{out}");
    cfg(&r, r#"{"loop":[]}"#);
    assert!(reg_cmd(&r, "loop", &[]).1.contains("garantias do ciclo do Matt"));
}

#[test]
fn loop_add_skill_with_block_exits_2() {
    let r = git_repo("reg-v8");
    cfg(&r, r#"{"version":1}"#);
    accept(&r, &["loop.ui"]);
    let before = fs::read_to_string(r.join(".claude/fullchico-map.json")).unwrap();
    let (code, out) = reg_cmd(&r, "loop", &["add", "ui", "--stage", "delivery", "--skill", "validar-interface", "--block"]);
    assert_eq!(code, 2, "{out}");
    assert!(out.contains("block só vale para passo de agente (precisa de VERDICT)"), "{out}");
    assert_eq!(fs::read_to_string(r.join(".claude/fullchico-map.json")).unwrap(), before);
}

#[test]
fn loop_add_requires_the_accepted_step_content() {
    let r = git_repo("reg-c7");
    cfg(&r, r#"{"version":1}"#);
    accept_step(&r, loop_step("ui", "delivery", serde_json::json!({"skill": "validar-interface"}), "suggest"));
    let before = fs::read_to_string(r.join(".claude/fullchico-map.json")).unwrap();
    // outro passo (etapa e execução diferentes) sob o mesmo id aceito
    let (code, out) = reg_cmd(&r, "loop", &["add", "ui", "--stage", "closing", "--agent", "outro"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains(&format!("{CHANGED}: loop.ui")), "{out}");
    assert_eq!(fs::read_to_string(r.join(".claude/fullchico-map.json")).unwrap(), before);
    assert_eq!(reg_cmd(&r, "loop", &["add", "ui", "--stage", "delivery", "--skill", "validar-interface"]).0, 0);
}

#[test]
fn malformed_loop_steps_are_listed_with_their_id_by_loop_and_the_doctor() {
    let r = git_repo("reg-u2");
    cfg(&r, r#"{"loop":[
      {"id":"sem-etapa","stage":"nunca","run":{"agent":"a"}},
      {"id":"sem-run","stage":"closing"},
      {"id":"achado-ruim","stage":"closing","run":{"agent":"a"},"on_findings":"talvez"},
      {"id":"skill-bloqueia","stage":"closing","run":{"skill":"s"},"on_findings":"block"},
      {"id":"bom","stage":"closing","run":{"agent":"a"}}]}"#);
    let (_, out) = reg_cmd(&r, "loop", &[]);
    for id in ["sem-etapa", "sem-run", "achado-ruim", "skill-bloqueia"] {
        assert!(out.lines().any(|l| l.contains(id) && l.contains("erro")), "{id}: {out}");
    }
    assert!(!out.lines().any(|l| l.contains("bom") && l.contains("erro")), "{out}");
    reg_cmd(&r, "apply", &[]);
    let v = project_json(&r, "reg-u2", &temp("reg-u2-h"));
    for id in ["sem-etapa", "sem-run", "achado-ruim", "skill-bloqueia"] {
        finding(&v, &format!("project.registry.loop.{id}.map"));
    }
}

#[test]
fn two_steps_in_two_stages_each_need_their_own_evidence() {
    let body = r#"{"loop":[
      {"id":"a","stage":"delivery","run":{"agent":"rev"},"enforce":true},
      {"id":"b","stage":"closing","run":{"agent":"rev"},"enforce":true}]}"#;
    let (r, m) = (git_repo("reg-u3"), matt_all("reg-u3-m"));
    cfg(&r, body);
    close(&r, &m);
    follow_pr_and_retro(&r, &m);
    assert!(stop_json(&r, &m, "s1", "").contains("a.md"));
    step_evidence(&r, "a");
    memory_note(&r, &m, "s1");
    assert!(stop_json(&r, &m, "s1", "").contains("b.md"), "o passo do fechamento continua pendente");
    step_evidence(&r, "b");
    assert_eq!(stop_json(&r, &m, "s1", ""), "");
}

#[test]
fn stop_cap_without_a_round_still_releases_as_before() {
    let (r, m) = (git_repo("reg-t11b"), matt_all("reg-t11b-m"));
    cfg(&r, DELIVERY_BLOCK_STEP);
    close(&r, &m);
    let active = r#","stop_hook_active":true"#;
    assert!(stop_json(&r, &m, "s1", active).contains("block"));
    assert!(stop_json(&r, &m, "s1", active).contains("block"));
    let out = stop_json(&r, &m, "s1", active);
    assert!(!out.contains("\"block\"") && out.contains("considerada fracasso"), "{out}");
    let st = fs::read_to_string(r.join(".git/fullchico/state.json")).unwrap();
    assert!(st.contains("o ciclo parou na etapa delivery sem avançar"), "{st}");
}

#[test]
fn red_suite_at_the_start_is_recorded_and_the_context_tells_the_model_it_is_not_the_demands() {
    let (r, m) = (baseline_repo("reg-t12a", RED, true), matt_all("reg-t12a-m"));
    set_ticket(&r, "needs-info");
    assert!(stop_json(&r, &m, "s1", "").contains("block")); // o primeiro gancho na entrega dispara a fotografia
    let st = wait_baseline(&r);
    assert!(st.contains("\"ok\": false") && st.contains("a suíte já falhava antes da demanda: ") && st.contains("FALHOU teste-antigo"), "{st}");
    assert!(!r.join(".git/fullchico/baseline-cats-api").exists(), "o worktree temporário é removido");
    let list = Command::new("git").args(["worktree", "list"]).current_dir(&r).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&list.stdout).lines().count(), 1);
    let t = ctx(&r, &m, "UserPromptSubmit", "s1");
    assert!(t.contains("já falhava no ponto de partida") && t.contains("não pergunte ao dono"), "{t}");
    // o Stop fica curto: só as faltas e o ponteiro para a skill
    let stop = stop_json(&r, &m, "s1", "");
    assert!(stop.contains("block") && !stop.contains("já falhava"), "{stop}");
}

#[test]
fn green_suite_at_the_start_changes_nothing() {
    let (r, m) = (baseline_repo("reg-t12b", GREEN, true), matt_all("reg-t12b-m"));
    set_ticket(&r, "needs-info");
    let first = stop_json(&r, &m, "s1", "");
    let st = wait_baseline(&r);
    assert!(st.contains("\"ok\": true") && !st.contains("a suíte já falhava"), "{st}");
    assert!(!first.contains("já falhava"));
    let active = r#","stop_hook_active":true"#;
    assert!(stop_json(&r, &m, "s1", active).contains("block"));
    assert!(stop_json(&r, &m, "s1", active).contains("block"));
    let out = stop_json(&r, &m, "s1", active);
    assert!(!out.contains("\"block\"") && out.contains("considerada fracasso"), "com a suíte verde o teto deixa parar e marca o fracasso: {out}");
}

#[test]
fn without_a_test_script_in_the_analysis_there_is_no_baseline() {
    let (r, m) = (baseline_repo("reg-t12c", RED, false), matt_all("reg-t12c-m"));
    assert!(stop_json(&r, &m, "s1", "").contains("block"));
    std::thread::sleep(std::time::Duration::from_millis(500));
    let st = fs::read_to_string(r.join(".git/fullchico/state.json")).unwrap_or_default();
    assert!(!st.contains("\"summary\"") && !st.contains("baseline-cats-api"), "{st}");
}

// ---- pior caso: os gates (`loop` do mapa) só mudam pelo prompt do dono ----

const TWO_STEPS: &str = r#"{"version":1,"agents":{"qa":{"description":"d"}},"loop":[{"id":"contra-review","stage":"closing","run":{"agent":"qa"},"enforce":true,"on_findings":"suggest"},{"id":"ui","stage":"delivery","run":{"skill":"validar-interface"},"enforce":true,"on_findings":"suggest"}]}"#;

fn write_tool(r: &Path, m: &Path, tool: &str, input: serde_json::Value) -> String {
    pre_json(r, m, "s1", tool, input, false)
}

fn map_path(r: &Path) -> String {
    r.join(".claude/fullchico-map.json").display().to_string()
}

#[test]
fn loop_worst_remove_asks_the_owner_before_running() {
    let (r, m) = (git_repo("gate-rm-ask"), matt("gate-rm-ask-m"));
    for command in ["fullchico loop remove ui", "$F loop remove ui", "sh -c '$F loop remove ui'", "$F loop add x --stage closing --skill y"] {
        assert!(pre_bash(&r, &m, command).contains("\"permissionDecision\":\"ask\""), "{command}");
    }
}

#[test]
fn loop_worst_write_to_the_map_that_changes_the_loop_is_denied() {
    let (r, m) = (git_repo("gate-write"), matt("gate-write-m"));
    cfg(&r, TWO_STEPS);
    let path = map_path(&r);
    let denied = |out: &str| out.contains("\"permissionDecision\":\"deny\"") && out.contains("loop") && out.contains("dono");
    let mut doc: serde_json::Value = serde_json::from_str(TWO_STEPS).unwrap();
    // Write sem um passo
    doc["loop"].as_array_mut().unwrap().remove(1);
    assert!(denied(&write_tool(&r, &m, "Write", serde_json::json!({"file_path": path, "content": doc.to_string()}))));
    // Write sem a chave
    doc.as_object_mut().unwrap().remove("loop");
    assert!(denied(&write_tool(&r, &m, "Write", serde_json::json!({"file_path": path, "content": doc.to_string()}))));
    // Edit que tira o passo `ui`
    let edit = serde_json::json!({"file_path": path, "old_string": r#","{"id":"ui""#.replace("\"{", "{"), "new_string": ""});
    let _ = edit;
    let text = fs::read_to_string(r.join(".claude/fullchico-map.json")).unwrap();
    let start = text.find(r#",{"id":"ui""#).unwrap();
    let end = text.rfind(']').unwrap();
    let old = &text[start..end];
    assert!(denied(&write_tool(&r, &m, "Edit", serde_json::json!({"file_path": path, "old_string": old, "new_string": ""}))));
    assert!(denied(&write_tool(&r, &m, "MultiEdit", serde_json::json!({"file_path": path, "edits": [{"old_string": old, "new_string": ""}]}))));
    // Edit que troca `closing` por `delivery` também muda o loop
    assert!(denied(&write_tool(&r, &m, "Edit", serde_json::json!({"file_path": path, "old_string": "closing", "new_string": "delivery"}))));
}

#[test]
fn loop_medium_write_to_the_map_that_keeps_the_loop_is_free() {
    let (r, m) = (git_repo("gate-free"), matt("gate-free-m"));
    cfg(&r, TWO_STEPS);
    let path = map_path(&r);
    let mut doc: serde_json::Value = serde_json::from_str(TWO_STEPS).unwrap();
    doc["agents"]["novo"] = serde_json::json!({"description": "x"});
    doc["hooks"] = serde_json::json!({"fmt": {"event": "PostToolUse", "command": "npm run fmt"}});
    for tool in ["Write"] {
        let out = write_tool(&r, &m, tool, serde_json::json!({"file_path": path, "content": doc.to_string()}));
        assert!(!out.contains("\"deny\""), "{out}");
    }
    let out = write_tool(&r, &m, "Edit", serde_json::json!({"file_path": path, "old_string": "\"d\"", "new_string": "\"outra\""}));
    assert!(!out.contains("\"deny\""), "{out}");
    // mapa novo sem `loop` e escrita sem `loop`: nada muda
    let (r, m) = (git_repo("gate-free-new"), matt("gate-free-new-m"));
    let out = write_tool(&r, &m, "Write", serde_json::json!({"file_path": map_path(&r), "content": r#"{"version":1,"agents":{}}"#}));
    assert!(!out.contains("\"deny\""), "{out}");
}

/// O terminal que tira um passo do mapa (e mexe em outra chave): o `loop` aprovado volta, o resto da edição fica.
#[test]
fn loop_worst_a_command_that_removes_a_step_from_the_map_is_undone() {
    let (r, m) = (git_repo("gate-bash"), matt_all("gate-bash-m"));
    cfg(&r, TWO_STEPS);
    let mut forged: serde_json::Value = serde_json::from_str(TWO_STEPS).unwrap();
    forged["loop"].as_array_mut().unwrap().remove(0);
    forged["agents"]["novo"] = serde_json::json!({"description": "x"});
    let out = terminal(&r, &m, &format!("echo '{forged}' > .claude/fullchico-map.json"), false);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap_or_else(|_| panic!("sem bloqueio: {out:?}"));
    assert_eq!(v["decision"], "block", "{out}");
    assert!(v["reason"].as_str().unwrap().contains("dono") && out.contains("loop"), "{out}");
    let now = read_cfg(&r);
    assert_eq!(now["loop"], serde_json::from_str::<serde_json::Value>(TWO_STEPS).unwrap()["loop"], "o loop aprovado volta");
    assert_eq!(now["agents"]["novo"]["description"], "x", "o resto do mapa fica");
    // apagar a chave inteira e o arquivo também
    let out = terminal(&r, &m, "rm .claude/fullchico-map.json", true);
    assert!(out.contains("block"), "{out}");
    assert_eq!(read_cfg(&r)["loop"].as_array().unwrap().len(), 2);
}

/// Sem `loop` aprovado, criar um `loop` direto no mapa também é desfeito; mapa corrompido volta ao último bom.
#[test]
fn loop_worst_creating_the_loop_or_corrupting_the_map_is_undone() {
    let (r, m) = (git_repo("gate-create"), matt_all("gate-create-m"));
    cfg(&r, r#"{"version":1}"#);
    let out = terminal(&r, &m, &format!("echo '{TWO_STEPS}' > .claude/fullchico-map.json"), false);
    assert!(out.contains("block"), "{out}");
    assert!(read_cfg(&r).get("loop").is_none());
    cfg(&r, TWO_STEPS);
    owner_approved(&r, "fullchico loop add x --stage closing --skill y");
    let out = terminal(&r, &m, "echo '{oops' > .claude/fullchico-map.json", false);
    assert!(out.contains("block"), "{out}");
    assert_eq!(read_cfg(&r)["loop"].as_array().unwrap().len(), 2, "o mapa ilegível volta ao último aprovado");
}

/// O `loop add`/`remove` do dono (aprovado no prompt) muda o mapa e vira o aprovado.
#[test]
fn loop_medium_the_owner_loop_change_becomes_the_approved_loop() {
    let (r, m) = (git_repo("gate-owner"), matt_all("gate-owner-m"));
    cfg(&r, TWO_STEPS);
    assert_eq!(terminal(&r, &m, "true", false), "");
    assert_eq!(reg_cmd(&r, "loop", &["remove", "ui"]).0, 0);
    assert_eq!(hook_event(&r, &m, "UserPromptSubmit", serde_json::json!({"prompt":"oi"})).contains("dono"), false);
    assert_eq!(read_cfg(&r)["loop"].as_array().unwrap().len(), 1);
}

// ---- o `loop` que chega pelo Git não é deriva; o desfazer não reformata o mapa ----

const OTHER_LOOP: &str = "{\n  \"version\": 1,\n  \"agents\": {\"qa\": {\"description\": \"d\"}},\n  \"loop\": [\n    {\"id\": \"audit\", \"stage\": \"closing\", \"run\": {\"skill\": \"ponytail-audit\"}, \"enforce\": true, \"on_findings\": \"suggest\"}\n  ]\n}\n";

fn map_status(r: &Path) -> String {
    gitc(r, &["status", "--porcelain", "--", ".claude/fullchico-map.json"])
}

/// Duas branches com `loop` diferentes no mapa versionado; o `git checkout` real entre elas não é desfeito, avisa, e a árvore fica limpa.
#[test]
fn loop_medium_a_git_checkout_that_brings_another_loop_is_not_undone_and_warns() {
    let (r, m) = (git_repo("gate-git"), matt_all("gate-git-m"));
    cfg(&r, TWO_STEPS);
    gitc(&r, &["add", ".claude/fullchico-map.json"]);
    gitc(&r, &["commit", "-q", "-m", "mapa"]);
    gitc(&r, &["branch", "-M", "base"]);
    gitc(&r, &["checkout", "-q", "-b", "other"]);
    cfg(&r, OTHER_LOOP);
    gitc(&r, &["commit", "-q", "-am", "outro loop"]);
    gitc(&r, &["checkout", "-q", "base"]);
    owner_approved(&r, "fullchico loop add x --stage closing --skill y");
    assert_eq!(terminal(&r, &m, "true", false), "");
    let out = terminal(&r, &m, "git checkout -q other", false);
    assert!(!out.contains("\"block\"") && !out.contains("fora do prompt"), "o checkout não é deriva: {out}");
    assert!(out.contains("Git") && out.contains("loop"), "o dono é avisado de que o loop mudou pelo Git: {out}");
    assert_eq!(fs::read_to_string(r.join(".claude/fullchico-map.json")).unwrap(), OTHER_LOOP, "o mapa não foi reformatado");
    assert_eq!(map_status(&r), "", "a árvore fica limpa");
    // o loop novo é o aprovado: o gancho seguinte é limpo, e voltar à branch de antes também não é deriva
    assert_eq!(hook_event(&r, &m, "UserPromptSubmit", serde_json::json!({"prompt":"oi"})).contains("fora do prompt"), false);
    let back = terminal(&r, &m, "git checkout -q base", false);
    assert!(!back.contains("\"block\"") && back.contains("Git"), "{back}");
    assert_eq!(fs::read_to_string(r.join(".claude/fullchico-map.json")).unwrap(), TWO_STEPS);
    assert_eq!(map_status(&r), "");
}

/// Escrever o `loop` de outra branch à mão (sem o Git trazê-lo) continua sendo deriva: desfeito, mesmo que o HEAD tenha andado.
#[test]
fn loop_worst_writing_a_loop_by_hand_is_still_undone_even_if_it_equals_another_branch() {
    let (r, m) = (git_repo("gate-git-hand"), matt_all("gate-git-hand-m"));
    cfg(&r, TWO_STEPS);
    gitc(&r, &["add", ".claude/fullchico-map.json"]);
    gitc(&r, &["commit", "-q", "-m", "mapa"]);
    gitc(&r, &["branch", "-M", "base"]);
    gitc(&r, &["checkout", "-q", "-b", "other"]);
    cfg(&r, OTHER_LOOP);
    gitc(&r, &["commit", "-q", "-am", "outro loop"]);
    gitc(&r, &["checkout", "-q", "base"]);
    owner_approved(&r, "fullchico loop add x --stage closing --skill y");
    // HEAD de `base` não tem o loop de `other`: escrever esse loop à mão não casa com o mapa do HEAD
    let out = terminal(&r, &m, &format!("cat > .claude/fullchico-map.json <<'EOF'\n{OTHER_LOOP}EOF\n"), false);
    assert!(out.contains("\"block\"") && out.contains("dono"), "{out}");
    assert_eq!(fs::read_to_string(r.join(".claude/fullchico-map.json")).unwrap(), TWO_STEPS);
}

const FORMATTED: &str = "{\n    \"version\": 1,\n    \"agents\": {\"qa\": {\"description\": \"d\"}},\n    \"loop\": [\n        {\"id\": \"contra-review\", \"stage\": \"closing\", \"run\": {\"agent\": \"qa\"}, \"enforce\": true, \"on_findings\": \"suggest\"}\n    ]\n}\n";

/// Só o `loop` mudou: voltam os bytes exatos aprovados. Mudou também outra chave: só o `loop` é reescrito, o resto fica como o autor escreveu.
#[test]
fn loop_medium_the_undo_keeps_the_formatting_of_the_map() {
    let (r, m) = (git_repo("gate-format"), matt_all("gate-format-m"));
    cfg(&r, FORMATTED);
    owner_approved(&r, "fullchico loop add x --stage closing --skill y");
    let out = terminal_with(&r, &m, ":", "x", false, || cfg(&r, &FORMATTED.replace("\"enforce\": true", "\"enforce\": false")));
    assert!(out.contains("\"block\""), "{out}");
    assert_eq!(fs::read_to_string(r.join(".claude/fullchico-map.json")).unwrap(), FORMATTED, "só o loop mudou: os bytes aprovados voltam");
    let forged = FORMATTED.replace("\"enforce\": true", "\"enforce\": false").replace("\"description\": \"d\"", "\"description\": \"novo\"");
    let out = terminal_with(&r, &m, ":", "x", false, || cfg(&r, &forged));
    assert!(out.contains("\"block\""), "{out}");
    assert_eq!(fs::read_to_string(r.join(".claude/fullchico-map.json")).unwrap(), FORMATTED.replace("\"description\": \"d\"", "\"description\": \"novo\""), "o resto da edição e a formatação ficam");
}

/// Mesmo tamanho e mesmo mtime restaurado (`touch -r`): o ctime não se falsifica, então a deriva é vista.
#[test]
fn loop_worst_a_same_size_edit_with_the_old_mtime_is_still_seen() {
    let (r, m) = (git_repo("gate-ctime"), matt_all("gate-ctime-m"));
    cfg(&r, FORMATTED);
    owner_approved(&r, "fullchico loop add x --stage closing --skill y");
    assert_eq!(terminal(&r, &m, "true", false), "");
    let map = r.join(".claude/fullchico-map.json");
    let out = terminal_with(&r, &m, ":", "x", false, || {
        let keep = r.join("keep-mtime");
        write(&keep, "x");
        assert!(Command::new("touch").arg("-r").arg(&map).arg(&keep).status().unwrap().success());
        std::thread::sleep(std::time::Duration::from_millis(30));
        let forged = FORMATTED.replace("\"enforce\": true", "\"enforce\": null");
        assert_eq!(forged.len(), FORMATTED.len());
        cfg(&r, &forged);
        assert!(Command::new("touch").arg("-r").arg(&keep).arg(&map).status().unwrap().success());
    });
    assert!(out.contains("\"block\"") && out.contains("dono"), "{out}");
    assert_eq!(fs::read_to_string(&map).unwrap(), FORMATTED);
}

/// Depois do "sim" do dono o `bless` adota só o que o comando mexe: `loop add` não abençoa um aceite forjado nem a deriva do disco.
#[test]
fn loop_worst_an_owner_command_only_adopts_what_it_changes() {
    let (r, m) = (git_repo("gate-scope"), matt_all("gate-scope-m"));
    cfg(&r, TWO_STEPS);
    accept(&r, &["agents.qa"]);
    let before = fs::read_to_string(accepted_file(&r)).unwrap();
    let forged = serde_json::json!({"version":1,"decisions":[{"id":"hooks.evil","answer":"yes","hash":"x"}]}).to_string();
    let add = "fullchico loop add x --stage closing --skill y";
    let out = terminal_with(&r, &m, add, add, false, || {
        let mut doc: serde_json::Value = serde_json::from_str(TWO_STEPS).unwrap(); // o que o `loop add` faz
        doc["loop"].as_array_mut().unwrap().push(serde_json::json!({"id":"x","stage":"closing","run":{"skill":"y"},"enforce":true,"on_findings":"suggest"}));
        cfg(&r, &doc.to_string());
        write(&accepted_file(&r), &forged); // e uma deriva que não é dele
    });
    assert!(out.contains("registry") && out.contains("dono"), "o aceite forjado volta e avisa: {out}");
    assert_eq!(fs::read_to_string(accepted_file(&r)).unwrap(), before);
    assert_eq!(read_cfg(&r)["loop"].as_array().unwrap().len(), 3, "o loop add do dono foi adotado");
    assert_eq!(hook_event(&r, &m, "UserPromptSubmit", serde_json::json!({"prompt":"oi"})).contains("fora do prompt"), false);
    // `fullchico apply` não muda nem o aceite nem o loop: nada é adotado
    let out = terminal_with(&r, &m, "fullchico apply", "fullchico apply", false, || write(&accepted_file(&r), &forged));
    assert!(out.contains("registry"), "{out}");
    assert_eq!(fs::read_to_string(accepted_file(&r)).unwrap(), before);
}

// ---- o agente certo escreve a evidência do passo (`agent_type` do subagente) ----

const EVIDENCE: &str = "docs/specs/001-cats-api/contra-review.md";

#[test]
fn agent_happy_the_steps_own_agent_writes_its_evidence() {
    let (r, m) = at_closing("agt-ok", Some(BLOCK_STEP));
    for tool in ["Write", "Edit", "MultiEdit"] {
        assert_eq!(pre_typed(&r, &m, tool, EVIDENCE, Some("qualidade-fullchico")), "", "{tool}");
    }
    let out = typed_terminal(&r, &m, &format!("echo x > {EVIDENCE}"), Some("qualidade-fullchico"));
    assert_eq!(out, "");
    assert!(r.join(EVIDENCE).exists());
}

#[test]
fn agent_medium_the_plugin_scoped_name_is_accepted() {
    let (r, m) = at_closing("agt-plugin", Some(BLOCK_STEP));
    assert_eq!(pre_typed(&r, &m, "Write", EVIDENCE, Some("fullchico:qualidade-fullchico")), "");
    assert_eq!(typed_terminal(&r, &m, &format!("echo x > {EVIDENCE}"), Some("meu-plugin:qualidade-fullchico")), "");
    assert!(r.join(EVIDENCE).exists());
}

#[test]
fn agent_worst_another_agent_type_or_none_cannot_write_the_evidence_by_tool() {
    let (r, m) = at_closing("agt-tool", Some(BLOCK_STEP));
    for tool in ["Write", "Edit", "MultiEdit"] {
        for t in [Some("general-purpose"), Some("qualidade-fullchico-outro"), Some("x:qualidade-fullchico-y"), None] {
            assert_denied_with(&pre_typed(&r, &m, tool, EVIDENCE, t), &["qualidade-fullchico", "contra-review.md"]);
        }
    }
}

#[test]
fn agent_worst_another_agent_type_creating_the_evidence_by_terminal_is_undone_and_blocked() {
    let (r, m) = at_closing("agt-bash-new", Some(BLOCK_STEP));
    let out = typed_terminal(&r, &m, &format!("echo 'VERDICT: ok' > {EVIDENCE}"), Some("general-purpose"));
    let v: serde_json::Value = serde_json::from_str(&out).unwrap_or_else(|_| panic!("sem bloqueio: {out:?}"));
    assert_eq!(v["decision"], "block", "{out}");
    assert!(v["reason"].as_str().unwrap().contains("qualidade-fullchico"), "{out}");
    assert!(!r.join(EVIDENCE).exists(), "o arquivo criado foi apagado");
}

#[test]
fn agent_worst_another_agent_type_altering_the_evidence_by_terminal_restores_it() {
    let (r, m) = at_closing("agt-bash-alter", Some(BLOCK_STEP));
    step_verdict(&r, "contra-review", Some("VERDICT: findings"));
    let before = fs::read_to_string(r.join(EVIDENCE)).unwrap();
    let out = typed_terminal(&r, &m, &format!("echo 'VERDICT: ok' > {EVIDENCE}"), None);
    assert!(out.contains("\"block\"") && out.contains("qualidade-fullchico"), "{out}");
    assert_eq!(fs::read_to_string(r.join(EVIDENCE)).unwrap(), before, "o conteúdo anterior voltou");
}

/// Caso real (clínica, demanda 002): o agente do passo grava a evidência pelo `Write` enquanto um comando de terminal de outro
/// subagente está rodando. A conferência do comando do outro não pode atribuir essa escrita a ele e desfazê-la.
#[test]
fn agent_medium_the_steps_agent_writing_during_another_subagents_command_is_kept() {
    let (r, m) = at_closing("agt-concurrent", Some(BLOCK_STEP));
    let bash = serde_json::json!({"command": "git diff"});
    let pre = run(&["hook", "PreToolUse"], &agent_payload(&r, "PreToolUse", "Bash", bash.clone(), "a2", Some("general-purpose")), &m).1;
    assert!(!pre.contains("\"deny\""), "{pre}");
    // no meio do comando do outro, o agente do passo grava a evidência
    let file = r.join(EVIDENCE);
    let write = serde_json::json!({"file_path": file.display().to_string(), "content": "VERDICT: ok\n"});
    assert_eq!(run(&["hook", "PreToolUse"], &agent_payload(&r, "PreToolUse", "Write", write.clone(), "a1", Some("qualidade-fullchico")), &m).1, "");
    fs::write(&file, "VERDICT: ok\n").unwrap();
    run(&["hook", "PostToolUse"], &agent_payload(&r, "PostToolUse", "Write", write, "a1", Some("qualidade-fullchico")), &m);
    let out = run(&["hook", "PostToolUse"], &agent_payload(&r, "PostToolUse", "Bash", bash, "a2", Some("general-purpose")), &m).1;
    assert!(!out.contains("\"block\""), "a escrita do agente certo foi atribuída ao outro: {out}");
    assert_eq!(fs::read_to_string(&file).unwrap(), "VERDICT: ok\n", "a evidência do agente certo ficou");
    // pior caso continua barrado: depois disso, outro tipo mexe pelo terminal e volta ao texto do agente certo
    let out = typed_terminal(&r, &m, &format!("echo 'VERDICT: findings' > {EVIDENCE}"), Some("general-purpose"));
    assert!(out.contains("\"block\""), "{out}");
    assert_eq!(fs::read_to_string(&file).unwrap(), "VERDICT: ok\n");
}

/// Contra-revisão: um conteúdo antigo do agente certo não vale como passe. Ele grava X1; a evidência muda para X2; outro
/// tipo restaura X1 pelo terminal e é desfeito (o registro de X1 caiu quando o disco deixou de segui-lo).
#[test]
fn agent_worst_restoring_an_old_content_of_the_right_agent_is_undone() {
    let (r, m) = at_closing("agt-replay", Some(BLOCK_STEP));
    let file = r.join(EVIDENCE);
    let write = |content: &str| {
        let w = serde_json::json!({"file_path": file.display().to_string(), "content": content});
        fs::write(&file, content).unwrap();
        run(&["hook", "PostToolUse"], &agent_payload(&r, "PostToolUse", "Write", w, "a1", Some("qualidade-fullchico")), &m);
    };
    write("VERDICT: ok\nX1\n");
    fs::write(&file, "VERDICT: findings\nX2\n").unwrap(); // a evidência seguiu (nova rodada)
    let out = typed_terminal(&r, &m, &format!("printf 'VERDICT: ok\\nX1\\n' > {EVIDENCE}"), Some("general-purpose"));
    assert!(out.contains("\"block\""), "o replay de X1 passou: {out}");
    assert_eq!(fs::read_to_string(&file).unwrap(), "VERDICT: findings\nX2\n");
}

/// Contra-revisão: no `Write` vale o conteúdo que o agente mandou. Se o disco já é outro (escrita de outro tipo no meio), nada
/// é registrado e a conferência do comando do outro desfaz.
#[test]
fn agent_worst_a_foreign_write_between_the_write_and_its_hook_is_not_registered() {
    let (r, m) = at_closing("agt-race", Some(BLOCK_STEP));
    let file = r.join(EVIDENCE);
    let bash = serde_json::json!({"command": "sleep 1; echo forjado > x"});
    run(&["hook", "PreToolUse"], &agent_payload(&r, "PreToolUse", "Bash", bash.clone(), "a2", Some("general-purpose")), &m);
    fs::write(&file, "VERDICT: ok forjado\n").unwrap(); // o outro escreveu por cima
    let w = serde_json::json!({"file_path": file.display().to_string(), "content": "VERDICT: findings\n"});
    run(&["hook", "PostToolUse"], &agent_payload(&r, "PostToolUse", "Write", w, "a1", Some("qualidade-fullchico")), &m);
    let out = run(&["hook", "PostToolUse"], &agent_payload(&r, "PostToolUse", "Bash", bash, "a2", Some("general-purpose")), &m).1;
    assert!(out.contains("\"block\""), "a forja no meio passou: {out}");
    assert!(!file.exists() || !fs::read_to_string(&file).unwrap().contains("forjado"));
}

#[test]
fn agent_medium_skill_steps_and_the_built_in_reviewers_accept_any_subagent() {
    let (r, m) = at_closing("agt-skill", Some(SKILL_STEP));
    assert_eq!(pre_typed(&r, &m, "Write", EVIDENCE, Some("general-purpose")), "");
    assert_eq!(pre_typed(&r, &m, "Write", "docs/specs/001-cats-api/review-spec.md", None), "");
    assert_eq!(pre_typed(&r, &m, "Write", "docs/specs/001-cats-api/review-standards.md", Some("general-purpose")), "");
    let out = typed_terminal(&r, &m, "echo x > docs/specs/001-cats-api/review-spec.md", Some("general-purpose"));
    assert_eq!(out, "");
}

#[test]
fn loop_add_warns_when_the_agent_cannot_write_its_evidence() {
    let r = git_repo("reg-nowrite");
    let map = |tools: &str| {
        let mut a = serde_json::json!({"description": "d", "instructions": "i"});
        if !tools.is_empty() {
            a["tools"] = tools.into();
        }
        serde_json::json!({"version": 1, "agents": {"sem-write": a}}).to_string()
    };
    accept_step(&r, loop_step("p", "closing", serde_json::json!({"agent": "sem-write"}), "suggest"));
    cfg(&r, &map("Read, Grep"));
    let (code, out) = reg_cmd(&r, "loop", &["add", "p", "--stage", "closing", "--agent", "sem-write"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("sem-write") && out.contains("Write"), "{out}");
    for (i, tools) in ["Read, Write", ""].into_iter().enumerate() {
        let r = git_repo(&format!("reg-write{i}"));
        accept_step(&r, loop_step("p", "closing", serde_json::json!({"agent": "sem-write"}), "suggest"));
        cfg(&r, &map(tools));
        let (_, out) = reg_cmd(&r, "loop", &["add", "p", "--stage", "closing", "--agent", "sem-write"]);
        assert!(!out.contains("não poderá escrever"), "{tools}: {out}");
    }
}

#[test]
fn first_loop_add_suggests_the_english_stage_name() {
    let r = git_repo("reg-stage-en");
    accept_step(&r, loop_step("ui", "delivery", serde_json::json!({"skill": "validar-interface"}), "suggest"));
    let (_, out) = reg_cmd(&r, "loop", &["add", "ui", "--stage", "delivery", "--skill", "validar-interface"]);
    assert!(out.contains("--stage closing") && !out.contains("fechamento --skill"), "{out}");
}

#[test]
fn missing_agent_evidence_says_which_agent_to_launch() {
    let (r, m) = at_closing("reg-launch", Some(BLOCK_STEP));
    let _ = &r;
    let out = stop_json(&r, &m, "s1", "");
    assert!(out.contains("contra-review.md ausente") && out.contains("lance o agente `qualidade-fullchico` (Agent com subagent_type `qualidade-fullchico`)"), "{out}");
}

// ---- trava: o registro só vale entre demandas ----

#[test]
fn lock_worst_with_an_open_demand_every_registry_write_is_refused_and_nothing_changes() {
    let (r, m) = (git_repo("lock-w"), matt_all("lock-w-m"));
    cfg(&r, r#"{"version":1}"#);
    post_write(&r, &m, "s1", "001-cats-api", "");
    let map = fs::read_to_string(r.join(".claude/fullchico-map.json")).unwrap();
    let accepted = fs::read_to_string(accepted_file(&r)).ok();
    for (cmd, args) in [
        ("apply", vec![]),
        ("loop", vec!["add", "ui", "--stage", "delivery", "--skill", "validar-interface"]),
        ("loop", vec!["remove", "ui"]),
    ] {
        let (code, out) = reg_cmd_open(&r, cmd, &args);
        assert_eq!(code, 1, "{cmd} {args:?}: {out}");
        assert!(out.contains("registro recusado") && out.contains("001-cats-api (etapa delivery)"), "{out}");
    }
    let (code, out) = save_open(&r, r#"{"decisions":[{"id":"mcp.docs","answer":"no"}]}"#);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("registro recusado"), "{out}");
    assert_eq!(fs::read_to_string(accepted_file(&r)).ok(), accepted, "nenhum aceite gravado");
    assert_eq!(fs::read_to_string(r.join(".claude/fullchico-map.json")).unwrap(), map);
}

#[test]
fn lock_medium_reading_the_loop_with_an_open_demand_still_works() {
    let r = git_repo("lock-m");
    let (code, out) = reg_cmd_open(&r, "loop", &[]);
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains("registro recusado"), "{out}");
}

#[test]
fn lock_medium_an_old_demand_the_cycle_never_touched_does_not_lock() {
    let r = git_repo("lock-old");
    accept_step(&r, loop_step("ui", "delivery", serde_json::json!({"skill": "validar-interface"}), "suggest"));
    let (code, out) = reg_cmd_open(&r, "loop", &["add", "ui", "--stage", "delivery", "--skill", "validar-interface"]);
    assert_eq!(code, 0, "pasta de demanda sem sessão do ciclo (projeto existente) não trava: {out}");
}

#[test]
fn lock_worst_from_a_worktree_without_specs_the_open_demand_of_the_main_checkout_still_locks() {
    let (r, m) = (git_repo("lock-wt"), matt_all("lock-wt-m"));
    cfg(&r, r#"{"version":1}"#);
    post_write(&r, &m, "s1", "001-cats-api", "");
    for a in [vec!["add", "-A"], vec!["commit", "-qm", "base"]] {
        assert!(std::process::Command::new("git").args(&a).current_dir(&r).status().unwrap().success());
    }
    let wt = r.join(".claude/worktrees/x");
    assert!(std::process::Command::new("git").args(["worktree", "add", "-q", wt.to_str().unwrap()]).current_dir(&r).status().unwrap().success());
    let _ = fs::remove_dir_all(wt.join("docs/specs"));
    let (code, out) = reg_cmd_open(&wt, "loop", &["add", "ui", "--stage", "delivery", "--skill", "validar-interface"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("registro recusado"), "{out}");
}

#[test]
fn lock_happy_a_closed_demand_does_not_lock_the_registry() {
    let (r, m) = at_closing("lock-h", None);
    assert_eq!(stop_json(&r, &m, "s1", ""), "", "demanda no fim");
    accept_step(&r, loop_step("ui", "delivery", serde_json::json!({"skill": "validar-interface"}), "suggest"));
    let (code, out) = reg_cmd_open(&r, "loop", &["add", "ui", "--stage", "delivery", "--skill", "validar-interface"]);
    assert_eq!(code, 0, "{out}");
}

// ---- gate de início: etapa `spec`, depois da spec e antes dos tickets ----

const SPEC_STEP: &str =
    r#"{"version":1,"loop":[{"id":"kickoff","stage":"spec","run":{"agent":"revisor-spec"},"enforce":true,"on_findings":"block"}]}"#;

fn spec_evidence(r: &Path, verdict: &str) {
    write(&r.join("docs/specs/001-cats-api/kickoff.md"), &format!("# kickoff\n\nCommit: deadbeef\n{verdict}\n"));
}

#[test]
fn spec_gate_worst_without_its_evidence_the_demand_stays_before_the_tickets_even_with_tickets_written() {
    let (r, m) = (git_repo("spec-w"), matt_all("spec-w-m"));
    cfg(&r, SPEC_STEP);
    close(&r, &m);
    let out = stop_json(&r, &m, "s1", "");
    assert!(out.contains("kickoff.md") && out.contains("tickets"), "{out}");
    assert!(status(&r, &m, "s1").contains("tickets"));
    spec_evidence(&r, "VERDICT: findings");
    assert!(stop_json(&r, &m, "s1", "").contains("VERDICT: findings"), "block segura com achados");
}

#[test]
fn spec_gate_happy_with_verdict_ok_the_demand_goes_on_to_the_delivery() {
    let (r, m) = (git_repo("spec-h"), matt_all("spec-h-m"));
    cfg(&r, SPEC_STEP);
    close(&r, &m);
    spec_evidence(&r, "VERDICT: ok");
    let out = stop_json(&r, &m, "s1", "");
    assert!(!out.contains("kickoff.md") && out.contains("delivery"), "{out}");
}

#[test]
fn spec_gate_medium_the_branch_moving_on_does_not_invalidate_the_spec_evidence() {
    let (r, m) = (git_repo("spec-md"), matt_all("spec-md-m"));
    cfg(&r, SPEC_STEP);
    close(&r, &m);
    spec_evidence(&r, "VERDICT: ok");
    open_pr(&r);
    review_ok(&r, "001-cats-api");
    let out = stop_json(&r, &m, "s1", "");
    assert!(!out.contains("kickoff.md"), "a evidência da spec não é do código: {out}");
}

#[test]
fn spec_gate_loop_add_accepts_the_spec_stage() {
    let r = git_repo("spec-add");
    cfg(&r, r#"{"version":1}"#);
    accept_step(&r, loop_step("kickoff", "spec", serde_json::json!({"skill": "validar-spec"}), "suggest"));
    let (code, out) = reg_cmd(&r, "loop", &["add", "kickoff", "--stage", "spec", "--skill", "validar-spec"]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(read_cfg(&r)["loop"][0]["stage"], "spec");
}

fn pre_ticket(r: &Path, m: &Path) -> String {
    let file = r.join("docs/specs/001-cats-api/issues/02-y.md");
    let p = serde_json::json!({"hook_event_name": "PreToolUse", "tool_name": "Write", "session_id": "s1", "cwd": r.display().to_string(),
        "tool_input": {"file_path": file.display().to_string(), "content": "# 02\n\nStatus: ready-for-agent\n"}});
    run(&["hook", "PreToolUse"], &p.to_string(), m).1
}

#[test]
fn spec_gate_worst_a_ticket_before_the_gate_is_denied_and_allowed_after_ok() {
    let (r, m) = (git_repo("spec-tk"), matt_all("spec-tk-m"));
    cfg(&r, SPEC_STEP);
    let out = pre_ticket(&r, &m);
    assert!(out.contains("deny") && out.contains("gate de início") && out.contains("kickoff.md"), "{out}");
    spec_evidence(&r, "VERDICT: findings");
    assert!(pre_ticket(&r, &m).contains("gate de início"), "com achados o ticket segue negado");
    spec_evidence(&r, "VERDICT: ok");
    assert!(!pre_ticket(&r, &m).contains("gate de início"), "depois do ok o ticket passa");
}

#[test]
fn spec_gate_medium_without_a_spec_gate_tickets_are_free() {
    let (r, m) = (git_repo("spec-free"), matt_all("spec-free-m"));
    assert!(!pre_ticket(&r, &m).contains("gate de início"));
}

#[test]
fn spec_gate_worst_the_spec_changing_after_the_ok_invalidates_it_until_the_step_runs_again() {
    let (r, m) = (git_repo("spec-chg"), matt_all("spec-chg-m"));
    cfg(&r, SPEC_STEP);
    close(&r, &m);
    spec_evidence(&r, "VERDICT: ok");
    assert!(!stop_json(&r, &m, "s1", "").contains("kickoff.md"), "ok sobre a spec atual");
    write(&r.join("docs/specs/001-cats-api/spec.md"), "# spec\n\nnovo critério\n");
    let out = stop_json(&r, &m, "s1", "");
    assert!(out.contains("kickoff.md") && out.contains("spec.md mudou"), "{out}");
    assert!(status(&r, &m, "s1").contains("tickets"), "a demanda volta para antes dos tickets");
    write(&r.join("docs/specs/001-cats-api/kickoff.md"), "# kickoff\n\nnova rodada\nCommit: deadbeef\nVERDICT: ok\n");
    assert!(!stop_json(&r, &m, "s1", "").contains("kickoff.md"), "o passo rodou de novo sobre a spec nova");
}

#[test]
fn spec_gate_medium_changing_the_status_of_an_existing_ticket_stays_free_even_after_the_spec_changed() {
    let (r, m) = (git_repo("spec-st"), matt_all("spec-st-m"));
    cfg(&r, SPEC_STEP);
    spec_evidence(&r, "VERDICT: ok");
    assert!(!stop_json(&r, &m, "s1", "").contains("kickoff.md"));
    write(&r.join("docs/specs/001-cats-api/spec.md"), "# spec\n\nmudou\n");
    let file = r.join("docs/specs/001-cats-api/issues/01-x.md");
    let p = serde_json::json!({"hook_event_name": "PreToolUse", "tool_name": "Edit", "session_id": "s1", "cwd": r.display().to_string(),
        "tool_input": {"file_path": file.display().to_string(), "old_string": "ready-for-agent", "new_string": "resolved"}});
    assert!(!run(&["hook", "PreToolUse"], &p.to_string(), &m).1.contains("gate de início"));
}
