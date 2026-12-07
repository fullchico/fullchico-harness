mod common;
use common::*;
use serde_json::json;

const WHY: &str = "use caminho relativo à raiz do projeto; segredo e dado pessoal não entram em docs/";

fn write_doc(r: &Path, m: &Path, session: &str, file: &str, content: &str, agent: bool) -> String {
    pre_json(r, m, session, "Write", json!({"file_path": format!("{}/{file}", r.display()), "content": content}), agent)
}

#[test]
fn x1_each_kind_of_exposure_is_denied_in_docs() {
    let (r, m) = tracker_only("x1");
    let cases = [
        ("veja /Users/maria/projeto/src/a.ts", "caminho absoluto"),
        ("veja /home/joao/app/x.rs", "caminho absoluto"),
        ("veja C:\\Users\\Ana\\proj\\a.ts", "caminho absoluto"),
        ("fale com fulano@exemplo.com.br", "e-mail"),
        ("OPENAI=sk-abcdefghijklmnop1234", "chave"),
        ("ANTHROPIC=sk-ant-api03-abcdefghijklmnopqrstu", "chave"),
        ("t=ghp_abcdefghijklmnopqrstuvwxyz0123456789", "token"),
        ("t=gho_abcdefghijklmnopqrstuvwxyz0123456789", "token"),
        ("t=github_pat_11ABCDEFG0123456789abcdef", "token"),
        ("aws=AKIAABCDEFGHIJKLMNOP", "chave"),
        ("-----BEGIN RSA PRIVATE KEY-----\nabc\n-----END RSA PRIVATE KEY-----", "chave privada"),
        ("-----BEGIN PRIVATE KEY-----", "chave privada"),
        ("slack=xoxb-1234567890-abcdefghij", "token"),
        ("slack=xoxp-1234567890-abcdefghij", "token"),
    ];
    for (text, kind) in cases {
        let out = write_doc(&r, &m, "s1", "docs/notas.md", text, false);
        assert_denied_with(&out, &[WHY, "achei:", kind]);
    }
}

#[test]
fn x2_clean_text_and_look_alikes_pass() {
    let (r, m) = tracker_only("x2");
    let clean = [
        "o envio fica em src/mail/send.ts",
        "escreva exemplo@dominio sem TLD",
        "o pacote @types/node e a versão foo@1.2.3",
        "risk-averse e task-list e desk-top-things-and-more",
        "rota /home/profile e src/Users/x/a.ts",
        "a chave sk-curta nao e chave",
        "AKIA curto e ghp_ curto",
        "-----BEGIN CERTIFICATE-----",
    ];
    for text in clean {
        assert_eq!(write_doc(&r, &m, "s1", "docs/notas.md", text, false), "", "{text}");
    }
}

#[test]
fn x3_outside_docs_is_not_checked_and_subagents_are_checked() {
    let (r, m) = tracker_only("x3");
    assert_eq!(write_doc(&r, &m, "s1", "src/a.ts", "path /Users/maria/x/", false), "");
    assert_denied_with(&write_doc(&r, &m, "s1", "docs/specs/001-x/spec.md", "veja /Users/maria/x/", true), &[WHY]);
    assert_denied_with(&write_doc(&r, &m, "s1", "docs/adr/0001-a.md", "fulano@exemplo.com", true), &[WHY]);
}

#[test]
fn x4_edit_multiedit_and_notebook_are_checked() {
    let (r, m) = tracker_only("x4");
    let f = format!("{}/docs/a.md", r.display());
    assert_denied_with(&pre_json(&r, &m, "s1", "Edit", json!({"file_path": f, "old_string": "a", "new_string": "ver /Users/x/y/"}), false), &[WHY]);
    let edits = json!([{"old_string": "a", "new_string": "ok"}, {"old_string": "b", "new_string": "a@b.com"}]);
    assert_denied_with(&pre_json(&r, &m, "s1", "MultiEdit", json!({"file_path": f, "edits": edits}), false), &[WHY, "e-mail"]);
    let nb = format!("{}/docs/n.ipynb", r.display());
    assert_denied_with(&pre_json(&r, &m, "s1", "NotebookEdit", json!({"notebook_path": nb, "new_source": "ghp_abcdefghijklmnopqrstuvwxyz0123"}), false), &[WHY]);
}

#[test]
fn x5_a_literal_value_from_the_env_file_is_denied_when_long_enough() {
    let (r, m) = tracker_only("x5");
    write(&r.join(".env"), "# c\nDB_PASS=\"hunter2-secret-value\"\nPORT=3000\nexport TOKEN=abcd1234efgh\nSHORT=abc123\n");
    let out = write_doc(&r, &m, "s1", "docs/a.md", "a senha é hunter2-secret-value", false);
    assert_denied_with(&out, &[WHY, ".env"]);
    assert_denied_with(&write_doc(&r, &m, "s1", "docs/a.md", "tok abcd1234efgh", true), &[WHY, ".env"]);
    assert_eq!(write_doc(&r, &m, "s1", "docs/a.md", "porta 3000 e abc123", false), "", "valor com menos de 8 caracteres não conta");
    assert_eq!(write_doc(&r, &m, "s1", "src/a.ts", "hunter2-secret-value", false), "");
}

#[test]
fn x6_terminal_write_into_docs_is_checked_by_the_snapshot() {
    let (r, m) = tracker_only("x6");
    let out = bash_cycle(&r, &m, "s1", "mkdir -p docs && echo 'veja /Users/maria/x/y' > docs/a.md", false);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap_or_else(|_| panic!("sem bloqueio: {out:?}"));
    assert_eq!(v["decision"], "block");
    let why = v["reason"].as_str().unwrap();
    assert!(why.contains(WHY) && why.contains("docs/a.md") && why.contains("caminho absoluto"), "{why}");
    // limpo passa
    assert_eq!(bash_cycle(&r, &m, "s1", "echo 'veja src/a.ts' > docs/b.md", false), "");
    // o subagente também é conferido
    let out = bash_cycle(&r, &m, "s2", "echo 'a@b.com' > docs/c.md", true);
    assert!(out.contains("block") && out.contains("e-mail"), "{out}");
    assert_eq!(bash_cycle(&r, &m, "s2", "echo 'limpo' > docs/d.md", true), "");
}
