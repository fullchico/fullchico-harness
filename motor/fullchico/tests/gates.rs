//! Gates: exigem prova antes de um passo. Aqui o conferidor roda de verdade, contra um registro de conversa montado no teste.
mod common;
use common::reg::*;
use common::*;
use serde_json::{json, Value};

fn motor(r: &Path, args: &[&str], stdin: &str) -> (i32, String) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_fullchico"))
        .args(args).current_dir(r).env("HOME", r.join(".home"))
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    let _ = child.stdin.take().unwrap().write_all(stdin.as_bytes());
    let o = child.wait_with_output().unwrap();
    (o.status.code().unwrap_or(-1), format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)))
}

/// Um projeto com o gate gravado e a conversa que o conferidor lê.
struct Cena {
    r: PathBuf,
    linhas: Vec<Value>,
    event: &'static str,
}

impl Cena {
    fn nova(name: &str, gate: Value) -> Cena {
        let r = git_repo(name).canonicalize().unwrap();
        let (c, out) = motor(&r, &["add", "gate", "g"], &gate.to_string());
        assert_eq!(c, 0, "{out}");
        let event = if gate["antes_de"]["encerrar"] == true { "Stop" } else { "PreToolUse" };
        Cena { r, linhas: vec![], event }
    }
    /// Uma ação já concluída. A hora anda um segundo por ação e começa no futuro: arquivo criado no teste é sempre anterior.
    fn fez(&mut self, tool: &str, input: Value, ok: bool, result: Value) -> &mut Self {
        let n = self.linhas.len();
        let hora = |s: usize| format!("2099-01-01T00:{:02}:{:02}.000Z", s / 60, s % 60);
        let image = result["type"] == "image";
        let content = if image { json!([{"type": "image"}]) } else { json!("x") };
        self.linhas.push(json!({"timestamp": hora(n), "message": {"content": [{"type": "tool_use", "id": n.to_string(), "name": tool, "input": input}]}}));
        self.linhas.push(json!({"timestamp": hora(n + 1), "toolUseResult": result, "message": {"content": [{"type": "tool_result", "tool_use_id": n.to_string(), "is_error": !ok, "content": content}]}}));
        self
    }
    fn bash(&mut self, cmd: &str, ok: bool) -> &mut Self {
        self.fez("Bash", json!({"command": cmd}), ok, json!({}))
    }
    fn leu(&mut self, f: &str, linhas: usize, total: usize) -> &mut Self {
        let p = self.r.join(f);
        self.fez("Read", json!({"file_path": p}), true, json!({"type": "text", "file": {"startLine": 1, "numLines": linhas, "totalLines": total}}))
    }
    fn dispara(&self, tool: &str, input: Value, stop_active: bool) -> Value {
        let t = self.r.join("conversa.jsonl");
        write(&t, &self.linhas.iter().map(|l| l.to_string() + "\n").collect::<String>());
        let cmd = json_of(&self.r, ".claude/settings.json")["hooks"][self.event][0]["hooks"][0]["command"].as_str().unwrap().to_string();
        let entrada = json!({"session_id": self.r, "transcript_path": t, "cwd": self.r, "tool_name": tool, "tool_input": input, "stop_hook_active": stop_active});
        let mut c = Command::new("sh").args(["-c", &cmd]).env("CLAUDE_PROJECT_DIR", &self.r).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        c.stdin.take().unwrap().write_all(entrada.to_string().as_bytes()).unwrap();
        let o = c.wait_with_output().unwrap();
        assert!(o.status.success());
        serde_json::from_slice(&o.stdout).unwrap_or(Value::Null)
    }
    fn nega(&self, cmd: &str) -> bool {
        self.dispara("Bash", json!({"command": cmd}), false)["hookSpecificOutput"]["permissionDecision"] == "deny"
    }
}

#[test]
fn happy_command_gate_opens_only_with_a_real_pass_after_the_last_edit() {
    let mut c = Cena::nova("gate-cmd", json!({"antes_de": {"comando": "git push"}, "exige": [{"comando_passou": "npm test"}]}));
    assert!(c.nega("git push origin main"), "sem prova");
    c.bash("npm test | tail -5", true).bash("npm test || true", true).bash("npm test; echo ok", true).bash("echo 'npm test'", true);
    assert!(c.nega("git push"), "rodada que esconde a falha não é prova");
    c.bash("npm test", false);
    assert!(c.nega("git push"), "falhou");
    c.bash("cd app && npm test 2>&1", true);
    assert!(!c.nega("git push"), "passou");
    let f = c.r.join("a.js");
    c.fez("Edit", json!({"file_path": f}), true, json!({}));
    assert!(c.nega("git push"), "editou depois");
}

#[test]
fn worst_the_step_is_found_in_disguise_and_plain_text_is_free() {
    let c = Cena::nova("gate-forma", json!({"antes_de": {"comando": "git push"}, "exige": [{"comando_passou": "npm test"}]}));
    for cmd in ["git -C /x push", "cd a && git push", "FOO=1 git push", "sh -c 'git push'", "/usr/bin/git push", "echo a\ngit push", "echo \"$(git push)\"", "bash <<EOF\ngit push\nEOF"] {
        assert!(c.nega(cmd), "devia trancar: {cmd}");
    }
    for cmd in ["git status", "git stash push", "git commit -m 'git push depois'", "cat > n.md <<'EOF'\ngit push\nEOF"] {
        assert!(!c.nega(cmd), "devia passar: {cmd}");
    }
}

