//! Integração com o `hooks.json` do plugin: o comando de cada evento é montado como o Claude Code o monta
//! (`${CLAUDE_PLUGIN_ROOT}` trocado pela pasta do plugin, com o binário em `bin/fullchico`), o matcher é conferido e o comando
//! roda pelo shell, com o JSON do evento no stdin, numa pasta temporária com Git. Nada passa pela função Rust.
mod common;
use common::*;
use serde_json::{json, Value};

/// O plugin de verdade, com o binário compilado em `bin/fullchico` (ligação simbólica).
fn plugin_root() -> PathBuf {
    let d = unique_home();
    fs::create_dir_all(d.join("bin")).unwrap();
    std::os::unix::fs::symlink(env!("CARGO_BIN_EXE_fullchico"), d.join("bin/fullchico")).unwrap();
    d
}

fn hooks() -> Value {
    let text = fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../plugins/fullchico/hooks/hooks.json")).unwrap();
    serde_json::from_str(&text).unwrap()
}

/// O matcher do Claude Code: vazio ou `*` casa tudo; só letras, dígitos, `_` e `|` é lista exata; o resto é regex
/// (aqui só o sufixo `.*` por alternativa, o único que o `hooks.json` usa).
fn matcher_hits(matcher: &str, name: &str) -> bool {
    if matcher.is_empty() || matcher == "*" {
        return true;
    }
    matcher.split('|').any(|alt| match alt.strip_suffix(".*") {
        Some(prefix) => name.starts_with(prefix),
        None => alt == name,
    })
}

/// Os comandos do evento cujo matcher casa com `name` (a ferramenta, ou a origem do `SessionStart`), com a variável trocada.
fn commands(event: &str, name: &str, plugin: &Path) -> Vec<String> {
    let h = hooks();
    h["hooks"][event]
        .as_array()
        .unwrap_or_else(|| panic!("o hooks.json não registra {event}"))
        .iter()
        .filter(|e| matcher_hits(e.get("matcher").and_then(Value::as_str).unwrap_or(""), name))
        .flat_map(|e| e["hooks"].as_array().unwrap().iter())
        .map(|c| {
            assert_eq!(c["type"], "command");
            c["command"].as_str().unwrap().replace("${CLAUDE_PLUGIN_ROOT}", &plugin.display().to_string())
        })
        .collect()
}

/// Dispara o evento como o Claude Code: cada comando pelo shell, no diretório do projeto, com o JSON no stdin.
/// Devolve a saída do gancho do ciclo (a do `hook rtk`, que só reescreve comando, fica de fora).
fn fire(plugin: &Path, project: &Path, event: &str, name: &str, mut payload: Value) -> String {
    payload["hook_event_name"] = event.into();
    payload["cwd"] = project.display().to_string().into();
    payload["session_id"] = "real-1".into();
    let mut out = String::new();
    for cmd in commands(event, name, plugin) {
        let mut c = Command::new("sh")
            .args(["-c", &cmd])
            .current_dir(project)
            .env("CLAUDE_PLUGIN_ROOT", plugin)
            .env("HOME", unique_home())
            .env("FULLCHICO_PLUGINS_FILE", project.join("nao-existe.json"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        c.stdin.take().unwrap().write_all(payload.to_string().as_bytes()).unwrap();
        let o = c.wait_with_output().unwrap();
        if cmd.ends_with("hook rtk") {
            continue;
        }
        assert_eq!(o.status.code(), Some(0), "{cmd}: {}", String::from_utf8_lossy(&o.stderr));
        out.push_str(&String::from_utf8_lossy(&o.stdout));
    }
    out
}

fn write_tool(file: &Path, content: &str) -> Value {
    json!({"tool_name": "Write", "tool_input": {"file_path": file.display().to_string(), "content": content}})
}

fn denied(out: &str, parts: &[&str]) {
    assert_denied_with(out, parts);
}

#[test]
fn matchers_of_the_real_hooks_json_hit_the_tools_the_engine_listens_to() {
    let p = plugin_root();
    for t in ["Write", "Edit", "MultiEdit", "NotebookEdit", "Bash"] {
        assert!(!commands("PreToolUse", t, &p).is_empty(), "PreToolUse deve casar {t}");
    }
    for t in ["Write", "Edit", "MultiEdit", "Bash", "mcp__graphify__get_neighbors"] {
        assert!(!commands("PostToolUse", t, &p).is_empty(), "PostToolUse deve casar {t}");
    }
    assert!(commands("PostToolUse", "Glob", &p).is_empty());
    for t in ["Skill", "Read", "Agent"] {
        assert!(commands("PostToolUse", t, &p).is_empty(), "o motor não escuta mais {t}");
    }
    assert!(commands("PreToolUse", "Glob", &p).is_empty());
    assert!(!commands("SessionStart", "startup", &p).is_empty());
    for e in ["UserPromptSubmit", "Stop", "SubagentStart", "SubagentStop"] {
        assert!(!commands(e, "", &p).is_empty(), "{e}");
    }
    let c = &commands("Stop", "", &p)[0];
    assert!(c.starts_with(&format!("\"{}/bin/fullchico\"", p.display())) && c.ends_with("hook Stop"), "{c}");
}

#[test]
fn end_to_end_through_the_real_hook_commands() {
    let p = plugin_root();
    let r = temp("hooks-real-project");
    assert!(Command::new("git").args(["init", "-q"]).current_dir(&r).status().unwrap().success());

    // projeto sem tracker: código negado pelo portão das camadas
    let out = fire(&p, &r, "PreToolUse", "Write", write_tool(&r.join("src/a.ts"), "x"));
    denied(&out, &["src/a.ts", "/fullchico:flow"]);

    // contrato e camadas presentes, ainda sem demanda: a pergunta comum não é barrada pelo Stop
    write(&r.join("docs/agents/issue-tracker.md"), "# t\n\nSpecs em `docs/specs/NNN-slug/`.\n");
    layers_done(&r);
    fire(&p, &r, "UserPromptSubmit", "", json!({"prompt": "o que faz o módulo a?"}));
    let stop = fire(&p, &r, "Stop", "", json!({}));
    assert_eq!(stop, "", "pergunta comum não bloqueia: {stop}");

    // demanda com spec: código na sessão principal negado, documento passa
    write(&r.join("docs/specs/001-x/spec.md"), "# spec\n");
    let out = fire(&p, &r, "PreToolUse", "Write", write_tool(&r.join("src/a.ts"), "x"));
    denied(&out, &["src/a.ts", "Ciclo Matt"]);
    let out = fire(&p, &r, "PreToolUse", "Write", write_tool(&r.join("docs/notas.md"), "uma nota limpa"));
    assert_eq!(out, "", "{out}");

    // guardrail de exposição em docs/
    let out = fire(&p, &r, "PreToolUse", "Write", write_tool(&r.join("docs/notas.md"), "veja /Users/fulano/proj/a.ts"));
    denied(&out, &["caminho absoluto", "caminho relativo"]);
}
