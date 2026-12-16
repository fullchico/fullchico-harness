//! Helpers compartilhados pelos testes de integração (repositório temporário, HOME falso, programas de mentira).
#![allow(dead_code)]
pub mod reg;

pub use std::fs;
pub use std::io::Write;
pub use std::path::{Path, PathBuf};
pub use std::process::{Command, Stdio};

pub fn temp(name: &str) -> PathBuf {
    // identidade git dos processos filhos: o motor commita as camadas (sem identidade o commit falha)
    for (k, v) in [("GIT_AUTHOR_NAME", "t"), ("GIT_AUTHOR_EMAIL", "t@t"), ("GIT_COMMITTER_NAME", "t"), ("GIT_COMMITTER_EMAIL", "t@t")] {
        std::env::set_var(k, v);
    }
    // O nome da thread é o do teste: dois testes do mesmo binário nunca dividem (nem apagam) a mesma pasta.
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    std::thread::current().name().unwrap_or("main").hash(&mut h);
    let d = std::env::temp_dir().join(format!("fullchico-{}-{}-{:x}", name, std::process::id(), h.finish() & 0xffffff));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

/// Um HOME de mentira só desta chamada: um nome fixo seria apagado e recriado por outro teste do mesmo binário, em paralelo.
pub fn unique_home() -> PathBuf {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    temp(&format!("home-{}", N.fetch_add(1, std::sync::atomic::Ordering::SeqCst)))
}

pub fn write(p: &Path, s: &str) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, s).unwrap();
}

/// Um repositório Git novo e vazio (sem commit).
pub fn git_repo(name: &str) -> PathBuf {
    let r = temp(name);
    git_init(&r);
    r
}

pub fn git_init(d: &Path) {
    assert!(Command::new("git").arg("init").arg("-q").arg(d).status().unwrap().success());
}

pub fn git_s(r: &Path, args: &[&str]) -> String {
    String::from_utf8_lossy(&Command::new("git").args(args).current_dir(r).output().unwrap().stdout).trim().to_string()
}

/// `git <args>` no repositório (identidade de teste); falha o teste se sair com erro. Devolve o stdout.
pub fn gitc(r: &Path, args: &[&str]) -> String {
    let o = Command::new("git").args(["-c", "commit.gpgsign=false"]).args(args).current_dir(r).output().unwrap();
    assert!(o.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).to_string()
}

/// `fullchico <cmd> <dir> <extra>` com HOME dado e um PATH de sistema (sem rtk).
pub fn run_in(cmd: &str, dir: &Path, extra: &[&str], home: &Path) -> (i32, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_fullchico"))
        .arg(cmd)
        .arg(dir)
        .args(extra)
        .env("PATH", "/usr/bin:/bin")
        .env("HOME", home)
        .output()
        .unwrap();
    (o.status.code().unwrap(), String::from_utf8_lossy(&o.stdout).to_string())
}

pub fn doctor(dir: &Path, extra: &[&str], home: &Path) -> (i32, String) {
    run_in("doctor", dir, extra, home)
}

pub fn analise(dir: &Path, extra: &[&str], home: &Path) -> (i32, String) {
    run_in("analyze", dir, extra, home)
}

pub fn finding<'a>(v: &'a serde_json::Value, id: &str) -> &'a serde_json::Value {
    v.as_array().unwrap().iter().find(|f| f["id"] == id).unwrap_or_else(|| panic!("sem achado {id}"))
}

pub fn has_finding(v: &serde_json::Value, id: &str) -> bool {
    v.as_array().unwrap().iter().any(|f| f["id"] == id)
}

pub fn snapshot(d: &Path) -> Vec<(PathBuf, u64)> {
    let mut out = vec![];
    let mut stack = vec![d.to_path_buf()];
    while let Some(p) = stack.pop() {
        for e in fs::read_dir(&p).unwrap().flatten() {
            let path = e.path();
            if path.is_dir() {
                if path.file_name().unwrap() != ".git" {
                    stack.push(path);
                }
            } else {
                out.push((path, e.metadata().unwrap().len()));
            }
        }
    }
    out.sort();
    out
}

