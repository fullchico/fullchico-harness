mod common;
use common::*;

#[test]
fn radar_json_lists_project_machine_catalog_signals() {
    let (home, proj, plugins) = radar_fixture("rad1");
    let (code, out) = radar(&home, &proj, &plugins, &["--json"]);
    assert_eq!(code, 0);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    let project = v["project"].as_array().unwrap();
    let grill = project.iter().find(|s| s["name"] == "grill-me").unwrap();
    assert_eq!(grill["description"], "Interroga o plano");
    assert_eq!(grill["plugin"], "mattpocock-skills");
    assert_eq!(grill["scope"], "project");
    assert_eq!(grill["out_of_belt"], false);
    assert!(project.iter().any(|s| s["name"] == "local" && s["plugin"].is_null()));
    assert!(project.iter().any(|s| s["name"] == "x" && s["out_of_belt"] == true));
    assert!(v.get("machine").is_none(), "skills só da máquina não são candidatas");
    let cat = v["catalog"].as_array().unwrap();
    assert_eq!(cat.len(), 2);
    assert_eq!(cat.iter().find(|c| c["plugin"] == "other").unwrap()["installed"], true);
    assert_eq!(cat.iter().find(|c| c["plugin"] == "novo").unwrap()["installed"], false);
    assert_eq!(cat[0]["marketplace"], "mk");
    assert!(v["signals"].is_object());
}

#[test]
fn radar_signals_follow_project() {
    let (home, proj, plugins) = radar_fixture("rad2");
    write(&proj.join("package.json"), r#"{"dependencies":{"fastify":"4"}}"#);
    write(&proj.join("src/App.tsx"), "x");
    assert!(Command::new("git").arg("-C").arg(&proj).args(["add", "-A"]).status().unwrap().success());
    let v: serde_json::Value = serde_json::from_str(&radar(&home, &proj, &plugins, &["--json"]).1).unwrap();
    let s: Vec<&str> = v["signals"]["signals"].as_array().unwrap().iter().filter_map(|x| x.as_str()).collect();
    assert!(s.contains(&"screen") && s.contains(&"api") && !s.contains(&"database"));
}

#[test]
fn radar_text_lists_and_summarizes_catalog() {
    let (home, proj, plugins) = radar_fixture("rad3");
    let (code, out) = radar(&home, &proj, &plugins, &[]);
    assert_eq!(code, 0);
    assert!(out.contains("Ativas no projeto") && out.contains("grill-me") && out.contains("Interroga o plano"));
    assert!(!out.contains("Só nesta máquina") && !out.contains("xmachine"));
    assert!(out.contains("mk: 2 plugins, 1 instalados"));
    assert!(!out.contains("nao instalado"), "catálogo só resumido no texto");
}

#[test]
fn radar_writes_nothing() {
    let (home, proj, plugins) = radar_fixture("rad4");
    let (a, b) = (snapshot(&home), snapshot(&proj));
    radar(&home, &proj, &plugins, &[]);
    radar(&home, &proj, &plugins, &["--json"]);
    assert_eq!(a, snapshot(&home));
    assert_eq!(b, snapshot(&proj));
}

#[test]
fn radar09_reads_signals_from_contract_and_flags_stale_head() {
    let r = temp("d09-radar");
    git_init(&r);
    commit(&r);
    analise_graph(&r, "d09-radar", false, &[]);
    // Tira os sinais do contrato: se o radar lê dele, ve o que foi gravado, não o que coletaria.
    let file = r.join(".git/fullchico/analysis.json");
    let mut c = contract(&r);
    c["signals"] = serde_json::json!({"stack": "js", "signals": ["database"]});
    fs::write(&file, c.to_string()).unwrap();
    let v = radar_in(&r, &["--json"]);
    assert_eq!(v["signals"]["signals"], serde_json::json!(["database"]));
    assert!(v.get("warning").is_none());
    assert!(v.get("machine").is_none());
    commit(&r);
    let v = radar_in(&r, &["--json"]);
    assert!(v["warning"].as_str().unwrap().contains("desatualizada"));
    assert_ne!(v["signals"]["signals"], serde_json::json!(["database"]), "head diferente: coleta de novo");
}

#[test]
fn radar09_without_contract_warns_and_collects() {
    let r = temp("d09-radar-none");
    git_init(&r);
    write(&r.join("package.json"), r#"{"dependencies":{"fastify":"4"}}"#);
    assert!(Command::new("git").arg("-C").arg(&r).args(["add", "-A"]).status().unwrap().success());
    let v = radar_in(&r, &["--json"]);
    assert!(v["warning"].as_str().unwrap().contains("fullchico analyze` primeiro"));
    assert!(v["signals"]["signals"].as_array().unwrap().iter().any(|s| s == "api"));
}

#[test]
fn radar10_lists_user_plugin_with_scope_user() {
    let (home, proj, plugins) = radar_fixture("rad10");
    let v: serde_json::Value = serde_json::from_str(&radar(&home, &proj, &plugins, &["--json"]).1).unwrap();
    let o = v["project"].as_array().unwrap().iter().find(|s| s["name"] == "o").unwrap();
    assert_eq!((o["scope"].as_str(), o["plugin"].as_str()), (Some("user"), Some("other")));
    let grill = v["project"].as_array().unwrap().iter().filter(|s| s["name"] == "grill-me").collect::<Vec<_>>();
    assert_eq!(grill.len(), 1, "Matt no projeto e no usuário aparece uma vez");
    assert_eq!(grill[0]["scope"], "project");
    assert!(!v["project"].as_array().unwrap().iter().any(|s| s["name"] == "xmachine"));
}
