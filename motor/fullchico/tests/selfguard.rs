//! Autoproteção do plugin: o gancho `guard` pergunta ao dono quando a ferramenta mexe em arquivo do próprio plugin.
mod common;
use common::*;
use serde_json::{json, Value};

/// Um repositório de mentira do plugin; devolve (raiz, pasta do plugin).
fn plugin_repo(name: &str) -> (PathBuf, PathBuf) {
    let r = temp(name);
    git_init(&r);
    for f in ["plugins/fullchico/skills/x/SKILL.md", "motor/src/a.rs", "tools/install", "README.md", "docs/nota.md", "outro/b.txt"] {
        write(&r.join(f), "x\n");
    }
    let r = r.canonicalize().unwrap();
    let p = r.join("plugins/fullchico");
    (r, p)
}

fn guard(plugin: &Path, cwd: &Path, tool: &str, input: Value) -> Option<Value> {
    let payload = json!({"hook_event_name": "PreToolUse", "tool_name": tool, "cwd": cwd.display().to_string(), "tool_input": input});
    let mut child = Command::new(env!("CARGO_BIN_EXE_fullchico"))
        .args(["hook", "guard"])
        .env("CLAUDE_PLUGIN_ROOT", plugin)
        .env("HOME", unique_home())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    std::io::Write::write_all(&mut child.stdin.take().unwrap(), payload.to_string().as_bytes()).unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    (!text.trim().is_empty()).then(|| serde_json::from_str(text.trim()).unwrap())
}

fn asks(v: &Option<Value>) -> bool {
    v.as_ref().is_some_and(|v| v["hookSpecificOutput"]["permissionDecision"] == "ask" && v["hookSpecificOutput"]["hookEventName"] == "PreToolUse")
}

#[test]
fn happy_editing_the_plugin_asks_and_editing_anything_else_passes() {
    let (r, p) = plugin_repo("sg-happy");
    let other = temp("sg-happy-other");
    for f in ["plugins/fullchico/skills/x/SKILL.md", "motor/src/a.rs", "tools/install", "README.md"] {
        for tool in ["Edit", "Write", "MultiEdit"] {
            let v = guard(&p, &other, tool, json!({"file_path": r.join(f).display().to_string()}));
            assert!(asks(&v), "{tool} em {f}: {v:?}");
        }
    }
    assert!(!asks(&guard(&p, &other, "Edit", json!({"file_path": r.join("docs/nota.md").display().to_string()}))), "docs não é protegido");
    assert!(!asks(&guard(&p, &other, "Write", json!({"file_path": other.join("a.txt").display().to_string()}))));
    let reason = guard(&p, &other, "Edit", json!({"file_path": r.join("tools/install").display().to_string()})).unwrap();
    assert!(reason["hookSpecificOutput"]["permissionDecisionReason"].as_str().unwrap().contains("/fullchico:f"));
}

#[test]
fn happy_the_terminal_asks_only_when_it_writes_in_the_plugin() {
    let (r, p) = plugin_repo("sg-bash");
    let other = temp("sg-bash-other");
    let (skill, readme) = (r.join("plugins/fullchico/skills/x/SKILL.md").display().to_string(), r.join("README.md").display().to_string());
    for cmd in [format!("sed -i '' 's/a/b/' {skill}"), format!("echo oi >> {readme}"), format!("rm {readme}"), format!("cp /tmp/x {skill}"), format!("git -C {} checkout -- .", r.display())] {
        assert!(asks(&guard(&p, &other, "Bash", json!({"command": cmd}))), "deveria perguntar: {cmd}");
    }
    for cmd in [format!("cat {readme}"), format!("ls {}", r.display()), format!("git -C {} status --short", r.display()), format!("grep -rn x {skill} 2>&1 | head"), "echo oi > /tmp/fora.txt".to_string()] {
        assert!(!asks(&guard(&p, &other, "Bash", json!({"command": cmd}))), "não deveria perguntar: {cmd}");
    }
}

#[test]
fn medium_links_new_files_relative_paths_and_quoted_text_are_understood() {
    let (r, p) = plugin_repo("sg-medium");
    let other = temp("sg-medium-other");
    let alias = other.join("atalho");
    std::os::unix::fs::symlink(&p, &alias).unwrap();
    assert!(asks(&guard(&p, &other, "Edit", json!({"file_path": alias.join("skills/x/SKILL.md").display().to_string()}))), "o link do marketplace chega ao mesmo arquivo");
    assert!(asks(&guard(&p, &other, "Write", json!({"file_path": r.join("tools/novo-script").display().to_string()}))), "arquivo novo na pasta protegida");
    assert!(asks(&guard(&p, &r, "Edit", json!({"file_path": "motor/src/a.rs"}))), "caminho relativo, com a sessão aberta no plugin");
    assert!(asks(&guard(&p, &r.join("tools"), "Bash", json!({"command": "rm install"}))), "cwd dentro do plugin, sem caminho no comando");
    assert!(!asks(&guard(&p, &r, "Bash", json!({"command": "git commit -q -m \"rm x -> y\""}))), "verbo e seta entre aspas não contam");
    assert!(!asks(&guard(&p, &r.join("docs"), "Bash", json!({"command": "echo nota > nota2.md"}))), "docs não é protegido");
}

#[test]
fn worst_bad_input_or_unknown_plugin_never_blocks() {
    let (_, p) = plugin_repo("sg-worst");
    let o = Command::new(env!("CARGO_BIN_EXE_fullchico")).args(["hook", "guard"]).env("CLAUDE_PLUGIN_ROOT", &p).stdin(Stdio::null()).output().unwrap();
    assert!(o.status.success() && o.stdout.is_empty(), "sem stdin");
    assert!(guard(&p, &p, "Read", json!({"file_path": "x"})).is_none() || !asks(&guard(&p, &p, "Read", json!({"file_path": "x"}))), "leitura passa");
    let o = Command::new(env!("CARGO_BIN_EXE_fullchico")).args(["hook", "guard"]).env("CLAUDE_PLUGIN_ROOT", "/nao/existe").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    std::io::Write::write_all(&mut o.stdin.as_ref().unwrap(), br#"{"tool_name":"Edit","tool_input":{"file_path":"/x"}}"#).unwrap();
    let out = o.wait_with_output().unwrap();
    assert!(out.status.success() && out.stdout.is_empty(), "plugin que não resolve: segue sem perguntar");
}