pub fn node_project(name: &str, pkg: &str, files: &[&str]) -> serde_json::Value {
    let r = temp(name);
    git_init(&r);
    write(&r.join("package.json"), pkg);
    for f in files {
        write(&r.join(f), "x\n");
    }
    let (_, out) = analise(&r, &["--json"], &temp(&format!("{name}-h")));
    serde_json::from_str(&out).unwrap()
}

pub fn contract(r: &Path) -> serde_json::Value {
    serde_json::from_str(&fs::read_to_string(r.join(".git/fullchico/analysis.json")).unwrap()).unwrap()
}

// ---- rtk ----

pub fn bin_with(program: &str, body: &str) -> std::ffi::OsString {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let d = temp(&format!("bin-{program}-{}", N.fetch_add(1, std::sync::atomic::Ordering::SeqCst)));
    let c = d.join(program);
    write(&c, &format!("#!/bin/sh\n{body}\n"));
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(&c, fs::Permissions::from_mode(0o755)).unwrap();
    std::env::join_paths([d, "/usr/bin".into(), "/bin".into()]).unwrap()
}

/// Positivo: tenta de novo se vier vazio (outro teste em paralelo pode segurar o script recém-gravado: ETXTBSY).
pub fn rtk_hook_expect(path: &std::ffi::OsStr, home: &Path, payload: &str) -> (i32, String) {
    let mut last = rtk_hook(path, home, payload);
    for _ in 0..5 {
        if !last.1.is_empty() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
        last = rtk_hook(path, home, payload);
    }
    last
}

pub fn rtk_hook(path: &std::ffi::OsStr, home: &Path, payload: &str) -> (i32, String) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_fullchico"))
        .args(["hook", "rtk"])
        .env("PATH", path)
        .env("HOME", home)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    c.stdin.take().unwrap().write_all(payload.as_bytes()).unwrap();
    let o = c.wait_with_output().unwrap();
    (o.status.code().unwrap(), String::from_utf8_lossy(&o.stdout).to_string())
}

pub const RTK_OUT: &str = r#"{"hookSpecificOutput":{"hookEventName":"PreToolUse","updatedInput":{"command":"rtk git status"}}}"#;

pub fn fake_rtk() -> std::ffi::OsString {
    bin_with("rtk", &format!("cat >/dev/null\necho '{RTK_OUT}'"))
}

// ---- mapa do plugin (.claude/fullchico-map.json) ----

pub fn cfg(r: &Path, body: &str) {
    write(&r.join(".claude/fullchico-map.json"), body);
}

pub fn read_cfg(r: &Path) -> serde_json::Value {
    serde_json::from_str(&fs::read_to_string(r.join(".claude/fullchico-map.json")).unwrap()).unwrap()
}

/// O JSON do item `id` no mapa do projeto (`agents.x`, `hooks.x`, `mcp.x`, `skills.x`, `guardrails.<lista>:<regra>`).
pub fn map_content(r: &Path, id: &str) -> serde_json::Value {
    let doc = read_cfg(r);
    let (kind, rest) = id.split_once('.').unwrap();
    match kind {
        "guardrails" => serde_json::json!(rest.split_once(':').unwrap().1),
        _ => doc[kind][rest].clone(),
    }
}

/// A decisão `sim` do id, com o conteúdo lido do mapa.
pub fn yes_for(r: &Path, id: &str) -> serde_json::Value {
    serde_json::json!({"id": id, "answer": "yes", "content": map_content(r, id)})
}

pub fn project_json(r: &Path, _name: &str, home: &Path) -> serde_json::Value {
    let (_, out) = doctor(r, &["--json"], home);
    serde_json::from_str(&out).unwrap()
}

/// O aceite do dono gravado pelo `registry --save`.
pub fn accepted_file(r: &Path) -> PathBuf {
    r.join(".git/fullchico/registry.json")
}

pub fn analise_json(r: &Path, _name: &str, home: &Path) -> serde_json::Value {
    let (_, out) = analise(r, &["--json"], home);
    serde_json::from_str(&out).unwrap()
}
