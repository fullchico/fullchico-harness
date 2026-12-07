mod common;
use common::*;

#[test]
fn fluxo01_without_analysis_or_stale_exits_2() {
    let r = scan_repo("f01-none");
    let (code, _, err) = fluxo(&r, &[], "");
    assert_eq!(code, 2);
    assert!(err.contains("fullchico analyze"));
    fluxo_analysis(&r, &scan_head(&r), three_types());
    commit(&r);
    let (code, _, err) = fluxo(&r, &[], "");
    assert_eq!(code, 2);
    assert!(err.contains("de novo"));
}

#[test]
fn fluxo01_agenda_has_process_items_then_setup() {
    let r = scan_repo("f01-agenda");
    fluxo_analysis(&r, &scan_head(&r), three_types());
    let (code, out, _) = fluxo(&r, &["--json"], "");
    assert_eq!(code, 0, "{out}");
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    let ids: Vec<&str> = v["items"].as_array().unwrap().iter().map(|i| i["id"].as_str().unwrap()).collect();
    assert_eq!(ids, ["process.instructions", "process.hooks", "process.artifacts", "setup"]);
    let items = v["items"].as_array().unwrap();
    assert!(items[0]["evidence"].as_str().unwrap().contains("AGENTS.md"));
    assert!(items[1]["evidence"].as_str().unwrap().contains("gate.py"));
    let art = items[2]["evidence"].as_str().unwrap();
    assert!(art.contains("openspec/changes") && art.contains("histórico"), "{art}");
    assert_eq!(items[3]["skill"], "setup-matt-pocock-skills");
    let (_, text, _) = fluxo(&r, &[], "");
    assert!(text.contains("process.hooks") && text.contains("setup"));
}

#[test]
fn fluxo01_setup_is_rechecked_live() {
    let r = scan_repo("f01-live");
    fluxo_analysis(&r, &scan_head(&r), serde_json::json!({"signals":[]}));
    let (_, out, _) = fluxo(&r, &["--json"], "");
    assert!(out.contains("\"id\": \"setup\""), "{out}");
    write(&r.join("docs/agents/issue-tracker.md"), "# t\n");
    write(&r.join("CLAUDE.md"), "# p\n\n## Agent skills\n");
    let (code, out, _) = fluxo(&r, &[], "");
    assert_eq!((code, out.trim()), (0, "nada a instalar"));
}

#[test]
fn fluxo01_save_writes_contract() {
    let r = scan_repo("f01-save");
    fluxo_analysis(&r, &scan_head(&r), three_types());
    let input = r#"{"decisions":[{"id":"process.instructions","answer":"yes","applied":[],"removed":[]},{"id":"process.hooks","answer":"yes","applied":[],"removed":[".claude/hooks/gate.py"]},{"id":"process.artifacts","answer":"yes","applied":[],"removed":[]},{"id":"setup","answer":"yes","applied":[],"removed":[]}],"demands":[{"title":"change aberta","evidence":"openspec/changes/x"}]}"#;
    let (code, _, err) = fluxo(&r, &["--save"], input);
    assert_eq!(code, 0, "{err}");
    let c: serde_json::Value = serde_json::from_str(&fs::read_to_string(r.join(".git/fullchico/flow.json")).unwrap()).unwrap();
    assert_eq!(c["version"], 1);
    assert_eq!(c["head"], scan_head(&r).as_str());
    assert!(c["generated_at"].is_number());
    assert_eq!(c["decisions"][1]["removed"][0], ".claude/hooks/gate.py");
    assert_eq!(c["demands"][0]["title"], "change aberta");
}

