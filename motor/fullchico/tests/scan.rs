mod common;
use common::*;

#[test]
fn scan01_without_analysis_exits_2() {
    let r = scan_repo("s01-none");
    let (code, _, err) = scan(&r, &[], "");
    assert_eq!(code, 2);
    assert!(err.contains("fullchico analyze"));
}

#[test]
fn scan01_stale_head_exits_2() {
    let r = scan_repo("s01-stale");
    fake_analysis(&r, &scan_head(&r));
    commit(&r);
    let (code, _, err) = scan(&r, &[], "");
    assert_eq!(code, 2);
    assert!(err.contains("de novo"));
}

#[test]
fn scan01_agenda_has_four_kinds_in_order() {
    let r = scan_repo("s01-agenda");
    write(&r.join("CLAUDE.md"), "# projeto\nnada util\n");
    fake_analysis(&r, &scan_head(&r));
    let (code, out, _) = scan(&r, &["--json"], "");
    assert_eq!(code, 0);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    let items = v["items"].as_array().unwrap();
    let kinds: Vec<&str> = items.iter().map(|i| i["kind"].as_str().unwrap()).collect();
    let mut dedup = kinds.clone();
    dedup.dedup();
    assert_eq!(dedup, ["claude", "domain", "architecture", "demand"]);
    assert!(!items.iter().any(|i| i["id"] == "setup"), "setup saiu do scan (vive no fluxo)");
    assert_eq!(items.iter().find(|i| i["id"] == "domain").unwrap()["skill"], "grill-with-docs");
    assert_eq!(items.iter().find(|i| i["id"] == "architecture").unwrap()["skill"], "improve-codebase-architecture");
    assert!(items.iter().any(|i| i["id"] == "claude.commands"));
    assert_eq!(items.iter().filter(|i| i["kind"] == "demand").count(), 3);
    let (_, text, _) = scan(&r, &[], "");
    assert!(text.contains("architecture") && text.contains("demand"));
}

