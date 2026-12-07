//! Registro — submódulo agentes: .claude/agents gerado pelo mapa.
mod common;
use common::reg::*;
use common::*;

#[test]
fn apply_writes_the_marked_agent_file() {
    let r = git_repo("reg-k");
    cfg(&r, AGENTS_MAP);
    accept(&r, &["agents.qualidade-fullchico"]);
    let (code, out) = reg_cmd(&r, "apply", &[]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("qualidade-fullchico"), "{out}");
    let text = fs::read_to_string(r.join(".claude/agents/qualidade-fullchico.md")).unwrap();
    assert!(text.starts_with("---\nname: qualidade-fullchico\ndescription: Contra-review de qualidade\nmodel: sonnet\ntools: Read, Grep, Glob\n---\n"), "{text}");
    assert!(text.contains("Revise o diff.\nSeja direto."), "{text}");
    assert_eq!(text.lines().last().unwrap(), MARK);
}

#[test]
fn apply_updates_marked_files_and_never_touches_team_files() {
    let r = git_repo("reg-l");
    cfg(&r, AGENTS_MAP);
    accept(&r, &["agents.qualidade-fullchico"]);
    reg_cmd(&r, "apply", &[]);
    let file = r.join(".claude/agents/qualidade-fullchico.md");
    let (_, again) = reg_cmd(&r, "apply", &[]);
    assert!(again.contains("sem mudança"), "{again}");
    cfg(&r, &AGENTS_MAP.replace("Seja direto.", "Seja breve."));
    accept(&r, &["agents.qualidade-fullchico"]);
    let (_, out) = reg_cmd(&r, "apply", &[]);
    assert!(out.contains("atualizado") && fs::read_to_string(&file).unwrap().contains("Seja breve."), "{out}");
    // arquivo do time (sem a marca): não toca, avisa
    write(&file, "---\nname: qualidade-fullchico\ndescription: do time\n---\nmeu texto\n");
    let (code, out) = reg_cmd(&r, "apply", &[]);
    assert_eq!(code, 0);
    assert!(out.contains("não toquei") && out.contains("qualidade-fullchico"), "{out}");
    assert_eq!(fs::read_to_string(&file).unwrap(), "---\nname: qualidade-fullchico\ndescription: do time\n---\nmeu texto\n");
}