#[test]
fn fluxo01_save_invalid_exits_2_and_writes_nothing() {
    let r = scan_repo("f01-bad");
    fluxo_analysis(&r, &scan_head(&r), three_types());
    for input in [
        r#"{"decisions":[{"id":"process.ci","answer":"yes","applied":[],"removed":[]}],"demands":[]}"#,
        r#"{"decisions":[{"id":"setup","answer":"yes","applied":[],"removed":"x"}],"demands":[]}"#,
        r#"{"decisions":[],"demands":[{"title":"x"}]}"#,
        "nao e json",
    ] {
        let (code, _, _) = fluxo(&r, &["--save"], input);
        assert_eq!(code, 2, "{input}");
        assert!(!r.join(".git/fullchico/flow.json").exists());
    }
}

#[test]
fn fluxo01_scan_warns_until_fluxo_is_saved() {
    let r = scan_repo("f01-warn");
    write(&r.join("CLAUDE.md"), "# p\n");
    fluxo_analysis(&r, &scan_head(&r), three_types());
    let (code, out, err) = scan(&r, &["--json"], "");
    assert_eq!(code, 0);
    assert!(err.contains("rode o fluxo primeiro"), "{err}");
    serde_json::from_str::<serde_json::Value>(&out).expect("stdout segue JSON limpo");
    let all = r#"{"decisions":[{"id":"process.instructions","answer":"s","applied":[],"removed":[]},{"id":"process.hooks","answer":"s","applied":[],"removed":[]},{"id":"process.artifacts","answer":"s","applied":[],"removed":[]},{"id":"setup","answer":"s","applied":[],"removed":[]}],"demands":[]}"#;
    let (c, _, _) = fluxo(&r, &["--save"], all);
    assert_eq!(c, 0);
    let (_, _, err) = scan(&r, &["--json"], "");
    assert!(!err.contains("flow"), "{err}");
    let r2 = scan_repo("f01-warn2");
    fluxo_analysis(&r2, &scan_head(&r2), serde_json::json!({"signals":[]}));
    let (_, _, err) = scan(&r2, &["--json"], "");
    assert!(!err.contains("flow"), "sem processo, sem aviso: {err}");
}

#[test]
fn fluxo02_save_requires_every_agenda_id() {
    let r = scan_repo("f02-all");
    fluxo_analysis(&r, &scan_head(&r), three_types());
    let partial = r#"{"decisions":[{"id":"process.instructions","answer":"s","applied":[],"removed":[]},{"id":"process.hooks","answer":"s","applied":[],"removed":[]},{"id":"process.artifacts","answer":"s","applied":[],"removed":[]}],"demands":[]}"#;
    let (code, _, err) = fluxo(&r, &["--save"], partial);
    assert_eq!(code, 2);
    assert!(err.contains("setup"), "{err}");
    assert!(!err.contains("process.hooks"), "{err}");
    assert!(!r.join(".git/fullchico/flow.json").exists());
    let full = partial.replace("],\"demands\"", ",{\"id\":\"setup\",\"answer\":\"s\",\"applied\":[],\"removed\":[]}],\"demands\"");
    let (code, _, err) = fluxo(&r, &["--save"], &full);
    assert_eq!(code, 0, "{err}");
    assert!(r.join(".git/fullchico/flow.json").exists());
}

#[test]
fn fluxo_single_signal_type_has_no_process_items() {
    let r = scan_repo("f-one-type");
    let one = serde_json::json!({"competing":false,"signals":[{"type":"artifacts","path":"docs/specs","excerpt":"5 arquivos"}]});
    fluxo_analysis(&r, &scan_head(&r), one);
    let (code, out, err) = fluxo(&r, &["--json"], "");
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains("process."), "{out}");
    let (_, _, serr) = scan(&r, &["--json"], "");
    assert!(!serr.contains("processo concorrente") && !err.contains("processo concorrente"), "{serr}");
}

#[test]
fn p1_flow_skill_writes_the_numbering_and_github_rule() {
    let t = fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../plugins/fullchico/skills/flow/SKILL.md")).unwrap();
    assert!(t.contains("docs/specs/NNN-slug/") && t.contains("maior NNN") && t.contains("+ 1") && t.contains("3 dígitos"), "{t}");
    assert!(t.contains("só pelo PR") && t.contains("sem espelho"), "{t}");
}

