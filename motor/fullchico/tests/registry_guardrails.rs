//! Registro — submódulo guardrails: regras de permissão.
mod common;
use common::reg::*;
use common::*;

#[test]
fn guardrails_enter_permissions_without_duplicating_and_leave_only_ours() {
    let r = git_repo("reg-t");
    write(&r.join(".claude/settings.json"), r#"{"permissions":{"allow":["Bash(ls *)"],"deny":["Read(./.env)"],"defaultMode":"plan"}}"#);
    cfg(&r, r#"{"guardrails":{"allow":["Bash(npm test *)","Bash(ls *)"],"deny":["Read(./.env)","Read(./secrets/**)"],"ask":["mcp__repo__push"]}}"#);
    accept(&r, &["guardrails.allow:Bash(npm test *)", "guardrails.allow:Bash(ls *)", "guardrails.deny:Read(./.env)", "guardrails.deny:Read(./secrets/**)", "guardrails.ask:mcp__repo__push"]);
    let (code, out) = reg_cmd(&r, "apply", &[]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("do time"), "{out}");
    let p = json_of(&r, ".claude/settings.json")["permissions"].clone();
    assert_eq!(p["allow"], serde_json::json!(["Bash(ls *)", "Bash(npm test *)"]));
    assert_eq!(p["deny"], serde_json::json!(["Read(./.env)", "Read(./secrets/**)"]));
    assert_eq!(p["ask"], serde_json::json!(["mcp__repo__push"]));
    assert_eq!(p["defaultMode"], "plan");
    let owned = read_cfg(&r)["owned"]["permissions"].clone();
    assert_eq!(owned.as_array().unwrap().len(), 3, "{owned}");
    let before = fs::read_to_string(r.join(".claude/settings.json")).unwrap();
    assert!(reg_cmd(&r, "apply", &[]).1.contains("sem mudança"));
    assert_eq!(fs::read_to_string(r.join(".claude/settings.json")).unwrap(), before);
    cfg(&r, r#"{"version":1,"owned":{"permissions":["allow:Bash(npm test *)","deny:Read(./secrets/**)","ask:mcp__repo__push"]}}"#);
    reg_cmd(&r, "apply", &[]);
    let p = json_of(&r, ".claude/settings.json")["permissions"].clone();
    assert_eq!(p["allow"], serde_json::json!(["Bash(ls *)"]));
    assert_eq!(p["deny"], serde_json::json!(["Read(./.env)"]));
    assert_eq!(p["ask"], serde_json::json!([]));
}

#[test]
fn malformed_guardrails_are_refused() {
    let r = git_repo("reg-u");
    // cada regra ruim tem o próprio aceite: o que a recusa é a validação, não a falta de `yes`
    cfg(&r, r#"{"guardrails":{"allow":["Bash(npm test","Foo(x)"," Read(./pad)","mcp__x(y)","mcp__","Read(./ok)"],"block":["Read(./y)"]}}"#);
    accept(&r, &["guardrails.allow:Bash(npm test", "guardrails.allow:Foo(x)", "guardrails.allow: Read(./pad)", "guardrails.allow:mcp__x(y)", "guardrails.allow:mcp__", "guardrails.allow:Read(./ok)", "guardrails.block:Read(./y)"]);
    let (code, out) = reg_cmd(&r, "apply", &[]);
    assert_eq!(code, 1, "{out}");
    assert!(!out.contains("sem aceite do dono"), "tudo estava aceito; a recusa é da validação: {out}");
    assert!(out.contains("Bash(npm test") && out.contains("precisa terminar em `)`"), "regra sem `)` final: {out}");
    assert!(out.contains("Foo(x)") && out.contains("ferramenta `Foo` desconhecida"), "{out}");
    assert!(out.contains("espaço nas pontas"), "regra com espaço nas pontas: {out}");
    assert!(out.contains("mcp__x(y)") && out.contains("sem parênteses"), "regra mcp com parênteses: {out}");
    assert!(out.contains("lista `block` desconhecida"), "lista desconhecida: {out}");
    let settings = json_of(&r, ".claude/settings.json");
    assert_eq!(settings["permissions"]["allow"], serde_json::json!(["Read(./ok)"]));
    assert!(settings["permissions"].get("block").is_none(), "{settings}");
}

#[test]
fn an_empty_guardrail_rule_cannot_be_accepted_nor_applied() {
    let r = git_repo("reg-u2");
    cfg(&r, r#"{"guardrails":{"deny":[""]}}"#);
    // o aceite recusa o id sem regra, então a regra vazia nunca chega ao settings
    let (code, out) = save(&r, r#"{"decisions":[{"id":"guardrails.deny:","answer":"yes","content":""}]}"#);
    assert_eq!(code, 2, "{out}");
    let (code, out) = reg_cmd(&r, "apply", &[]);
    assert_eq!(code, 1, "{out}");
    let settings = fs::read_to_string(r.join(".claude/settings.json")).unwrap_or_default();
    assert!(!settings.contains("\"\""), "a regra vazia não entra: {settings}");
}

#[test]
fn guardrail_rule_enters_only_with_its_own_yes() {
    let r = git_repo("reg-ac");
    cfg(&r, r#"{"guardrails":{"deny":["Read(./.env)","Read(./secrets/**)"]}}"#);
    accept(&r, &["guardrails.deny:Read(./.env)"]);
    let (code, out) = reg_cmd(&r, "apply", &[]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("sem aceite do dono: guardrails.deny:Read(./secrets/**)"), "{out}");
    assert_eq!(json_of(&r, ".claude/settings.json")["permissions"]["deny"], serde_json::json!(["Read(./.env)"]));
    accept(&r, &["guardrails.deny:Read(./secrets/**)"]);
    reg_cmd(&r, "apply", &[]);
    assert_eq!(json_of(&r, ".claude/settings.json")["permissions"]["deny"], serde_json::json!(["Read(./.env)", "Read(./secrets/**)"]));
}