#[test]
fn scan01_organized_project_has_empty_agenda() {
    let r = scan_repo("s01-empty");
    write(&r.join("CLAUDE.md"), "rode npm test e npm run dev\n");
    write(&r.join("GLOSSARY.md"), "# g\n");
    write(&r.join("docs/adr/0001.md"), "# a\n");
    write(&r.join(".claude/settings.json"), r#"{"permissions":{"allow":["Bash(npm test)"]}}"#);
    let doc = serde_json::json!({"version":1,"head":scan_head(&r),"findings":[],"scripts":{"w":{"test":"jest"}},"graph":null});
    write(&r.join(".git/fullchico/analysis.json"), &doc.to_string());
    let (code, out, _) = scan(&r, &[], "");
    assert_eq!((code, out.trim()), (0, "nada a organizar"));
}

#[test]
fn scan01_save_writes_contract_and_radar_shows_it() {
    let r = scan_repo("s01-save");
    fake_analysis(&r, &scan_head(&r));
    let (_, agenda, _) = scan(&r, &["--json"], "");
    let agenda: serde_json::Value = serde_json::from_str(&agenda).unwrap();
    let decisions: Vec<_> = agenda["items"].as_array().unwrap().iter().map(|i| serde_json::json!({"id": i["id"], "answer": "yes", "applied": if i["id"] == "domain" { vec!["GLOSSARY.md"] } else { vec![] }})).collect();
    let n = decisions.len();
    let domain = decisions.iter().position(|d| d["id"] == "domain").unwrap();
    let input = serde_json::json!({"decisions": decisions, "demands": [{"title": "lint", "evidence": "sem lint"}]}).to_string();
    let (code, _, _) = scan(&r, &["--save"], &input);
    assert_eq!(code, 0);
    let c: serde_json::Value = serde_json::from_str(&fs::read_to_string(r.join(".git/fullchico/scan.json")).unwrap()).unwrap();
    assert_eq!(c["head"], scan_head(&r).as_str());
    assert!(c["generated_at"].is_number());
    assert_eq!(c["decisions"][domain]["id"], "domain");
    assert_eq!(c["demands"][0]["title"], "lint");
    let v = radar_in(&r, &["--json"]);
    assert_eq!(v["scan"]["decisions"].as_array().unwrap().len(), n);
    assert_eq!(v["scan"]["demands"].as_array().unwrap().len(), 1);
    let (home, _, plugins) = radar_fixture("s01-radar-text");
    let text = radar(&home, &r, &plugins, &[]).1;
    assert!(text.contains(&format!("decisões: {n}")) && text.contains("demandas: 1"));
    commit(&r);
    assert!(radar_in(&r, &["--json"]).get("scan").is_none(), "head diferente: sem seção scan");
}

#[test]
fn scan01_save_invalid_writes_nothing() {
    let r = scan_repo("s01-bad");
    fake_analysis(&r, &scan_head(&r));
    for input in [
        r#"{"decisions":[{"id":"nao-existe","answer":"yes","applied":[]}],"demands":[]}"#,
        r#"{"decisions":[{"id":"domain","answer":1,"applied":[]}],"demands":[]}"#,
        r#"{"decisions":[],"demands":[{"title":"x"}]}"#,
        "nao e json",
    ] {
        let (code, _, _) = scan(&r, &["--save"], input);
        assert_eq!(code, 2, "{input}");
        assert!(!r.join(".git/fullchico/scan.json").exists());
    }
}

// ---- scan ticket 02: ajustes da prova ----

#[test]
fn scan02_fix_keeps_key_order_of_settings() {
    let r = temp("s02-order");
    git_init(&r);
    write(&r.join(".claude/settings.json"), r#"{"zeta":1,"permissions":{"allow":["Bash(ls)"]},"alpha":{"z":1,"a":2}}"#);
    let (home, m) = (temp("s02-order-h"), matt("s02-order-m"));
    doctor(&r, &["--fix"], &m, &home);
    let s: serde_json::Value = serde_json::from_str(&fs::read_to_string(r.join(".claude/settings.json")).unwrap()).unwrap();
    let keys: Vec<&str> = s.as_object().unwrap().keys().map(String::as_str).collect();
    assert_eq!(keys, ["zeta", "permissions", "alpha", "env", "model"]);
    let inner: Vec<&str> = s["alpha"].as_object().unwrap().keys().map(String::as_str).collect();
    assert_eq!(inner, ["z", "a"]);
}

#[cfg(unix)]
#[test]
fn scan02_write_keeps_file_mode() {
    use std::os::unix::fs::PermissionsExt;
    let r = temp("s02-mode");
    git_init(&r);
    let f = r.join(".claude/settings.json");
    write(&f, r#"{"a":1}"#);
    fs::set_permissions(&f, fs::Permissions::from_mode(0o755)).unwrap();
    let (home, m) = (temp("s02-mode-h"), matt("s02-mode-m"));
    doctor(&r, &["--fix"], &m, &home);
    assert!(fs::read_to_string(&f).unwrap().contains("ultra"));
    assert_eq!(fs::metadata(&f).unwrap().permissions().mode() & 0o777, 0o755);
}

#[test]
fn scan02_claude_md_imports_count_for_commands() {
    let r = scan_repo("s02-import");
    write(&r.join("CLAUDE.md"), "# projeto\n@AGENTS.md\n");
    write(&r.join("AGENTS.md"), "rode pnpm test e pnpm run dev\n");
    fake_analysis(&r, &scan_head(&r));
    let (_, out, _) = scan(&r, &["--json"], "");
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    let items = v["items"].as_array().unwrap();
    assert!(!items.iter().any(|i| i["id"] == "claude.commands"), "{out}");
    assert!(!items.iter().any(|i| i["id"] == "claude.agents"), "{out}");
    write(&r.join("CLAUDE.md"), "# projeto\n");
    let (_, out, _) = scan(&r, &["--json"], "");
    assert!(out.contains("claude.commands"), "{out}");
}

#[test]
fn scan02_setup_is_never_in_scan_agenda() {
    let r = scan_repo("s02-setup");
    write(&r.join("CLAUDE.md"), "# p\nrode npm test e npm run dev\n");
    fake_analysis(&r, &scan_head(&r));
    let (_, out, _) = scan(&r, &["--json"], "");
    assert!(!out.contains("\"id\": \"setup\""), "{out}");
}

#[test]
fn scan02_save_requires_every_agenda_id() {
    let r = scan_repo("s02-all");
    fake_analysis(&r, &scan_head(&r));
    let (_, out, _) = scan(&r, &["--json"], "");
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    let ids: Vec<String> = v["items"].as_array().unwrap().iter().map(|i| i["id"].as_str().unwrap().to_string()).collect();
    assert!(ids.len() > 1);
    let dec = |ids: &[String]| serde_json::json!({"decisions": ids.iter().map(|i| serde_json::json!({"id":i,"answer":"s","applied":[]})).collect::<Vec<_>>(), "demands": []}).to_string();
    let (code, _, err) = scan(&r, &["--save"], &dec(&ids[1..]));
    assert_eq!(code, 2);
    assert!(err.contains(&ids[0]), "{err}");
    assert!(!r.join(".git/fullchico/scan.json").exists());
    let (code, _, err) = scan(&r, &["--save"], &dec(&ids));
    assert_eq!(code, 0, "{err}");
}

#[test]
fn scan03_json_snapshots_agenda_and_save_validates_against_it() {
    let r = scan_repo("s03-snap");
    fake_analysis(&r, &scan_head(&r));
    let (_, agenda, _) = scan(&r, &["--json"], "");
    let snap: serde_json::Value = serde_json::from_str(&fs::read_to_string(r.join(".git/fullchico/scan.agenda.json")).unwrap()).unwrap();
    assert_eq!(snap["head"], scan_head(&r).as_str());
    assert!(snap["items"].as_array().unwrap().iter().any(|i| i["id"] == "domain"));
    // o dono aplica o domínio: o item sai da pauta viva, mas o --save ainda o traz.
    write(&r.join("GLOSSARY.md"), "# g\n");
    write(&r.join("docs/adr/0001.md"), "# a\n");
    let input = serde_json::json!({"decisions": decisions_for(&agenda), "demands": []}).to_string();
    let (code, _, err) = scan(&r, &["--save"], &input);
    assert_eq!(code, 0, "{err}");
    assert!(r.join(".git/fullchico/scan.json").exists());
}

#[test]
fn scan03_save_without_snapshot_validates_against_live() {
    let r = scan_repo("s03-live");
    fake_analysis(&r, &scan_head(&r));
    let input = serde_json::json!({"decisions": [{"id": "domain", "answer": "yes", "applied": []}], "demands": []}).to_string();
    let (code, _, err) = scan(&r, &["--save"], &input);
    assert_eq!(code, 2);
    assert!(err.contains("faltam decisões"));
}

#[test]
fn scan03_skills_valid_saved_and_radar_shows_accepted() {
    let r = scan_repo("s03-skills");
    let home = temp("s03-skills-home");
    fs::create_dir_all(home.join(".claude/plugins/marketplaces/mkt")).unwrap();
    fake_analysis(&r, &scan_head(&r));
    let (_, agenda, _) = scan_home(&r, &home, &["--json"], "");
    let input = serde_json::json!({"decisions": decisions_for(&agenda), "demands": [], "skills": [
        {"plugin": "lint-pack@mkt", "gap": "revisão: sem lint", "answer": "yes"},
        {"plugin": "outro@mkt", "gap": "teste", "answer": "no"}]}).to_string();
    let (code, _, err) = scan_home(&r, &home, &["--save"], &input);
    assert_eq!(code, 0, "{err}");
    let c: serde_json::Value = serde_json::from_str(&fs::read_to_string(r.join(".git/fullchico/scan.json")).unwrap()).unwrap();
    assert_eq!(c["skills"].as_array().unwrap().len(), 2);
    let v = radar_in(&r, &["--json"]);
    let shown = v["scan"]["skills"].as_array().unwrap();
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0]["plugin"], "lint-pack@mkt");
}

#[test]
fn scan03_skills_invalid_exit_2_and_write_nothing() {
    let r = scan_repo("s03-skills-bad");
    let home = temp("s03-skills-bad-home");
    fs::create_dir_all(home.join(".claude/plugins/marketplaces/mkt")).unwrap();
    fake_analysis(&r, &scan_head(&r));
    let (_, agenda, _) = scan_home(&r, &home, &["--json"], "");
    for skill in [
        serde_json::json!({"plugin": "semarroba", "gap": "x", "answer": "yes"}),
        serde_json::json!({"plugin": "p@desconhecido", "gap": "x", "answer": "yes"}),
        serde_json::json!({"plugin": "p@../mkt", "gap": "x", "answer": "yes"}),
        serde_json::json!({"plugin": "p@mkt", "gap": "x", "answer": "talvez"}),
        serde_json::json!({"plugin": "p@mkt", "answer": "yes"}),
    ] {
        let input = serde_json::json!({"decisions": decisions_for(&agenda), "demands": [], "skills": [skill]}).to_string();
        let (code, _, _) = scan_home(&r, &home, &["--save"], &input);
        assert_eq!(code, 2, "{input}");
        assert!(!r.join(".git/fullchico/scan.json").exists());
    }
}

#[test]
fn scan03_broken_ref_finding_becomes_claude_item() {
    let r = scan_repo("s03-ref");
    write(&r.join("CLAUDE.md"), "rode npm test\n");
    let f = serde_json::json!({"id": "project.broken-ref", "level": "recommended", "ok": false, "title": "t", "detail": "CLAUDE.md cita docs/x.md (esperado em docs/x.md)", "fix": "crie"});
    let doc = serde_json::json!({"version":1,"head":scan_head(&r),"findings":[f],"scripts":{"w":{"test":"jest"}},"graph":null});
    write(&r.join(".git/fullchico/analysis.json"), &doc.to_string());
    let (_, out, _) = scan(&r, &["--json"], "");
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    let it = v["items"].as_array().unwrap().iter().find(|i| i["id"] == "claude.broken-ref").expect("item");
    assert_eq!(it["kind"], "claude");
    assert!(it["evidence"].as_str().unwrap().contains("docs/x.md"));
}

/// Roda o scan --json com uma análise mínima e devolve os ids da pauta.
fn scan_ids(name: &str, scripts: serde_json::Value, findings: serde_json::Value, setup: impl Fn(&std::path::Path)) -> Vec<String> {
    let r = scan_repo(name);
    setup(&r);
    let doc = serde_json::json!({"version":1,"head":scan_head(&r),"findings":findings,"scripts":scripts,"graph":null});
    write(&r.join(".git/fullchico/analysis.json"), &doc.to_string());
    let (_, out, _) = scan(&r, &["--json"], "");
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    v["items"].as_array().unwrap().iter().map(|i| i["id"].as_str().unwrap().to_string()).collect()
}

fn has(ids: &[String], id: &str) -> bool {
    ids.iter().any(|i| i == id)
}

#[test]
fn scan06_missing_test_script_becomes_demand() {
    let f = serde_json::json!([{"id":"project.script.test","level":"recommended","ok":false,"title":"Script de teste","detail":"sem teste","fix":"crie"}]);
    let ids = scan_ids("s06-test", serde_json::json!({}), f, |_| {});
    assert!(has(&ids, "demand.project.script.test"), "{ids:?}");
}

#[test]
fn scan06_dot_claude_claude_md_counts() {
    let ids = scan_ids("s06-dotclaude", serde_json::json!({"w":{"test":"jest"}}), serde_json::json!([]), |r| {
        write(&r.join(".claude/CLAUDE.md"), "rode npm test\n");
    });
    assert!(!has(&ids, "claude.missing") && !has(&ids, "claude.commands"), "{ids:?}");
    let ids = scan_ids("s06-none", serde_json::json!({}), serde_json::json!([]), |_| {});
    assert!(has(&ids, "claude.missing"), "{ids:?}");
}

#[test]
fn scan06_commands_match_whole_words() {
    let ids = scan_ids("s06-words", serde_json::json!({"w":{"test":"jest","dev":"next dev"}}), serde_json::json!([]), |r| {
        write(&r.join("CLAUDE.md"), "Usamos o latest em development.\n");
    });
    assert!(has(&ids, "claude.commands"), "{ids:?}");
}

#[test]
fn scan06_permissions_whole_word_and_wildcard_is_not_a_rule() {
    let run = |name: &str, allow: &str| {
        scan_ids(name, serde_json::json!({"w":{"test":"jest"}}), serde_json::json!([]), |r| {
            write(&r.join("CLAUDE.md"), "rode npm test\n");
            write(&r.join(".claude/settings.json"), &format!(r#"{{"permissions":{{"allow":["{allow}"]}}}}"#));
        })
    };
    assert!(has(&run("s06-p1", "Bash(*)"), "claude.permissions"));
    assert!(has(&run("s06-p2", "Bash(npm install latest)"), "claude.permissions"));
    assert!(!has(&run("s06-p3", "Bash(npm run test:*)"), "claude.permissions"));
}

#[test]
fn scan06_garbage_settings_do_not_break_scan() {
    let ids = scan_ids("s06-garbage", serde_json::json!({"w":{"test":"jest"}}), serde_json::json!([]), |r| {
        write(&r.join("CLAUDE.md"), "rode npm test\n");
        write(&r.join(".claude/settings.json"), "{ não é json");
    });
    assert!(has(&ids, "claude.permissions"), "{ids:?}");
}

#[test]
fn scan12_competing_process_with_flow_saved_does_not_warn() {
    let r = scan_repo("s12-fluxo");
    let doc = serde_json::json!({"version":1,"head":scan_head(&r),"findings":[],"scripts":{},"graph":null,"process":three_types()});
    write(&r.join(".git/fullchico/analysis.json"), &doc.to_string());
    let (_, _, err) = scan(&r, &[], "");
    assert!(err.contains("sem flow.json"), "sem flow.json avisa: {err}");
    // o fluxo foi gravado num head antigo (o commit do fluxo mudou o head): a decisão do dono continua valendo
    write(&r.join(".git/fullchico/flow.json"), r#"{"version":1,"head":"antigo","generated_at":1764720000,"decisions":[],"demands":[]}"#);
    let (_, _, err) = scan(&r, &[], "");
    assert!(!err.contains("flow"), "{err}");
}