/// O setup do Matt escreve o bloco no arquivo que já existe: `CLAUDE.md` ou `AGENTS.md` (o método dele, não o nosso).
#[test]
fn fluxo01_setup_block_in_agents_md_counts_like_the_matt_setup_does() {
    let r = scan_repo("f01-agents");
    fluxo_analysis(&r, &scan_head(&r), serde_json::json!({"signals":[]}));
    write(&r.join("docs/agents/issue-tracker.md"), "# t\n");
    write(&r.join("AGENTS.md"), "# p\n\n## Agent skills\n");
    let (code, out, _) = fluxo(&r, &[], "");
    assert_eq!((code, out.trim()), (0, "nada a instalar"));
    // pior: o título em outro nível ou só citado num parágrafo não conta
    write(&r.join("AGENTS.md"), "# p\n\nveja ## Agent skills no CLAUDE\n### Agent skills\n");
    let (_, out, _) = fluxo(&r, &["--json"], "");
    assert!(out.contains("\"id\": \"setup\""), "{out}");
}

fn git_out(r: &Path, args: &[&str]) -> String {
    String::from_utf8_lossy(&Command::new("git").args(args).current_dir(r).output().unwrap().stdout).trim().to_string()
}

/// O que a camada criou entra num commit dela (o worktree dos implementadores nasce do commit e precisa ver o contrato),
/// e a camada vale sobre esse commit; o que não é da camada fica de fora.
#[test]
fn fluxo01_save_commits_the_layer_files_and_records_the_new_head() {
    let r = scan_repo("f01-commit");
    fluxo_analysis(&r, &scan_head(&r), serde_json::json!({"signals":[]}));
    let (_, _, _) = fluxo(&r, &["--json"], "");
    write(&r.join("docs/agents/issue-tracker.md"), "# t\n");
    write(&r.join("CLAUDE.md"), "# p\n\n## Agent skills\n");
    write(&r.join("src/rascunho.ts"), "x\n");
    let (code, out, err) = fluxo(&r, &["--save"], r#"{"decisions":[{"id":"setup","answer":"yes","applied":["CLAUDE.md","docs/agents/issue-tracker.md"],"removed":[]}],"demands":[]}"#);
    assert_eq!(code, 0, "{out}{err}");
    assert!(git_out(&r, &["log", "-1", "--format=%s"]).contains("preparação flow"), "{out}");
    let status = git_out(&r, &["status", "--porcelain"]);
    assert!(!status.contains("CLAUDE.md") && !status.contains("docs/agents") && status.contains("src/"), "{status}");
    let c: serde_json::Value = serde_json::from_str(&fs::read_to_string(r.join(".git/fullchico/flow.json")).unwrap()).unwrap();
    assert_eq!(c["head"], git_out(&r, &["rev-parse", "HEAD"]).as_str());
}

/// Pior: algo de fora da camada já estava no índice (staged); o motor não o leva junto no commit da camada.
#[test]
fn fluxo01_save_never_commits_what_the_owner_had_staged() {
    let r = scan_repo("f01-staged");
    fluxo_analysis(&r, &scan_head(&r), serde_json::json!({"signals":[]}));
    let (_, _, _) = fluxo(&r, &["--json"], "");
    write(&r.join("src/meu.ts"), "x\n");
    git_out(&r, &["add", "src/meu.ts"]);
    write(&r.join("CLAUDE.md"), "# p\n");
    let (_, out, err) = fluxo(&r, &["--save"], r#"{"decisions":[{"id":"setup","answer":"no","applied":[],"removed":[]}],"demands":[]}"#);
    let committed = git_out(&r, &["show", "--name-only", "--format=", "HEAD"]);
    assert!(!committed.contains("src/meu.ts"), "{committed} {out}{err}");
    assert!(git_out(&r, &["status", "--porcelain"]).contains("src/meu.ts"));
}