#[test]
fn apply_quotes_descriptions_that_would_break_the_frontmatter() {
    let r = git_repo("reg-m");
    cfg(&r, r#"{"agents":{"a":{"description":"Revisa: segurança # e mais","instructions":"x"}}}"#);
    accept(&r, &["agents.a"]);
    assert_eq!(reg_cmd(&r, "apply", &[]).0, 0);
    let text = fs::read_to_string(r.join(".claude/agents/a.md")).unwrap();
    assert!(text.contains(r#"description: "Revisa: segurança # e mais""#) && text.contains("model: sonnet"), "{text}");
}

#[test]
fn doctor_flags_agent_without_description_and_other_checklist_breaks() {
    let r = temp("reg-n");
    git_init(&r);
    write(&r.join(".claude/agents/sem-desc.md"), "---\nname: sem-desc\n---\ncorpo\n");
    write(&r.join(".claude/agents/sem-front.md"), "corpo sem frontmatter\n");
    write(&r.join(".claude/agents/ruim.md"), "---\nname: -ruim:x\ndescription: ok\nmodel: gpt-4\n---\n");
    write(&r.join(".claude/agents/bom.md"), "---\nname: bom\ndescription: ok\nmodel: claude-sonnet-4-5\n---\n");
    let v = project_json(&r, "reg-n", &temp("reg-n-h"));
    assert!(has_finding(&v, "project.agent.sem-desc.description"));
    assert!(has_finding(&v, "project.agent.sem-front.frontmatter"));
    assert!(has_finding(&v, "project.agent.ruim.name"));
    assert!(has_finding(&v, "project.agent.ruim.model"));
    assert!(!v.as_array().unwrap().iter().any(|f| f["id"].as_str().unwrap().starts_with("project.agent.bom")));
    let f = finding(&v, "project.agent.sem-desc.description");
    assert_eq!(f["level"], "recommended");
    assert_eq!(f["ok"], false);
}

#[test]
fn doctor_flags_mapped_agent_without_file_or_out_of_date() {
    let r = temp("reg-o");
    git_init(&r);
    cfg(&r, AGENTS_MAP);
    // o doctor não confere o mapa: só mostra o relatório que o apply gravou (aqui o apply recusou, sem aceite)
    assert!(!has_finding(&project_json(&r, "reg-o", &temp("reg-o-h")), "project.agent.qualidade-fullchico.apply"));
    reg_cmd(&r, "apply", &[]);
    let v = project_json(&r, "reg-o", &temp("reg-o-h"));
    let f = finding(&v, "project.agent.qualidade-fullchico.apply");
    assert!(f["fix"].as_str().unwrap().contains("fullchico apply"), "{f}");
    accept(&r, &["agents.qualidade-fullchico"]);
    reg_cmd(&r, "apply", &[]);
    let v = project_json(&r, "reg-o", &temp("reg-o-h"));
    assert!(!has_finding(&v, "project.agent.qualidade-fullchico.apply"));
    cfg(&r, &AGENTS_MAP.replace("Seja direto.", "Seja breve."));
    reg_cmd(&r, "apply", &[]);
    let v = project_json(&r, "reg-o", &temp("reg-o-h"));
    assert!(has_finding(&v, "project.agent.qualidade-fullchico.apply"), "arquivo marcado diferente do que o apply geraria");
    // arquivo do time com o mesmo nome: não é cobrado pelo apply
    write(&r.join(".claude/agents/qualidade-fullchico.md"), "---\nname: qualidade-fullchico\ndescription: do time\n---\n");
    reg_cmd(&r, "apply", &[]);
    let v = project_json(&r, "reg-o", &temp("reg-o-h"));
    assert!(!has_finding(&v, "project.agent.qualidade-fullchico.apply"));
}

#[test]
fn apply_creates_an_agent_only_with_the_owner_yes() {
    let r = git_repo("reg-aa");
    cfg(&r, AGENTS_MAP);
    let (code, out) = reg_cmd(&r, "apply", &[]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("sem aceite do dono: agents.qualidade-fullchico"), "{out}");
    assert!(!r.join(".claude/agents/qualidade-fullchico.md").exists());
    assert_eq!(save(&r, r#"{"decisions":[{"id":"agents.qualidade-fullchico","answer":"no"}]}"#).0, 0);
    reg_cmd(&r, "apply", &[]);
    assert!(!r.join(".claude/agents/qualidade-fullchico.md").exists(), "`nao` não cria");
    accept(&r, &["agents.qualidade-fullchico"]);
    let (code, out) = reg_cmd(&r, "apply", &[]);
    assert_eq!(code, 0, "{out}");
    assert!(r.join(".claude/agents/qualidade-fullchico.md").exists());
}

#[test]
fn generated_agent_asks_for_the_verdict_line() {
    let r = git_repo("reg-v7");
    cfg(&r, AGENTS_MAP);
    accept(&r, &["agents.qualidade-fullchico"]);
    reg_cmd(&r, "apply", &[]);
    let text = fs::read_to_string(r.join(".claude/agents/qualidade-fullchico.md")).unwrap();
    assert!(text.contains("VERDICT: ok") && text.contains("VERDICT: findings"), "{text}");
}

#[test]
fn applied_agent_is_not_rewritten_when_the_map_changed() {
    let r = git_repo("reg-c6");
    cfg(&r, AGENTS_MAP);
    accept(&r, &["agents.qualidade-fullchico"]);
    reg_cmd(&r, "apply", &[]);
    let file = r.join(".claude/agents/qualidade-fullchico.md");
    let before = fs::read_to_string(&file).unwrap();
    cfg(&r, &fs::read_to_string(r.join(".claude/fullchico-map.json")).unwrap().replace("\"instructions\"", "\"tools\":\"Bash\",\"instructions\""));
    let (_, out) = reg_cmd(&r, "apply", &[]);
    assert!(out.contains(&format!("{CHANGED}: agents.qualidade-fullchico")), "{out}");
    assert_eq!(fs::read_to_string(&file).unwrap(), before);
}

/// Mapa com um único agente `a` (JSON do agente dado), aceito pelo dono; devolve (código, saída) do `apply`.
fn apply_agent(name: &str, agent: serde_json::Value) -> (PathBuf, i32, String) {
    let r = git_repo(name);
    cfg(&r, &serde_json::json!({"version": 1, "agents": {"a": agent}}).to_string());
    accept(&r, &["agents.a"]);
    let (code, out) = reg_cmd(&r, "apply", &[]);
    (r, code, out)
}

fn agent(extra: serde_json::Value) -> serde_json::Value {
    let mut a = serde_json::json!({"description": "d", "instructions": "i"});
    for (k, v) in extra.as_object().unwrap() {
        a[k] = v.clone();
    }
    a
}

#[test]
fn agent_with_model_opus_is_refused_and_not_written() {
    for (i, model) in ["opus", "Opus", "claude-opus-4-5"].into_iter().enumerate() {
        let (r, code, out) = apply_agent(&format!("reg-ag-opus{i}"), agent(serde_json::json!({"model": model})));
        assert_eq!(code, 1, "{model}: {out}");
        assert!(out.to_lowercase().contains("opus") && out.contains("nunca sobe para o Opus") && out.contains("não gerei"), "{model}: {out}");
        assert!(!r.join(".claude/agents/a.md").exists(), "{model}");
    }
    for model in ["sonnet", "haiku", "inherit"] {
        let (r, code, out) = apply_agent(&format!("reg-ag-ok-{model}"), agent(serde_json::json!({"model": model})));
        assert_eq!(code, 0, "{model}: {out}");
        assert!(r.join(".claude/agents/a.md").exists());
    }
}

#[test]
fn agent_with_a_tool_that_does_not_exist_is_refused_and_not_written() {
    for (i, tools) in [serde_json::json!("Read, Fetch"), serde_json::json!(["Read", "Grepp"]), serde_json::json!("read"), serde_json::json!("Bash(git *)"), serde_json::json!("Read,,Grep"), serde_json::json!("mcp__"), serde_json::json!("Agent(")].into_iter().enumerate() {
        let (r, code, out) = apply_agent(&format!("reg-ag-tool{i}"), agent(serde_json::json!({"tools": tools})));
        assert_eq!(code, 1, "{tools}: {out}");
        assert!(out.contains("a: ") && out.contains("tools") && out.contains("não gerei"), "{tools}: {out}");
        assert!(!r.join(".claude/agents/a.md").exists(), "{tools}");
    }
    let (_, _, out) = apply_agent("reg-ag-tool-name", agent(serde_json::json!({"tools": "Read, Fetch"})));
    assert!(out.contains("`Fetch`"), "a mensagem diz qual ferramenta: {out}");
}

#[test]
fn agent_tools_accept_official_names_mcp_and_agent_types_as_text_or_list() {
    let tools = serde_json::json!("Read, Grep, Glob, Bash, Edit, Write, WebFetch, Skill, Task, Agent, Agent(worker, researcher), mcp__github__create_issue, mcp__github__*, mcp__plugin_x_y__z");
    let (r, code, out) = apply_agent("reg-ag-tools-text", agent(serde_json::json!({"tools": tools})));
    assert_eq!(code, 0, "{out}");
    assert!(fs::read_to_string(r.join(".claude/agents/a.md")).unwrap().contains("Agent(worker, researcher)"));
    let (r, code, out) = apply_agent("reg-ag-tools-list", agent(serde_json::json!({"tools": ["Read", "Grep", "Agent(worker, researcher)", "mcp__github__*"]})));
    assert_eq!(code, 0, "{out}");
    let text = fs::read_to_string(r.join(".claude/agents/a.md")).unwrap();
    assert!(text.contains(r#"tools: "Read, Grep, Agent(worker, researcher), mcp__github__*""#) || text.contains("tools: Read, Grep, Agent(worker, researcher), mcp__github__*"), "{text}");
}

#[test]
fn agent_without_tools_inherits_all_and_is_valid() {
    let (r, code, out) = apply_agent("reg-ag-notools", agent(serde_json::json!({})));
    assert_eq!(code, 0, "{out}");
    assert!(!fs::read_to_string(r.join(".claude/agents/a.md")).unwrap().contains("tools:"));
}

#[test]
fn agent_with_an_invalid_name_is_refused_and_not_written() {
    for (i, name) in ["-x", "a.b", "a:b", "a/b", "a\\b"].into_iter().enumerate() {
        let r = git_repo(&format!("reg-ag-name{i}"));
        cfg(&r, &serde_json::json!({"version": 1, "agents": {name: {"description": "d", "instructions": "i"}}}).to_string());
        accept(&r, &[&format!("agents.{name}")]);
        let (code, out) = reg_cmd(&r, "apply", &[]);
        assert_eq!(code, 1, "{name}: {out}");
        assert!(out.contains("nome inválido") && out.contains("não gerei"), "{name}: {out}");
        let dir = r.join(".claude/agents");
        assert!(!dir.exists() || fs::read_dir(&dir).unwrap().next().is_none(), "{name}: nada gravado");
    }
}

#[test]
fn agent_without_description_is_refused_and_not_written() {
    for (i, a) in [serde_json::json!({"instructions": "i"}), serde_json::json!({"description": "   ", "instructions": "i"})].into_iter().enumerate() {
        let (r, code, out) = apply_agent(&format!("reg-ag-desc{i}"), a);
        assert_eq!(code, 1, "{out}");
        assert!(out.contains("sem `description`") && out.contains("não gerei"), "{out}");
        assert!(!r.join(".claude/agents/a.md").exists());
    }
}

#[test]
fn doctor_flags_a_mapped_agent_the_validation_would_refuse() {
    let r = git_repo("reg-ag-doc");
    cfg(&r, &serde_json::json!({"version": 1, "agents": {"a": agent(serde_json::json!({"model": "opus"})), "b": agent(serde_json::json!({"tools": "Read, Fetch"})), "c": agent(serde_json::json!({"model": "sonnet"}))}}).to_string());
    // um arquivo gerado antes da regra existir
    write(&r.join(".claude/agents/a.md"), &format!("---\nname: a\ndescription: d\nmodel: opus\n---\ni\n\n{MARK}\n"));
    accept(&r, &["agents.a", "agents.b", "agents.c"]);
    reg_cmd(&r, "apply", &[]);
    let v = project_json(&r, "reg-ag-doc", &temp("reg-ag-doc-h"));
    let a = finding(&v, "project.agent.a.invalid");
    assert!(a["detail"].as_str().unwrap().contains("Opus"), "{a}");
    assert!(finding(&v, "project.agent.b.invalid")["detail"].as_str().unwrap().contains("Fetch"));
    assert!(!has_finding(&v, "project.agent.c.invalid") && !has_finding(&v, "project.agent.c.apply"), "o agente válido não é acusado");
}

#[test]
fn agent_without_model_defaults_to_sonnet() {
    let (r, code, out) = apply_agent("reg-ag-defmodel", agent(serde_json::json!({})));
    assert_eq!(code, 0, "{out}");
    assert!(fs::read_to_string(r.join(".claude/agents/a.md")).unwrap().contains("\nmodel: sonnet\n"));
}

#[test]
fn agent_skills_text_or_list_render_as_the_official_yaml_list() {
    for (i, skills) in [serde_json::json!("regras-da-clinica, estilo"), serde_json::json!(["regras-da-clinica", "estilo"])].into_iter().enumerate() {
        let (r, code, out) = apply_agent(&format!("reg-ag-skills{i}"), agent(serde_json::json!({"skills": skills})));
        assert_eq!(code, 0, "{out}");
        let text = fs::read_to_string(r.join(".claude/agents/a.md")).unwrap();
        assert!(text.contains("\nskills:\n  - regras-da-clinica\n  - estilo\n---\n"), "{text}");
    }
    let (r, _, _) = apply_agent("reg-ag-noskills", agent(serde_json::json!({})));
    assert!(!fs::read_to_string(r.join(".claude/agents/a.md")).unwrap().contains("skills:"));
}

#[test]
fn generated_agent_tells_where_to_write_the_step_report() {
    let (r, _, _) = apply_agent("reg-ag-report", agent(serde_json::json!({})));
    let text = fs::read_to_string(r.join(".claude/agents/a.md")).unwrap();
    assert!(text.contains("docs/specs/<demanda>/<id-do-passo>.md") && text.contains("Commit: <sha"), "{text}");
}

/// `skills:` que aponta para skill ausente ou com `disable-model-invocation` não é pré-carregada (a doc oficial diz que o
/// Claude Code a pula e só loga): o apply avisa.
#[test]
fn apply_warns_when_agent_skills_cannot_be_preloaded() {
    let r = git_repo("ag-skills-warn");
    write(&r.join(".claude/skills/manual/SKILL.md"), "---\nname: manual\ndescription: d\ndisable-model-invocation: true\n---\nx\n");
    write(&r.join(".claude/skills/boa/SKILL.md"), "---\nname: boa\ndescription: d\n---\nx\n");
    cfg(&r, r#"{"version":1,"agents":{"rev":{"description":"d","tools":"Read, Write","skills":["boa","manual","sumida"],"instructions":"i"}}}"#);
    accept(&r, &["agents.rev"]);
    let (_, out) = reg_cmd(&r, "apply", &[]);
    assert!(out.contains("manual") && out.contains("sumida") && !out.contains("`boa`"), "{out}");
}
