//! Registro — submódulo mcp: .mcp.json.
mod common;
use common::reg::*;
use common::*;

#[test]
fn mcp_enters_dot_mcp_json_and_leaves_with_the_map() {
    let r = git_repo("reg-v");
    write(&r.join(".mcp.json"), r#"{"mcpServers":{"time":{"command":"x"}}}"#);
    cfg(&r, r#"{"mcp":{"browser":{"command":"npx","args":["-y","pw"],"env":{"TOKEN":"${PW_TOKEN}"}},"docs":{"type":"http","url":"https://x.dev/mcp"}}}"#);
    accept(&r, &["mcp.browser", "mcp.docs"]);
    let (code, out) = reg_cmd(&r, "apply", &[]);
    assert_eq!(code, 0, "{out}");
    let m = json_of(&r, ".mcp.json");
    assert_eq!(m["mcpServers"]["time"]["command"], "x");
    assert_eq!(m["mcpServers"]["browser"]["env"]["TOKEN"], "${PW_TOKEN}");
    assert_eq!(m["mcpServers"]["docs"]["type"], "http");
    assert_eq!(read_cfg(&r)["owned"]["mcp"], serde_json::json!(["browser", "docs"]));
    let before = fs::read_to_string(r.join(".mcp.json")).unwrap();
    assert!(reg_cmd(&r, "apply", &[]).1.contains("sem mudança"));
    assert_eq!(fs::read_to_string(r.join(".mcp.json")).unwrap(), before);
    cfg(&r, &read_cfg(&r).to_string().replace(r#""docs":{"type":"http","url":"https://x.dev/mcp"}"#, r#""docs2":{"type":"http","url":"https://y.dev/mcp"}"#));
    accept(&r, &["mcp.docs2"]);
    reg_cmd(&r, "apply", &[]);
    let names: Vec<_> = json_of(&r, ".mcp.json")["mcpServers"].as_object().unwrap().keys().cloned().collect();
    assert_eq!(names, ["time", "browser", "docs2"]);
}

#[test]
fn mcp_refuses_url_without_type_and_literal_tokens() {
    let r = git_repo("reg-w");
    cfg(&r, r#"{"mcp":{"a":{"url":"https://x.dev"},"b":{"command":"x","env":{"K":"sk-abcdef1234567890"}},"c":{"type":"http","url":"https://x.dev","headers":{"Authorization":"Bearer abc123"}},"d":{"command":"x","env":{"K":"${OK}"}}}}"#);
    accept(&r, &["mcp.a", "mcp.b", "mcp.c", "mcp.d"]);
    let (code, out) = reg_cmd(&r, "apply", &[]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("type") && out.contains("${VAR}"), "{out}");
    let names: Vec<_> = json_of(&r, ".mcp.json")["mcpServers"].as_object().unwrap().keys().cloned().collect();
    assert_eq!(names, ["d"]);
}

fn applied_names(r: &std::path::Path) -> Vec<String> {
    json_of(r, ".mcp.json")["mcpServers"].as_object().map(|m| m.keys().cloned().collect()).unwrap_or_default()
}

#[test]
fn mcp_refuses_a_definition_that_is_not_an_object() {
    let r = git_repo("reg-mcp-obj");
    cfg(&r, r#"{"mcp":{"texto":"npx x","lista":["npx","x"],"ok":{"command":"x"}}}"#);
    accept(&r, &["mcp.texto", "mcp.lista", "mcp.ok"]);
    let (code, out) = reg_cmd(&r, "apply", &[]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("texto: a definição não é um objeto") && out.contains("lista: a definição não é um objeto"), "{out}");
    assert_eq!(applied_names(&r), ["ok"]);
}

#[test]
fn mcp_refuses_a_server_with_neither_command_nor_url() {
    let r = git_repo("reg-mcp-neither");
    cfg(&r, r#"{"mcp":{"vazio":{},"so-args":{"args":["x"]},"so-type":{"type":"http"},"cmd-vazio":{"command":""},"ok":{"command":"x"}}}"#);
    accept(&r, &["mcp.vazio", "mcp.so-args", "mcp.so-type", "mcp.cmd-vazio", "mcp.ok"]);
    let (code, out) = reg_cmd(&r, "apply", &[]);
    assert_eq!(code, 1, "{out}");
    for name in ["vazio", "so-args", "so-type", "cmd-vazio"] {
        assert!(out.contains(&format!("{name}: precisa de `command`")), "{name}: {out}");
    }
    assert_eq!(applied_names(&r), ["ok"]);
}

#[test]
fn mcp_refuses_every_known_secret_prefix_and_accepts_variables() {
    let r = git_repo("reg-mcp-secrets");
    let secrets = [
        ("ghp", "ghp_abcdef1234567890"),
        ("gho", "gho_abcdef1234567890"),
        ("pat", "github_pat_abcdef1234567890"),
        ("slack-bot", "xoxb-1234-abcdef"),
        ("slack-user", "xoxp-1234-abcdef"),
        ("aws", "AKIAIOSFODNN7EXAMPLE"),
        ("google", "AIzaSyA1234567890abcdef"),
        ("gitlab", "glpat-abcdef1234567890"),
        ("bearer-minusculo", "bearer abc123"),
    ];
    let mut servers = serde_json::Map::new();
    for (name, value) in secrets {
        // fundo da estrutura: o segredo está dentro de `args` e de `env`, não só no nível de cima
        servers.insert(name.into(), serde_json::json!({"command": "x", "args": [value], "env": {"K": "ok"}}));
    }
    servers.insert("variavel".into(), serde_json::json!({"command": "x", "env": {"GH": "ghp_${TOKEN}", "A": "Bearer ${TOKEN}"}}));
    cfg(&r, &serde_json::json!({"mcp": servers}).to_string());
    let ids: Vec<String> = servers.keys().map(|k| format!("mcp.{k}")).collect();
    accept(&r, &ids.iter().map(String::as_str).collect::<Vec<_>>());
    let (code, out) = reg_cmd(&r, "apply", &[]);
    assert_eq!(code, 1, "{out}");
    for (name, _) in secrets {
        assert!(out.contains(&format!("{name}: um valor parece token/segredo literal")), "{name}: {out}");
    }
    assert_eq!(applied_names(&r), ["variavel"], "só a referência a variável entra");
    assert!(!fs::read_to_string(r.join(".mcp.json")).unwrap().contains("abcdef1234567890"));
}