#[test]
fn happy_file_gate_wants_full_read_current_image_page_and_section() {
    let mut c = Cena::nova("gate-arq", json!({"antes_de": {"arquivo": "site/**"}, "exige": [
        {"leu": "guia.md"}, {"viu_imagem": "fotos/*.png"}, {"abriu": "https://exemplo.test/ref"}, {"arquivo_tem": {"arquivo": "ficha.md", "secao": "## Entrevista"}}]}));
    let alvo = json!({"file_path": c.r.join("site/a/b.html")});
    let motivo = |c: &Cena| c.dispara("Write", alvo.clone(), false)["hookSpecificOutput"]["permissionDecisionReason"].as_str().unwrap_or_default().to_string();
    for (f, t) in [("guia.md", "1\n2\n"), ("fotos/a.png", "x"), ("ficha.md", "## Entrevista\n\n## Outra\ntexto\n")] {
        write(&c.r.join(f), t);
    }
    c.leu("guia.md", 5, 200);
    let m = motivo(&c);
    for falta in ["guia.md", "fotos/a.png", "exemplo.test/ref", "## Entrevista"] {
        assert!(m.contains(falta), "{falta}: {m}");
    }
    let foto = c.r.join("fotos/a.png");
    c.leu("guia.md", 200, 200).fez("Read", json!({"file_path": foto}), true, json!({"type": "image"})).fez("WebFetch", json!({"url": "https://exemplo.test/ref"}), true, json!({}));
    write(&c.r.join("ficha.md"), "## Entrevista\n1. Por quê?\n");
    assert_eq!(motivo(&c), "");
    write(&c.r.join("fotos/b.png"), "x");
    assert!(motivo(&c).contains("fotos/b.png"), "imagem nova ainda não vista");
    assert!(c.nega("echo x > site/z.html"), "gravar pelo terminal também tranca");
    assert!(!c.nega("cat site/z.html"));
}

#[test]
fn worst_stop_gate_ignores_talk_and_lets_go_after_three_tries() {
    let mut c = Cena::nova("gate-stop", json!({"antes_de": {"encerrar": true}, "quando_mudou": "src/**", "exige": [{"comando_passou": "npm test"}]}));
    assert_eq!(c.dispara("", json!({}), false), Value::Null, "conversa sem mudança encerra");
    let f = c.r.join("src/a.js");
    c.fez("Write", json!({"file_path": f}), true, json!({}));
    for i in 0..3 {
        assert_eq!(c.dispara("", json!({}), i > 0)["decision"], "block");
    }
    assert!(c.dispara("", json!({}), true)["systemMessage"].as_str().unwrap().contains("SEM prova"));
}

#[test]
fn worst_doubt_denies_and_bad_gate_is_refused() {
    let c = Cena::nova("gate-duvida", json!({"antes_de": {"comando": "git push"}, "exige": [{"comando_passou": "npm test"}]}));
    let cmd = json_of(&c.r, ".claude/settings.json")["hooks"]["PreToolUse"][0]["hooks"][0]["command"].as_str().unwrap().to_string();
    let sem_registro = json!({"tool_name": "Bash", "tool_input": {"command": "git push"}, "cwd": c.r}).to_string();
    let mut p = Command::new("sh").args(["-c", &cmd]).env("CLAUDE_PROJECT_DIR", &c.r).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    p.stdin.take().unwrap().write_all(sem_registro.as_bytes()).unwrap();
    assert!(String::from_utf8_lossy(&p.wait_with_output().unwrap().stdout).contains("deny"));
    let r = git_repo("gate-ruim");
    for g in [json!({}), json!({"antes_de": {"comando": "x"}, "exige": []}), json!({"antes_de": {"encerrar": true}, "exige": [{"leu": "a"}]}),
        json!({"antes_de": {"comando": "x"}, "exige": [{"achou": "a"}]}), json!({"antes_de": {"arquivo": "../fora"}, "exige": [{"leu": "a"}]})] {
        let (code, out) = motor(&r, &["add", "gate", "g"], &g.to_string());
        assert_eq!(code, 1, "{g} {out}");
    }
    assert!(!r.join(".claude/fullchico-map.json").exists(), "nada gravado");
}

#[test]
fn happy_gate_is_removed_quoted_safely_and_not_mirrored_to_codex() {
    let r = git_repo("gate-rm");
    let (c, out) = motor(&r, &["add", "gate", "g"], &json!({"antes_de": {"comando": "echo it's"}, "exige": [{"leu": "d'agua.md"}]}).to_string());
    assert_eq!(c, 0, "{out}");
    assert!(out.contains("não espelhado no Codex"), "{out}");
    assert!(!r.join(".codex/hooks.json").exists());
    assert!(r.join(".claude/hooks/fullchico-gate.py").exists());
    let (c, out) = motor(&r, &["remove", "gate", "g"], "");
    assert_eq!(c, 0, "{out}");
    assert!(json_of(&r, ".claude/settings.json").get("hooks").is_none());
}
