//! Helpers compartilhados pelos testes de integração (repositório temporário, HOME falso, programas de mentira, hooks).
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
    // Só um hash dele entra no caminho, que as mensagens do motor citam e os testes comparam por texto.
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

pub fn repo(name: &str, ticket_status: &str) -> PathBuf {
    let r = temp(name);
    write(&r.join("docs/agents/issue-tracker.md"), "# tracker\n\nSpecs em `docs/specs/<slug>/`.\n");
    write(&r.join("docs/specs/001-cats-api/spec.md"), "# spec\n");
    write(
        &r.join("docs/specs/001-cats-api/issues/01-x.md"),
        &format!("# 01\n\n{}\n\n## Comments\n\nStatus: resolved\n", ticket_status),
    );
    write(&r.join(".claude/settings.local.json"), &format!(r#"{{"autoMemoryDirectory":"{}"}}"#, mem_dir(&r).display()));
    r
}

/// A pasta da memória do projeto de teste (fora do repositório, ao lado dele).
pub fn mem_dir(r: &Path) -> PathBuf {
    r.with_file_name(format!("{}-mem", r.file_name().unwrap().to_string_lossy()))
}

/// A retro grava uma nota na memória do projeto (Write da sessão principal).
pub fn memory_note(r: &Path, m: &Path, session: &str) {
    let file = mem_dir(r).join("nota.md");
    write(&file, "---\nname: n\n---\n");
    tool(r, m, session, "Write", &format!(r#"{{"file_path":"{}"}}"#, file.display()));
}

/// `fullchico memory nada "<motivo>"` rodado no projeto; devolve (código, saída).
pub fn memory_nothing(r: &Path, m: &Path) -> (i32, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_fullchico"))
        .args(["memory", "none", "nada novo"])
        .env("PATH", fake_gh_path())
        .env("FULLCHICO_PLUGINS_FILE", m)
        .current_dir(r)
        .output()
        .unwrap();
    (o.status.code().unwrap(), String::from_utf8_lossy(&o.stdout).to_string())
}

pub fn matt(name: &str) -> PathBuf {
    let d = temp(name);
    let skill = d.join("install/skills/engineering/implement-spec/SKILL.md");
    write(&skill, "skill");
    let f = d.join("installed_plugins.json");
    write(
        &f,
        &format!(
            r#"{{"version":2,"plugins":{{"mattpocock-skills@claude-plugins-official":[{{"installPath":"{}","version":"1.3.1"}}]}}}}"#,
            d.join("install").display()
        ),
    );
    f
}

pub fn run(args: &[&str], stdin: &str, plugins: &Path) -> (i32, String) {
    run_path(args, stdin, plugins, None)
}

pub fn run_path(args: &[&str], stdin: &str, plugins: &Path, path: Option<&std::ffi::OsStr>) -> (i32, String) {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_fullchico"));
    match path {
        Some(p) => cmd.env("PATH", p),
        None => cmd.env("PATH", fake_gh_path()),
    };
    let mut c = cmd
        .args(args)
        .env("FULLCHICO_PLUGINS_FILE", plugins)
        .env("HOME", unique_home())
        .env_remove("CLAUDE_CODE_DISABLE_AUTO_MEMORY")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    c.stdin.take().unwrap().write_all(stdin.as_bytes()).unwrap();
    let o = c.wait_with_output().unwrap();
    (o.status.code().unwrap(), String::from_utf8_lossy(&o.stdout).to_string())
}

/// Um `gh` de mentira à frente do PATH, só para provar que o motor nunca o chama: anota em `calls.log` (ao lado dele) e falha.
pub fn fake_gh_path() -> std::ffi::OsString {
    static DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    let dir = DIR.get_or_init(|| {
        let d = std::env::temp_dir().join(format!("fullchico-fakegh-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        let gh = d.join("gh");
        fs::write(&gh, format!("#!/bin/sh\necho \"$*\" >> \"{}/calls.log\"\nexit 1\n", d.display())).unwrap();
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&gh, fs::Permissions::from_mode(0o755)).unwrap();
        d
    });
    let mut paths = vec![dir.clone()];
    paths.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()));
    std::env::join_paths(paths).unwrap()
}

fn git_run(r: &Path, args: &[&str]) {
    let o = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false"])
        .args(args)
        .current_dir(r)
        .output()
        .unwrap();
    assert!(o.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&o.stderr));
}

/// A entrega de toda demanda do projeto está provada pela spec: para cada `docs/specs/NNN-slug`, uma branch `NNN-slug`
/// com um commit de código (`src/<slug>.ts`) que cita cada ticket; o projeto volta à branch em que estava
/// (a base `main`/`master`, com um commit inicial se não havia nenhum).
pub fn open_pr(r: &Path) {
    let current = Command::new("git").args(["symbolic-ref", "--short", "HEAD"]).current_dir(r).output().unwrap();
    let current = String::from_utf8_lossy(&current.stdout).trim().to_string();
    if !Command::new("git").args(["rev-parse", "--verify", "-q", "HEAD"]).current_dir(r).status().unwrap().success() {
        git_run(r, &["commit", "-q", "--allow-empty", "-m", "base"]);
    }
    let Ok(rd) = fs::read_dir(r.join("docs/specs")) else { return };
    let mut slugs: Vec<String> = rd.flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
    slugs.sort();
    for slug in slugs {
        let issues = r.join("docs/specs").join(&slug).join("issues");
        let stems: Vec<String> = fs::read_dir(issues)
            .map(|rd| rd.flatten().filter_map(|e| e.path().file_stem().map(|s| s.to_string_lossy().to_string())).collect())
            .unwrap_or_default();
        if Command::new("git").args(["rev-parse", "--verify", "-q", &format!("refs/heads/{slug}")]).current_dir(r).status().unwrap().success() {
            continue;
        }
        git_run(r, &["checkout", "-q", "-b", &slug]);
        write(&r.join(format!("src/{slug}.ts")), "export const x = 1\n");
        git_run(r, &["add", &format!("src/{slug}.ts")]);
        git_run(r, &["commit", "-q", "-m", &format!("implementa {slug}: {}", stems.join(", "))]);
        git_run(r, &["checkout", "-q", &current]);
    }
}

/// O `retro.md` da demanda no formato do contrato.
pub fn write_retro(r: &Path, slug: &str) {
    write(
        &r.join(format!("docs/specs/{slug}/retro.md")),
        &format!("# Retro: {slug}\n\n## Resumo\nx\n\n## O que deu errado e por quê\nx\n\n## Mudanças propostas\nx\n\n## Decisões\nx\n\n## O que funcionou\nx\n"),
    );
}

pub fn stop(r: &Path, plugins: &Path) -> (i32, String) {
    let p = format!(r#"{{"hook_event_name":"Stop","cwd":"{}"}}"#, r.display());
    run(&["hook", "Stop"], &p, plugins)
}

// ---- ticket 02: cada sessão na sua demanda ----

/// O projeto já passou pelas camadas 3–5: os contratos `flow`, `scan` e `registry` gravados (o conteúdo não importa ao gancho).
pub fn layers_done(r: &Path) {
    for n in ["flow", "scan", "registry"] {
        write(&r.join(format!(".git/fullchico/{n}.json")), "{}");
    }
}

pub fn git_repo(name: &str) -> PathBuf {
    let r = repo(name, "Status: ready-for-agent");
    assert!(Command::new("git").args(["init", "-q"]).current_dir(&r).status().unwrap().success());
    layers_done(&r);
    r
}

pub fn add_demand(r: &Path, slug: &str) {
    write(&r.join(format!("docs/specs/{slug}/spec.md")), "# spec\n");
    write(&r.join(format!("docs/specs/{slug}/issues/01-x.md")), "# 01\n\nStatus: ready-for-agent\n");
}

pub fn post_write(r: &Path, m: &Path, session: &str, slug: &str, extra: &str) {
    let p = format!(
        r#"{{"hook_event_name":"PostToolUse","tool_name":"Write","session_id":"{session}","cwd":"{}","tool_input":{{"file_path":"{}/docs/specs/{slug}/spec.md"}}{extra}}}"#,
        r.display(),
        r.display()
    );
    run(&["hook", "PostToolUse"], &p, m);
}

pub fn status(r: &Path, m: &Path, session: &str) -> String {
    let o = Command::new(env!("CARGO_BIN_EXE_fullchico"))
        .args(["status", "--session", session])
        .env("PATH", fake_gh_path())
        .env("FULLCHICO_PLUGINS_FILE", m)
        .current_dir(r)
        .output()
        .unwrap();
    String::from_utf8_lossy(&o.stdout).trim().to_string()
}

pub fn stop_as(r: &Path, m: &Path, session: &str) -> String {
    let p = format!(r#"{{"hook_event_name":"Stop","session_id":"{session}","cwd":"{}"}}"#, r.display());
    run(&["hook", "Stop"], &p, m).1
}

// ---- ticket 03: o ciclo inteiro do Matt ----

pub fn matt_all(name: &str) -> PathBuf {
    let d = temp(name);
    for s in ["implement-spec", "to-spec", "to-tickets", "pr", "retro", "setup-matt-pocock-skills"] {
        write(&d.join(format!("install/skills/engineering/{s}/SKILL.md")), "skill");
    }
    let f = d.join("installed_plugins.json");
    write(
        &f,
        &format!(
            r#"{{"version":2,"plugins":{{"mattpocock-skills@claude-plugins-official":[{{"installPath":"{}","version":"1.3.1"}}]}}}}"#,
            d.join("install").display()
        ),
    );
    f
}

pub fn stop_json(r: &Path, m: &Path, session: &str, extra: &str) -> String {
    let p = format!(r#"{{"hook_event_name":"Stop","session_id":"{session}","cwd":"{}"{extra}}}"#, r.display());
    run(&["hook", "Stop"], &p, m).1
}

pub fn set_ticket(r: &Path, status: &str) {
    write(&r.join("docs/specs/001-cats-api/issues/01-x.md"), &format!("# 01\n\nStatus: {status}\n"));
}

/// Fecha o ticket.
pub fn close(r: &Path, _m: &Path) {
    set_ticket(r, "resolved");
}

/// A sessão principal dispara um subagente `isolation: worktree` (o implement-spec em ação).
pub fn dispatch_implementer(r: &Path, m: &Path, session: &str) {
    tool(r, m, session, "Agent", r#"{"isolation":"worktree","prompt":"ticket 01"}"#);
}

pub fn tool(r: &Path, m: &Path, session: &str, name: &str, input: &str) {
    let p = format!(
        r#"{{"hook_event_name":"PostToolUse","tool_name":"{name}","session_id":"{session}","cwd":"{}","tool_input":{input}}}"#,
        r.display()
    );
    run(&["hook", "PostToolUse"], &p, m);
}

/// Acrescenta o plugin do ponytail (com a skill ponytail-audit) ao plugins file de mentira.
pub fn with_ponytail(m: &Path) -> PathBuf {
    let d = m.parent().unwrap().join("pt");
    write(&d.join("skills/ponytail-audit/SKILL.md"), "audit");
    let mut v: serde_json::Value = serde_json::from_str(&fs::read_to_string(m).unwrap()).unwrap();
    v["plugins"]["ponytail@ponytail"] = serde_json::json!([{"installPath": d.display().to_string(), "version": "1.0.0"}]);
    write(m, &v.to_string());
    m.to_path_buf()
}

/// A evidência dos dois revisores da demanda `slug` (um por eixo do code-review do Matt), sobre a ponta da branch de integração.
pub fn review_ok(r: &Path, slug: &str) {
    let tip = Command::new("git").args(["rev-parse", &format!("refs/heads/{slug}")]).current_dir(r).output().unwrap();
    let tip = String::from_utf8_lossy(&tip.stdout).trim().to_string();
    write(&r.join(format!("docs/specs/{slug}/review-standards.md")), &format!("# review\n\n## Standards\nok\n\nVERDICT: ok\nCommit: {tip}\n"));
    write(&r.join(format!("docs/specs/{slug}/review-spec.md")), &format!("# review\n\n## Spec\nok\n\nVERDICT: ok\nTESTS: pass\nCommit: {tip}\n"));
}

/// A entrega provada (branch, revisão) e a retro escrita.
pub fn follow_pr_and_retro(r: &Path, _m: &Path) {
    open_pr(r);
    review_ok(r, "001-cats-api");
    write_retro(r, "001-cats-api");
}

/// Como `follow_pr_and_retro`, mais o passo `memoria` (nota na memória do projeto).
pub fn follow_pr_retro_and_memory(r: &Path, m: &Path) {
    follow_pr_and_retro(r, m);
    memory_note(r, m, "s1");
}

pub fn ctx(r: &Path, m: &Path, event: &str, session: &str) -> String {
    let p = format!(r#"{{"hook_event_name":"{event}","session_id":"{session}","cwd":"{}"}}"#, r.display());
    let out = run(&["hook", event], &p, m).1;
    if out.is_empty() {
        return out;
    }
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["hookSpecificOutput"]["hookEventName"], event);
    v["hookSpecificOutput"]["additionalContext"].as_str().unwrap().to_string()
}

pub fn session_start(r: &Path, plugins: &Path) {
    let p = format!(r#"{{"hook_event_name":"SessionStart","cwd":"{}","session_id":"s1"}}"#, r.display());
    let (code, _) = run(&["hook", "SessionStart"], &p, plugins);
    assert_eq!(code, 0);
}

// ---- ticket 06: o guard cobra a leitura da skill antes de escrever o resultado ----

pub fn pre_json(r: &Path, m: &Path, session: &str, tool_name: &str, input: serde_json::Value, agent: bool) -> String {
    let mut p = serde_json::json!({
        "hook_event_name": "PreToolUse", "tool_name": tool_name, "session_id": session,
        "cwd": r.display().to_string(), "tool_input": input
    });
    if agent {
        p["agent_id"] = "a1".into();
    }
    run(&["hook", "PreToolUse"], &p.to_string(), m).1
}

pub fn pre_as(r: &Path, m: &Path, session: &str, tool_name: &str, file: &str, agent: bool) -> String {
    let abs = if file.starts_with('/') { file.to_string() } else { format!("{}/{file}", r.display()) };
    pre_json(r, m, session, tool_name, serde_json::json!({ "file_path": abs }), agent)
}

pub fn pre(r: &Path, m: &Path, session: &str, tool_name: &str, file: &str) -> String {
    pre_as(r, m, session, tool_name, file, false)
}

/// A sessão lê o `SKILL.md` de `name` (ferramenta Read): conta como seguida.
pub fn read_skill(r: &Path, m: &Path, session: &str, name: &str) {
    let path = m.parent().unwrap().join(format!("install/skills/engineering/{name}/SKILL.md"));
    tool(r, m, session, "Read", &format!(r#"{{"file_path":"{}"}}"#, path.display()));
}

pub fn assert_denied_with(out: &str, parts: &[&str]) {
    let v: serde_json::Value = serde_json::from_str(out).unwrap_or_else(|_| panic!("sem negação: {out:?}"));
    let h = &v["hookSpecificOutput"];
    assert_eq!(h["hookEventName"], "PreToolUse");
    assert_eq!(h["permissionDecision"], "deny");
    let why = h["permissionDecisionReason"].as_str().unwrap();
    for p in parts {
        assert!(why.contains(p), "{p:?} não está em {why}");
    }
}

pub fn assert_denied(out: &str, file: &str, skill: &str) {
    assert_denied_with(out, &[file, &format!("{skill}/SKILL.md"), "Ciclo Matt"]);
}

// ---- ticket 07: o guard não deixa a sessão sair da linha do fluxo ----

pub fn tracker_only(name: &str) -> (PathBuf, PathBuf) {
    let (r, m) = (temp(name), matt_all(&format!("{name}-m")));
    assert!(Command::new("git").args(["init", "-q"]).current_dir(&r).status().unwrap().success());
    write(&r.join("docs/agents/issue-tracker.md"), "# t\n\nSpecs em `docs/specs/NNN-slug/`.\n");
    layers_done(&r);
    (r, m)
}

// ---- correções da revisão dos tickets 06 e 07 ----

pub const NO_CODE_YET: &str = "o código é dos implementadores";

/// Roda `cmd` de verdade no projeto, entre o PreToolUse e o PostToolUse de Bash; devolve a saída do Post.
/// Exercita a rede do PostToolUse: o Pre leva um comando inócuo (a fotografia não depende do texto), como se o comando
/// real fosse uma forma de escrita que a leitura de texto do Pre não reconhece (esta é testada em `bash_pre`).
pub fn bash_cycle(r: &Path, m: &Path, session: &str, cmd: &str, agent: bool) -> String {
    let input = serde_json::json!({ "command": cmd });
    assert_eq!(pre_json(r, m, session, "Bash", serde_json::json!({ "command": ":" }), agent), "", "o Bash não é mais barrado antes");
    let st = Command::new("sh").args(["-c", cmd]).current_dir(r).output().unwrap();
    assert!(st.status.success(), "{cmd}: {}", String::from_utf8_lossy(&st.stderr));
    let mut p = serde_json::json!({
        "hook_event_name": "PostToolUse", "tool_name": "Bash", "session_id": session,
        "cwd": r.display().to_string(), "tool_input": input
    });
    if agent {
        p["agent_id"] = "a1".into();
    }
    run(&["hook", "PostToolUse"], &p.to_string(), m).1
}

pub fn assert_bash_blocked(out: &str, file: &str) {
    let v: serde_json::Value = serde_json::from_str(out).unwrap_or_else(|_| panic!("sem bloqueio: {out:?}"));
    assert_eq!(v["decision"], "block");
    let why = v["reason"].as_str().unwrap();
    assert!(why.starts_with("Ciclo Matt — ") && why.contains(file), "{why}");
    assert!(why.contains("o código é dos implementadores, cada um no seu worktree, pelo implement-spec. Desfaça e delegue."), "{why}");
}

// ---- ticket 08: o guard não trava trabalho legítimo ----

pub fn matt_key_only(name: &str, key: &str) -> PathBuf {
    let d = temp(name);
    write(&d.join("install/skills/engineering/to-spec/SKILL.md"), "skill");
    let f = d.join("installed_plugins.json");
    write(
        &f,
        &format!(
            r#"{{"version":2,"plugins":{{"{key}":[{{"installPath":"{}","version":"1.0.0"}}]}}}}"#,
            d.join("install").display()
        ),
    );
    f
}

// ---- ticket 10: a entrega vem da prova da spec (branch NNN-slug) ----

pub fn branch_of(r: &Path) -> String {
    let o = Command::new("git").args(["symbolic-ref", "--short", "HEAD"]).current_dir(r).output().unwrap();
    String::from_utf8_lossy(&o.stdout).trim().to_string()
}

/// Diretório com `gh` falso (e `git` real por ligação simbólica). O `gh` anota a chamada em `calls.log`.
pub fn fake_bin(name: &str, gh_body: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let d = temp(name);
    std::os::unix::fs::symlink("/usr/bin/git", d.join("git")).unwrap();
    let gh = d.join("gh");
    write(&gh, &format!("#!/bin/sh\necho \"$*\" >> \"{}/calls.log\"\n{gh_body}\n", d.display()));
    fs::set_permissions(&gh, fs::Permissions::from_mode(0o755)).unwrap();
    d
}

pub fn stop_with_path(r: &Path, m: &Path, bin: &Path) -> String {
    let p = format!(r#"{{"hook_event_name":"Stop","session_id":"s1","cwd":"{}"}}"#, r.display());
    run_path(&["hook", "Stop"], &p, m, Some(bin.as_os_str())).1
}

pub fn with_remote(r: &Path) {
    assert!(Command::new("git")
        .args(["remote", "add", "origin", "https://example.invalid/x.git"])
        .current_dir(r)
        .status()
        .unwrap()
        .success());
}

// ---- correções da revisão dos tickets 08 a 10 ----

/// Põe um arquivo de código rastreado em `dir`, para a pasta contar como "já existente".
pub fn track(r: &Path, file: &str) {
    write(&r.join(file), "keep\n");
    assert!(Command::new("git").args(["add", file]).current_dir(r).status().unwrap().success());
}

// ---- ticket 11: o terminal também conta (leitura das skills e escrita do resultado) ----

pub fn skill_file(m: &Path, name: &str) -> String {
    m.parent().unwrap().join(format!("install/skills/engineering/{name}/SKILL.md")).display().to_string()
}

pub fn assert_bash_unread(out: &str, file: &str, skill: &str, m: &Path) {
    let v: serde_json::Value = serde_json::from_str(out).unwrap_or_else(|_| panic!("sem bloqueio: {out:?}"));
    assert_eq!(v["decision"], "block");
    let why = v["reason"].as_str().unwrap();
    let head = format!("Ciclo Matt — {file}: foi escrito sem ler o texto da skill {skill} em {}", skill_file(m, skill));
    assert!(why.starts_with(&head), "{why}");
    assert!(why.ends_with("Leia, confira o que escreveu contra a skill e corrija."), "{why}");
}

// ---- ticket 14: desfazer commit livre e mensagem certa para o merge ----

pub const GIT_ID: &str = "git -c user.name=t -c user.email=t@t";

/// Repositório com um commit na branch de integração e uma branch `feat` com `src/a.ts` commitado.
pub fn repo_with_feature_branch(name: &str) -> (PathBuf, PathBuf, String) {
    let (r, m) = (git_repo(name), matt_all(&format!("{name}-m")));
    track(&r, "src/keep.ts");
    let setup = format!(
        "git add -A && {GIT_ID} commit -q -m base && git checkout -q -b feat && echo x > src/a.ts && git add -A && {GIT_ID} commit -q -m feat && git checkout -q -"
    );
    assert!(Command::new("sh").args(["-c", &setup]).current_dir(&r).status().unwrap().success());
    let out = Command::new("git").args(["rev-parse", "--short", "HEAD"]).current_dir(&r).output().unwrap();
    (r, m, String::from_utf8(out.stdout).unwrap().trim().to_string())
}

pub fn assert_bash_blocked_merge(out: &str, file: &str, before: Option<&str>) {
    let v: serde_json::Value = serde_json::from_str(out).unwrap_or_else(|_| panic!("sem bloqueio: {out:?}"));
    assert_eq!(v["decision"], "block");
    let why = v["reason"].as_str().unwrap();
    assert!(why.starts_with("Ciclo Matt — ") && why.contains(file), "{why}");
    assert!(why.contains("merge") && why.contains("commit") && why.contains("merger"), "{why}");
    assert!(!why.contains("o código é dos implementadores, cada um no seu worktree"), "{why}");
    match before {
        Some(h) => {
            assert!(why.contains(&format!("git reset --keep {h}")) && !why.contains("--hard"), "{why}");
            // o `reset --keep` tira o arquivo da pasta: a mensagem diz onde o conteúdo fica (caso real da clínica)
            assert!(why.contains("cherry-pick"), "sem dizer onde o conteúdo fica: {why}")
        }
        None => assert!(!why.contains("git reset"), "{why}"),
    }
}

// ---- ticket 16: raiz certa e commits novos em qualquer branch ----

pub fn sh(dir: &Path, cmd: &str) -> String {
    let o = Command::new("sh").args(["-c", cmd]).current_dir(dir).output().unwrap();
    assert!(o.status.success(), "{cmd}: {}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).trim().to_string()
}

/// Principal em `main` (com `docs/specs/` ignorada), branches `feat` (com `src/a.ts`) e `integ` (a da integração).
pub fn repo_t16(name: &str) -> (PathBuf, PathBuf) {
    let (r, m) = (git_repo(name), matt_all(&format!("{name}-m")));
    track(&r, "src/keep.ts");
    write(&r.join(".gitignore"), "docs/specs/\n");
    sh(&r, &format!(
        "git add -A && {GIT_ID} commit -q -m base && git branch integ && git checkout -q -b feat && echo x > src/a.ts && git add -A && {GIT_ID} commit -q -m feat && git checkout -q -"
    ));
    (r, m)
}

/// Um worktree ligado em `integ`, sem a `docs/specs/`.
pub fn linked_worktree(r: &Path, name: &str) -> PathBuf {
    let wt = temp(name);
    sh(r, &format!("git worktree add -q {} integ", wt.display()));
    wt
}

pub fn subagent_event(r: &Path, m: &Path, event: &str, session: &str, agent: &str) {
    let p = serde_json::json!({"hook_event_name": event, "session_id": session, "agent_id": agent, "cwd": r.display().to_string()});
    run(&["hook", event], &p.to_string(), m);
}

pub fn assert_bash_blocked_other(out: &str, file: &str, branch: &str) {
    let v: serde_json::Value = serde_json::from_str(out).unwrap_or_else(|_| panic!("sem bloqueio: {out:?}"));
    assert_eq!(v["decision"], "block");
    let why = v["reason"].as_str().unwrap();
    assert!(why.starts_with("Ciclo Matt — ") && why.contains(file) && why.contains(&format!("`{branch}`")), "{why}");
    assert!(why.contains("merge") && why.contains("commit") && why.contains("merger"), "{why}");
}

// ---- doctor ----

pub fn fake_claude() -> std::ffi::OsString {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let d = temp(&format!("fakebin-{}", N.fetch_add(1, std::sync::atomic::Ordering::SeqCst)));
    use std::os::unix::fs::PermissionsExt;
    // `claude` e `headroom` de mentira: registram cada chamada em calls.log (ao lado deles); o `headroom init claude` grava o que o real grava.
    let log = d.join("calls.log");
    let claude = format!("#!/bin/sh\necho \"claude $*\" >> \"{}\"\ncase \"$1\" in --version) echo '2.0.0 (Claude Code)';; esac\n", log.display());
    let headroom = format!(
        "#!/bin/sh\necho \"headroom $*\" >> \"{}\"\nif [ \"$1 $2\" = 'init claude' ]; then mkdir -p .claude && cat > .claude/settings.local.json <<'EOT'\n{}\nEOT\nfi\n",
        log.display(),
        HEADROOM_INIT
    );
    for (name, body) in [("claude", claude), ("headroom", headroom)] {
        write(&d.join(name), &body);
        fs::set_permissions(d.join(name), fs::Permissions::from_mode(0o755)).unwrap();
    }
    let mut paths = vec![d];
    paths.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()));
    std::env::join_paths(paths).unwrap()
}

/// O que o `headroom init claude` real grava no escopo do projeto (conferido num projeto real).
pub const HEADROOM_INIT: &str = r#"{
  "env": {"ANTHROPIC_BASE_URL": "http://127.0.0.1:8787", "ENABLE_TOOL_SEARCH": "true"},
  "hooks": {
    "SessionStart": [{"matcher": "startup|resume", "hooks": [{"type": "command", "command": "/x/headroom init hook ensure --profile p --marker headroom-init-claude", "timeout": 60}]}],
    "PreToolUse": [{"matcher": "Bash", "hooks": [{"type": "command", "command": "/x/headroom init hook ensure --profile p --marker headroom-init-claude", "timeout": 60}]}]
  }
}"#;

/// As chamadas que o `claude` e o `headroom` de mentira registraram (o primeiro diretório do PATH de `fake_claude`), sem as de `--version`.
pub fn fake_calls(path: &std::ffi::OsStr) -> Vec<String> {
    let d = std::env::split_paths(path).next().unwrap();
    fs::read_to_string(d.join("calls.log")).unwrap_or_default().lines().filter(|l| !l.ends_with("--version")).map(String::from).collect()
}

/// Um programa de mentira (`rtk`, `graphify`, `graphify-mcp`) no começo do PATH, que só sai 0.
pub fn with_program(path: &std::ffi::OsStr, name: &str) -> std::ffi::OsString {
    use std::os::unix::fs::PermissionsExt;
    let d = std::env::split_paths(path).next().unwrap();
    write(&d.join(name), "#!/bin/sh\nexit 0\n");
    fs::set_permissions(d.join(name), fs::Permissions::from_mode(0o755)).unwrap();
    path.to_os_string()
}

/// installed_plugins.json com os três plugins do cinto instalados.
pub fn belt_plugins(name: &str) -> PathBuf {
    let f = temp(name).join("installed_plugins.json");
    let entry = |k: &str| format!(r#""{k}":[{{"installPath":"/nowhere","version":"1.0.0"}}]"#);
    let all = ["mattpocock-skills@claude-plugins-official", "ponytail@ponytail", "headroom@headroom-marketplace"].map(entry).join(",");
    write(&f, &format!(r#"{{"version":2,"plugins":{{{all}}}}}"#));
    f
}

/// Como `fullchico`, com a porta do proxy do headroom escolhida.
pub fn fullchico_port(args: &[&str], path: &std::ffi::OsStr, home: &Path, plugins: &Path, port: u16) -> (i32, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_fullchico")).args(args).env("PATH", path).env("HOME", home).env("FULLCHICO_PLUGINS_FILE", plugins).env("FULLCHICO_HEADROOM_PORT", port.to_string()).output().unwrap();
    (o.status.code().unwrap(), String::from_utf8_lossy(&o.stdout).to_string())
}

/// `fullchico <args>` num PATH e HOME dados; devolve (código, saída).
pub fn fullchico(args: &[&str], path: &std::ffi::OsStr, home: &Path, plugins: &Path) -> (i32, String) {
    fullchico_port(args, path, home, plugins, 1)
}

pub fn doctor(dir: &Path, extra: &[&str], plugins: &Path, home: &Path) -> (i32, String) {
    run_with_fake_claude("doctor", dir, extra, plugins, home)
}

/// `fullchico analyze` sem o grafo (o grafo tem os helpers `analise_graph`).
pub fn analise(dir: &Path, extra: &[&str], plugins: &Path, home: &Path) -> (i32, String) {
    run_with_fake_claude("analyze", dir, &[&["--no-graph"], extra].concat(), plugins, home)
}

fn run_with_fake_claude(cmd: &str, dir: &Path, extra: &[&str], plugins: &Path, home: &Path) -> (i32, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_fullchico"))
        .arg(cmd)
        .arg(dir)
        .args(extra)
        .env("PATH", fake_claude())
        .env("FULLCHICO_PLUGINS_FILE", plugins)
        .env("FULLCHICO_HEADROOM_PORT", "1")
        .env("HOME", home)
        .output()
        .unwrap();
    (o.status.code().unwrap(), String::from_utf8_lossy(&o.stdout).to_string())
}

pub fn git_init(d: &Path) {
    assert!(Command::new("git").arg("init").arg("-q").arg(d).status().unwrap().success());
}

pub fn finding<'a>(v: &'a serde_json::Value, id: &str) -> &'a serde_json::Value {
    v.as_array().unwrap().iter().find(|f| f["id"] == id).unwrap_or_else(|| panic!("sem achado {id}"))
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

pub fn remnant_ids(v: &serde_json::Value) -> Vec<String> {
    v.as_array().unwrap().iter().filter_map(|f| f["id"].as_str()).filter(|i| i.contains(".v5-")).map(String::from).collect()
}

pub fn node_project(name: &str, pkg: &str, files: &[&str]) -> serde_json::Value {
    let r = temp(name);
    git_init(&r);
    write(&r.join("package.json"), pkg);
    for f in files {
        write(&r.join(f), "x\n");
    }
    let (_, out) = analise(&r, &["--json"], &matt(&format!("{name}-m")), &temp(&format!("{name}-h")));
    serde_json::from_str(&out).unwrap()
}

pub fn has_finding(v: &serde_json::Value, id: &str) -> bool {
    v.as_array().unwrap().iter().any(|f| f["id"] == id)
}

// ---- mapa do plugin (.claude/fullchico-map.json) ----

/// O dono aprovou `command` no prompt de permissão e ele rodou: o `PostToolUse` grava o novo estado aprovado
/// (o aceite e o `loop` do mapa como estão agora no disco).
pub fn owner_approved(r: &Path, command: &str) {
    let p = serde_json::json!({"hook_event_name":"PostToolUse","tool_name":"Bash","session_id":"owner","cwd":r.display().to_string(),"tool_input":{"command":command}});
    run(&["hook", "PostToolUse"], &p.to_string(), &matt("owner-m"));
}

pub fn cfg(r: &Path, body: &str) {
    write(&r.join(".claude/fullchico-map.json"), body);
}

pub fn read_cfg(r: &Path) -> serde_json::Value {
    serde_json::from_str(&fs::read_to_string(r.join(".claude/fullchico-map.json")).unwrap()).unwrap()
}

pub fn radar_fixture(name: &str) -> (PathBuf, PathBuf, PathBuf) {
    let home = temp(&format!("{name}-home"));
    let proj = temp(&format!("{name}-proj"));
    git_init(&proj);
    let matt = home.join("plug/matt");
    write(&matt.join("skills/engineering/grill/SKILL.md"), "---\nname: grill-me\ndescription: \"Interroga o plano\"\n---\n# corpo\n");
    let tr = home.join("plug/tr");
    write(&tr.join("skills/x/SKILL.md"), "---\nname: x\ndescription: do tr\n---\n");
    let other = home.join("plug/other");
    write(&other.join("skills/o/SKILL.md"), "---\nname: o\ndescription: so da maquina\n---\n");
    let plugins = home.join("installed_plugins.json");
    write(&plugins, &format!(
        r#"{{"version":2,"plugins":{{"mattpocock-skills@mk":[{{"installPath":"{}","version":"1.0.0"}}],"tr@mk":[{{"installPath":"{}","version":"1.0.0"}}],"other@mk":[{{"installPath":"{}","version":"1.0.0"}}]}}}}"#,
        matt.display(), tr.display(), other.display()));
    write(&proj.join(".claude/settings.json"), r#"{"enabledPlugins":{"mattpocock-skills@mk":true,"tr@mk":true}}"#);
    write(&proj.join(".claude/skills/local/SKILL.md"), "---\nname: local\ndescription: skill do projeto\n---\n");
    write(&home.join(".claude/settings.json"), r#"{"enabledPlugins":{"other@mk":true,"mattpocock-skills@mk":true}}"#);
    write(&home.join(".claude/skills/x/SKILL.md"), "---\nname: xmachine\ndescription: da maquina\n---\n");
    write(&home.join(".claude/plugins/marketplaces/mk/.claude-plugin/marketplace.json"),
        r#"{"name":"mk","plugins":[{"name":"other","description":"instalado"},{"name":"novo","description":"nao instalado"}]}"#);
    (home, proj, plugins)
}

pub fn radar(home: &Path, proj: &Path, plugins: &Path, extra: &[&str]) -> (i32, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_fullchico"))
        .arg("radar").arg(proj).args(extra)
        .env("FULLCHICO_PLUGINS_FILE", plugins).env("HOME", home).output().unwrap();
    (o.status.code().unwrap(), String::from_utf8_lossy(&o.stdout).to_string())
}

// ---- doctor ticket 07: ajustes do laboratório ----

pub fn project_json(r: &Path, name: &str, home: &Path) -> serde_json::Value {
    let (_, out) = doctor(r, &["--json"], &matt(&format!("{name}-m")), home);
    serde_json::from_str(&out).unwrap()
}

pub fn analise_json(r: &Path, name: &str, home: &Path) -> serde_json::Value {
    let (_, out) = analise(r, &["--json"], &matt(&format!("{name}-m")), home);
    serde_json::from_str(&out).unwrap()
}

// ---- doctor ticket 08: rtk pelo plugin e doctor --fix ----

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

// ---- análise (ex-doctor ticket 09): contrato da análise e grafo ----

pub const FAKE_GRAPH: &str = r#"{"nodes":[{"id":"a","label":"alpha","source_file":"a.ts","source_location":"L1"},{"id":"b","label":"beta","source_file":"b.ts"},{"id":"c","label":"gamma","source_file":"c.ts"},{"id":"ext","label":"react"}],"links":[{"source":"a","target":"b","relation":"calls"},{"source":"a","target":"c","relation":"calls"},{"source":"a","target":"ext","relation":"imports"},{"source":"b","target":"c","relation":"calls"}]}"#;

/// PATH sem o graphify real; com `graphify` de mentira se `fake`.
pub fn graph_path(name: &str, fake: bool) -> std::ffi::OsString {
    let d = temp(&format!("fakegraph-{name}"));
    write(&d.join("claude"), "#!/bin/sh\necho '2.0.0 (Claude Code)'\n");
    let mut bins = vec!["claude"];
    if fake {
        write(&d.join("graph.json.src"), FAKE_GRAPH);
        write(&d.join("graphify"), &format!(
            "#!/bin/sh\nif [ \"$1\" = update ]; then mkdir -p \"$2/graphify-out\" && cp \"{}\" \"$2/graphify-out/graph.json\"; exit 0; fi\nif [ \"$1\" = cycles ]; then echo 'Import cycles (2 found):'; echo '  1. a -> b -> a (length 2)'; echo '  2. b -> c -> b (length 2)'; exit 0; fi\nexit 1\n",
            d.join("graph.json.src").display()));
        bins.push("graphify");
    }
    use std::os::unix::fs::PermissionsExt;
    for b in bins {
        fs::set_permissions(d.join(b), fs::Permissions::from_mode(0o755)).unwrap();
    }
    std::env::join_paths([d, PathBuf::from("/usr/bin"), PathBuf::from("/bin")]).unwrap()
}

pub fn analise_graph(dir: &Path, name: &str, fake: bool, extra: &[&str]) -> (i32, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_fullchico"))
        .arg("analyze").arg(dir).args(extra)
        .env("PATH", graph_path(name, fake))
        .env("FULLCHICO_PLUGINS_FILE", matt(&format!("{name}-m")))
        .env("FULLCHICO_HEADROOM_PORT", "1")
        .env("HOME", temp(&format!("{name}-h")))
        .output().unwrap();
    (o.status.code().unwrap(), String::from_utf8_lossy(&o.stdout).to_string())
}

pub fn contract(r: &Path) -> serde_json::Value {
    serde_json::from_str(&fs::read_to_string(r.join(".git/fullchico/analysis.json")).unwrap()).unwrap()
}

pub fn commit(r: &Path) {
    assert!(Command::new("git").arg("-C").arg(r).args(["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "--allow-empty", "-m", "m"]).status().unwrap().success());
}

pub fn radar_in(proj: &Path, extra: &[&str]) -> serde_json::Value {
    let (home, _, plugins) = radar_fixture(&format!("r09-{}", proj.file_name().unwrap().to_string_lossy()));
    serde_json::from_str(&radar(&home, proj, &plugins, extra).1).unwrap()
}

pub fn d10_project(name: &str, project_settings: &str, home_settings: &str) -> serde_json::Value {
    let r = temp(name);
    git_init(&r);
    if !project_settings.is_empty() {
        write(&r.join(".claude/settings.json"), project_settings);
    }
    let home = temp(&format!("{name}-h"));
    write(&home.join(".claude/settings.json"), home_settings);
    serde_json::from_str(&doctor(&r, &["--json"], &matt(&format!("{name}-m")), &home).1).unwrap()
}

/// HOME com um marketplace `pm` (de mentira) e o ponytail instalado em `installed`.
pub fn d10_updates(name: &str, installed: &str, market: &str, age_days: u64) -> serde_json::Value {
    let r = temp(name);
    git_init(&r);
    let home = temp(&format!("{name}-h"));
    let mj = home.join(".claude/plugins/marketplaces/pm/.claude-plugin/marketplace.json");
    write(&mj, market);
    write(&home.join(".claude/plugins/marketplaces/pm/loc/.claude-plugin/plugin.json"), r#"{"name":"ponytail","version":"1.1.0"}"#);
    let when = std::time::SystemTime::now() - std::time::Duration::from_secs(age_days * 86_400);
    fs::File::options().write(true).open(&mj).unwrap().set_modified(when).unwrap();
    let plugins = home.join("installed_plugins.json");
    write(&plugins, &format!(r#"{{"version":2,"plugins":{{"ponytail@pm":[{}]}}}}"#, installed));
    let o = Command::new(env!("CARGO_BIN_EXE_fullchico")).arg("doctor").arg(&r).arg("--json")
        .env("PATH", fake_claude()).env("FULLCHICO_PLUGINS_FILE", &plugins).env("FULLCHICO_HEADROOM_PORT", "1").env("HOME", &home)
        .output().unwrap();
    serde_json::from_slice(&o.stdout).unwrap()
}

// ---- scan ticket 01 ----

pub fn scan_head(r: &Path) -> String {
    String::from_utf8(Command::new("git").arg("-C").arg(r).args(["rev-parse", "HEAD"]).output().unwrap().stdout).unwrap().trim().to_string()
}

pub fn scan_repo(name: &str) -> PathBuf {
    let r = temp(name);
    git_init(&r);
    commit(&r);
    r
}

pub fn fake_analysis(r: &Path, head: &str) {
    let f = |id: &str, ok: bool, detail: &str| serde_json::json!({"id": id, "level": "recommended", "ok": ok, "title": id, "detail": detail, "fix": "conserte"});
    let doc = serde_json::json!({
        "version": 1, "head": head, "root": r.to_string_lossy(),
        "findings": [
            f("project.matt-setup", false, "falta docs/agents/issue-tracker.md"),
            f("project.script.lint", false, "sem lint"),
            f("project.script.fake.web.test", false, "`echo ok`"),
            f("project.ci", false, "Sem CI configurado."),
            f("project.script.test", true, ""),
        ],
        "signals": {"stack": "js", "signals": []},
        "workspaces": ["web"], "scripts": {"web": {"test": "echo ok", "dev": "next dev"}},
        "graph": {"nodes": 3, "edges": 2, "central": [{"label": "db", "file": "src/db.ts", "degree": 30}], "cycles": ["a -> b -> a"]},
    });
    write(&r.join(".git/fullchico/analysis.json"), &doc.to_string());
}

pub fn scan(r: &Path, args: &[&str], stdin: &str) -> (i32, String, String) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_fullchico"))
        .arg("scan").arg(r).args(args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    c.stdin.take().unwrap().write_all(stdin.as_bytes()).unwrap();
    let o = c.wait_with_output().unwrap();
    (o.status.code().unwrap(), String::from_utf8_lossy(&o.stdout).to_string(), String::from_utf8_lossy(&o.stderr).to_string())
}

// ---- análise (ex-doctor 11): processo concorrente ----

pub fn process_repo(name: &str) -> PathBuf {
    let r = temp(name);
    git_init(&r);
    r
}

pub fn process_analise(r: &Path, name: &str) -> serde_json::Value {
    let (_, out) = analise(r, &["--json"], &matt(&format!("{name}-m")), &temp(&format!("{name}-h")));
    serde_json::from_str(&out).unwrap()
}

pub fn tasks_in(r: &Path, base: &str, body: &str) {
    for c in ["a", "b", "c", "d", "e"] {
        write(&r.join(format!("{base}/{c}/tasks.md")), body);
    }
}

pub fn types_of(p: &serde_json::Value) -> Vec<String> {
    let mut t: Vec<String> = p["signals"].as_array().unwrap().iter().map(|s| s["type"].as_str().unwrap().to_string()).collect();
    t.sort();
    t.dedup();
    t
}

// ---- fluxo ticket 01 ----

pub fn fluxo(r: &Path, args: &[&str], stdin: &str) -> (i32, String, String) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_fullchico"))
        .arg("flow").arg(r).args(args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    c.stdin.take().unwrap().write_all(stdin.as_bytes()).unwrap();
    let o = c.wait_with_output().unwrap();
    (o.status.code().unwrap(), String::from_utf8_lossy(&o.stdout).to_string(), String::from_utf8_lossy(&o.stderr).to_string())
}

/// Índice com `process` de 3 tipos (instructions, hooks, artifacts) e sem setup do Matt.
pub fn fluxo_analysis(r: &Path, head: &str, process: serde_json::Value) {
    let doc = serde_json::json!({"version":1,"head":head,"findings":[],"scripts":{},"graph":null,"process":process});
    write(&r.join(".git/fullchico/analysis.json"), &doc.to_string());
}

pub fn three_types() -> serde_json::Value {
    serde_json::json!({"name":"openspec","competing":true,"signals":[
        {"type":"artifacts","path":"openspec/changes","excerpt":"5 arquivos .md com checklist ou Status:"},
        {"type":"hooks","path":".claude/hooks/gate.py","excerpt":"exige change do OpenSpec"},
        {"type":"instructions","path":"AGENTS.md","excerpt":"Todo trabalho passa por openspec"}]})
}

// ---- scan ticket 03: registro completo ----

pub fn scan_home(r: &Path, home: &Path, args: &[&str], stdin: &str) -> (i32, String, String) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_fullchico")).env("HOME", home)
        .arg("scan").arg(r).args(args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    c.stdin.take().unwrap().write_all(stdin.as_bytes()).unwrap();
    let o = c.wait_with_output().unwrap();
    (o.status.code().unwrap(), String::from_utf8_lossy(&o.stdout).to_string(), String::from_utf8_lossy(&o.stderr).to_string())
}

pub fn decisions_for(agenda: &str) -> Vec<serde_json::Value> {
    let v: serde_json::Value = serde_json::from_str(agenda).unwrap();
    v["items"].as_array().unwrap().iter()
        .map(|i| serde_json::json!({"id": i["id"], "answer": "yes", "applied": []})).collect()
}

// ---- aceite verificável: a decisão `sim` carrega o conteúdo do item como está no mapa ----

/// O JSON do item `id` no mapa do projeto (`agents.x`, `hooks.x`, `mcp.x`, `guardrails.<lista>:<regra>`, `loop.x`).
/// Passo de `loop` que ainda não está no mapa (o `loop add` é quem o grava) vira só `{"id": <id>}`.
pub fn map_content(r: &Path, id: &str) -> serde_json::Value {
    let doc = read_cfg(r);
    let (kind, rest) = id.split_once('.').unwrap();
    match kind {
        "guardrails" => serde_json::json!(rest.split_once(':').unwrap().1),
        "loop" => doc["loop"].as_array().into_iter().flatten().find(|s| s["id"] == rest).cloned().unwrap_or_else(|| serde_json::json!({"id": rest})),
        _ => doc[kind][rest].clone(),
    }
}

/// A decisão `sim` do id, com o conteúdo lido do mapa.
pub fn yes_for(r: &Path, id: &str) -> serde_json::Value {
    serde_json::json!({"id": id, "answer": "yes", "content": map_content(r, id)})
}

/// O passo de `loop` como o `loop add` o grava no mapa.
pub fn loop_step(id: &str, stage: &str, run: serde_json::Value, on_findings: &str) -> serde_json::Value {
    serde_json::json!({"id": id, "stage": stage, "run": run, "enforce": true, "on_findings": on_findings})
}

// ---- memória: dreams ----

/// O `state.json` do motor, lido.
pub fn state_json(r: &Path) -> serde_json::Value {
    serde_json::from_str(&fs::read_to_string(r.join(".git/fullchico/state.json")).unwrap_or_else(|_| "{}".into())).unwrap()
}

/// Semeia o contador de demandas fechadas desde o último dream.
pub fn seed_closed_count(r: &Path, n: u32) {
    write(&r.join(".git/fullchico/state.json"), &format!(r#"{{"memory":{{"closed_since_dream":{n}}}}}"#));
}

/// `fullchico memory <args>` rodado no projeto; devolve (código, saída).
pub fn memoria_cmd(r: &Path, m: &Path, args: &[&str]) -> (i32, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_fullchico"))
        .arg("memory")
        .args(args)
        .env("FULLCHICO_PLUGINS_FILE", m)
        .current_dir(r)
        .output()
        .unwrap();
    (o.status.code().unwrap(), String::from_utf8_lossy(&o.stdout).to_string())
}

/// Um `MEMORY.md` com `lines` linhas na memória do projeto.
pub fn write_index(r: &Path, lines: usize) {
    write(&mem_dir(r).join("MEMORY.md"), &"- [nota](nota.md) - gancho\n".repeat(lines));
}

/// O `additionalContext` de um `UserPromptSubmit` com o texto `prompt` ("" se o gancho não disse nada).
pub fn prompt_ctx(r: &Path, m: &Path, session: &str, prompt: &str) -> String {
    let p = serde_json::json!({"hook_event_name": "UserPromptSubmit", "session_id": session, "cwd": r.display().to_string(), "prompt": prompt});
    let out = run(&["hook", "UserPromptSubmit"], &p.to_string(), m).1;
    if out.is_empty() {
        return out;
    }
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    v["hookSpecificOutput"]["additionalContext"].as_str().unwrap().to_string()
}

/// Um projeto Git sem tracker e sem camadas.
pub fn bare_git(name: &str) -> (PathBuf, PathBuf) {
    let (r, m) = (temp(name), matt_all(&format!("{name}-m")));
    git_init(&r);
    (r, m)
}

/// Plugins file sem plugin nenhum: o Matt ausente.
pub fn no_matt(name: &str) -> PathBuf {
    let f = temp(name).join("installed_plugins.json");
    write(&f, r#"{"version":2,"plugins":{}}"#);
    f
}
