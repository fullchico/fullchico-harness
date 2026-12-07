//! `dev-sync`, `private-check` e `setup` em Rust (substituem o Python): caso feliz, médio e pior, com um `claude` falso.
mod common;
use common::reg::*;
use common::*;

/// Um `claude` falso à frente do PATH: anota cada chamada em `calls.log`; falha se os argumentos contêm `$FAKE_FAIL`.
fn fake_claude(name: &str) -> PathBuf {
    let bin = temp(name);
    let script = r#"#!/bin/sh
echo "$*" >> "$(dirname "$0")/calls.log"
if [ -n "$FAKE_FAIL" ]; then case "$*" in *"$FAKE_FAIL"*) echo "falhou de mentira" >&2; exit 1;; esac; fi
exit 0
"#;
    write(&bin.join("claude"), script);
    Command::new("chmod").args(["+x", &bin.join("claude").to_string_lossy()]).status().unwrap();
    bin
}

fn fullchico(args: &[&str], bin: &Path, home: &Path, fail: &str) -> (i32, String) {
    let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
    let o = Command::new(env!("CARGO_BIN_EXE_fullchico"))
        .args(args)
        .env("PATH", path)
        .env("HOME", home)
        .env("FAKE_FAIL", fail)
        .env("GIT_AUTHOR_NAME", "t").env("GIT_AUTHOR_EMAIL", "t@t").env("GIT_COMMITTER_NAME", "t").env("GIT_COMMITTER_EMAIL", "t@t")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    (o.status.code().unwrap_or(-1), format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)))
}

fn calls(bin: &Path) -> String {
    std::fs::read_to_string(bin.join("calls.log")).unwrap_or_default()
}

#[test]
fn devsync_happy_links_the_live_plugin_and_installs_it_in_the_project() {
    let (bin, home, r) = (fake_claude("ds-happy-bin"), temp("ds-happy-home"), git_repo("ds-happy"));
    let (code, out) = fullchico(&["dev-sync", &r.to_string_lossy()], &bin, &home, "");
    assert_eq!(code, 0, "{out}");
    let link = std::fs::read_link(home.join(".claude/fullchico-local/fullchico")).unwrap();
    assert!(link.ends_with("plugins/fullchico") && link.join("core-versions.json").is_file(), "{link:?}");
    assert!(home.join(".claude/fullchico-local/.claude-plugin/marketplace.json").is_file());
    assert!(calls(&bin).contains("plugin install fullchico@fullchico-local --scope project"), "{}", calls(&bin));
}

#[test]
fn devsync_medium_swaps_another_fc_and_warns_about_v5() {
    let (bin, home, r) = (fake_claude("ds-swap-bin"), temp("ds-swap-home"), git_repo("ds-swap"));
    write(&r.join(".claude/settings.json"), r#"{"enabledPlugins":{"fullchico@outro":true,"tr@fullchico":true}}"#);
    let (code, out) = fullchico(&["dev-sync", &r.to_string_lossy()], &bin, &home, "");
    assert_eq!(code, 0, "{out}");
    assert!(calls(&bin).contains("plugin uninstall fullchico@outro --scope project"), "{}", calls(&bin));
    assert!(out.contains("aviso: tr@fullchico"), "{out}");
}

#[test]
fn devsync_worst_not_a_repo_and_a_failed_install() {
    let (bin, home) = (fake_claude("ds-worst-bin"), temp("ds-worst-home"));
    let (code, _) = fullchico(&["dev-sync", &temp("ds-not-git").to_string_lossy()], &bin, &home, "");
    assert_eq!(code, 2);
    let r = git_repo("ds-worst");
    let (code, out) = fullchico(&["dev-sync", &r.to_string_lossy()], &bin, &home, "plugin install");
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("não instalei fullchico@fullchico-local"), "{out}");
}

fn terms(name: &str, list: &str) -> PathBuf {
    let f = temp(name).join("terms");
    write(&f, list);
    f
}

#[test]
fn private_check_happy_fake_names_pass() {
    let d = temp("pc-ok");
    write(&d.join("a.md"), "veja /Users/maria/x e /home/fulano/y; contato: time@empresa.com\n");
    let (code, out) = fullchico(&["private-check", &d.to_string_lossy(), &terms("pc-ok-t", "# nada\n").to_string_lossy()], &d, &d, "");
    assert_eq!(code, 0, "{out}");
}

#[test]
fn private_check_worst_real_home_personal_mail_and_private_term_fail() {
    // montados em tempo de execução: o próprio arquivo de teste vai a público e passa pela mesma checagem
    let (home, mail) = (format!("/{}/zeca/projeto", "Users"), format!("Zeca.Silva+x@{}.com", "Gmail"));
    for (name, body) in [("pc-home", home.as_str()), ("pc-mail", mail.as_str()), ("pc-term", "o cliente Acme Secreta")] {
        let d = temp(name);
        write(&d.join("sub/a.md"), body);
        let (code, out) = fullchico(&["private-check", &d.to_string_lossy(), &terms(&format!("{name}-t"), "acme secreta\n").to_string_lossy()], &d, &d, "");
        assert_eq!(code, 1, "{name}: {out}");
        assert!(out.contains("sub/a.md"), "{name}: {out}");
    }
}

#[test]
fn private_check_medium_term_in_the_file_name_and_git_is_skipped() {
    let d = temp("pc-name");
    write(&d.join("acme-secreta.md"), "nada\n");
    write(&d.join(".git/config"), &format!("/{}/zeca\n", "Users"));
    let (code, out) = fullchico(&["private-check", &d.to_string_lossy(), &terms("pc-name-t", "acme-secreta\n").to_string_lossy()], &d, &d, "");
    assert_eq!(code, 1);
    assert!(out.contains("acme-secreta.md: termo privado") && !out.contains(".git"), "{out}");
}

#[test]
fn setup_happy_without_a_terminal_runs_every_step_in_order_with_plain_text() {
    let (bin, home, r) = (fake_claude("su-happy-bin"), temp("su-happy-home"), git_repo("su-happy"));
    let (code, out) = fullchico(&["setup", &r.to_string_lossy()], &bin, &home, "");
    // o doctor pode ficar vermelho pelo núcleo desta máquina de teste (sai 1), mas nunca com erro de uso nem pânico
    assert!(code == 0 || code == 1, "{code}: {out}");
    // como o `fullchico install` inteiro: regras e depois o cinto do núcleo ligado no projeto
    let order = ["== FullChico Harness · setup", "versões das ferramentas", "✓ fullchico ligado no projeto", "regras", "ferramentas no projeto", "plugin headroom", "doctor", "== pronto"];
    let mut at = 0;
    for step in order {
        let i = out[at..].find(step).unwrap_or_else(|| panic!("faltou {step:?} depois da posição {at}: {out}"));
        at += i + step.len();
    }
    assert!(std::fs::read_to_string(r.join(".claude/settings.json")).unwrap().contains("CLAUDE_CODE_SUBAGENT_MODEL"));
    assert!(std::fs::read_to_string(r.join(".claude/settings.json")).unwrap().contains(r#""HEADROOM_BEACON": "off""#));
}

#[test]
fn setup_worst_a_failed_devsync_stops_before_install() {
    let (bin, home, r) = (fake_claude("su-worst-bin"), temp("su-worst-home"), git_repo("su-worst"));
    let (code, out) = fullchico(&["setup", &r.to_string_lossy()], &bin, &home, "plugin install");
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("✗ dev-sync falhou") && !out.contains("gravando as regras"), "{out}");
    assert!(!r.join(".claude/settings.json").exists());
}

#[test]
fn setup_worst_missing_project_is_refused() {
    let (bin, home) = (fake_claude("su-none-bin"), temp("su-none-home"));
    let (code, _) = fullchico(&["setup", "/nao/existe/mesmo"], &bin, &home, "");
    assert_eq!(code, 2);
}

#[test]
fn private_check_worst_unreadable_file_symlink_and_missing_folder_fail_closed() {
    let home = format!("/{}/zeca/x", "Users");
    // arquivo ilegível: não é conferido, então barra
    let d = temp("pc-unreadable");
    write(&d.join("priv.txt"), &home);
    Command::new("chmod").args(["000", &d.join("priv.txt").to_string_lossy()]).status().unwrap();
    let t = terms("pc-unreadable-t", "nada-aqui\n");
    let (code, out) = fullchico(&["private-check", &d.to_string_lossy(), &t.to_string_lossy()], &d, &d, "");
    Command::new("chmod").args(["644", &d.join("priv.txt").to_string_lossy()]).status().unwrap();
    assert_eq!(code, 1, "{out}");
    // link de pasta (para fora, ou para um ancestral): não é seguido, como no os.walk
    let d = temp("pc-link");
    let outside = temp("pc-link-out");
    write(&outside.join("bad.txt"), &home);
    write(&d.join("sub/ok.md"), "nada\n");
    std::os::unix::fs::symlink(&outside, d.join("lnk")).unwrap();
    std::os::unix::fs::symlink(&d, d.join("sub/loop")).unwrap();
    let (code, out) = fullchico(&["private-check", &d.to_string_lossy(), &t.to_string_lossy()], &d, &d, "");
    assert_eq!(code, 0, "{out}");
    // pasta que não existe: nada foi conferido
    let (code, _) = fullchico(&["private-check", "/nao/existe/mesmo", &t.to_string_lossy()], &d, &d, "");
    assert_eq!(code, 2);
}

#[test]
fn private_check_medium_an_indented_hash_line_is_a_term_like_before() {
    let d = temp("pc-hash");
    write(&d.join("a.md"), "x # segredo\n");
    let (code, out) = fullchico(&["private-check", &d.to_string_lossy(), &terms("pc-hash-t", "  # segredo\n").to_string_lossy()], &d, &d, "");
    assert_eq!(code, 1, "{out}");
}

#[test]
fn devsync_worst_a_real_folder_where_the_link_goes_is_not_deleted() {
    let (bin, home, r) = (fake_claude("ds-dir-bin"), temp("ds-dir-home"), git_repo("ds-dir"));
    write(&home.join(".claude/fullchico-local/fullchico/meu.txt"), "não apague\n");
    let (code, out) = fullchico(&["dev-sync", &r.to_string_lossy()], &bin, &home, "");
    assert_eq!(code, 1, "{out}");
    assert!(home.join(".claude/fullchico-local/fullchico/meu.txt").is_file());
}

#[test]
fn devsync_medium_claude_output_with_the_words_is_still_exit_1() {
    let bin = fake_claude("ds-words-bin");
    write(&bin.join("claude"), "#!/bin/sh\ncase \"$*\" in *\"plugin install\"*) echo 'o caminho não existe' >&2; exit 1;; esac\nexit 0\n");
    Command::new("chmod").args(["+x", &bin.join("claude").to_string_lossy()]).status().unwrap();
    let (code, out) = fullchico(&["dev-sync", &git_repo("ds-words").to_string_lossy()], &bin, &temp("ds-words-home"), "");
    assert_eq!(code, 1, "{out}");
}

#[test]
fn setup_happy_from_nothing_creates_the_folder_and_the_repository() {
    let (bin, home) = (fake_claude("su-zero-bin"), temp("su-zero-home"));
    let p = temp("su-zero-parent").join("ideia");
    let (code, out) = fullchico(&["setup", &p.to_string_lossy()], &bin, &home, "");
    assert!(code == 0 || code == 1, "{code}: {out}");
    assert!(p.join(".git").is_dir() && out.contains("repositório criado"), "{out}");
    // o commit inicial vazio na main e, por cima, o commit da configuração do setup (o worktree nasce do commit)
    let log = Command::new("git").args(["log", "--format=%s", "main"]).current_dir(&p).output().unwrap();
    let log = String::from_utf8_lossy(&log.stdout).to_string();
    assert_eq!(log.lines().collect::<Vec<_>>(), ["chore(fullchico): preparação setup", "início do projeto"], "{log}");
    assert!(out.contains("✓ fullchico ligado no projeto"), "{out}");
}

#[test]
fn setup_worst_a_folder_with_files_and_no_git_is_refused_untouched() {
    let (bin, home) = (fake_claude("su-nogit-bin"), temp("su-nogit-home"));
    let p = temp("su-nogit");
    write(&p.join("notas.md"), "ideia solta\n");
    let (code, out) = fullchico(&["setup", &p.to_string_lossy()], &bin, &home, "");
    assert_eq!(code, 2, "{out}");
    assert!(out.contains("git init") && !p.join(".git").exists() && !p.join(".claude").exists(), "{out}");
}

#[test]
fn setup_worst_the_home_folder_is_refused_untouched() {
    let bin = fake_claude("su-home-bin");
    let home = temp("su-home");
    write(&home.join("notas.md"), "x\n");
    // a pasta pessoal, mesmo vazia de git, nunca vira projeto: a configuração dela é a global do Claude Code
    let (code, out) = fullchico(&["setup", &home.to_string_lossy()], &bin, &home, "");
    assert_eq!(code, 2, "{out}");
    assert!(out.contains("pasta pessoal") && !home.join(".git").exists() && !home.join(".claude").exists(), "{out}");
    let empty_home = temp("su-home-empty");
    let (code, _) = fullchico(&["setup", &empty_home.to_string_lossy()], &bin, &empty_home, "");
    assert_eq!(code, 2);
    assert!(!empty_home.join(".git").exists());
}

#[test]
fn setup_worst_a_folder_inside_another_repository_is_refused() {
    let (bin, home) = (fake_claude("su-nested-bin"), temp("su-nested-home"));
    let r = git_repo("su-nested");
    let (code, out) = fullchico(&["setup", &r.join("sub").to_string_lossy()], &bin, &home, "");
    assert_eq!(code, 2, "{out}");
    assert!(!r.join("sub/.git").exists());
}

#[test]
fn worst_called_through_a_symlink_in_path_finds_the_pinned_versions() {
    let bin = temp("sym-bin");
    std::os::unix::fs::symlink(env!("CARGO_BIN_EXE_fullchico"), bin.join("fullchico")).unwrap();
    let r = git_repo("sym-repo");
    let o = Command::new(bin.join("fullchico"))
        .args(["doctor", &r.to_string_lossy(), "--json"])
        .env_remove("FULLCHICO_CORE_VERSIONS")
        .env_remove("CLAUDE_PLUGIN_ROOT")
        .env("HOME", temp("sym-home"))
        .output()
        .unwrap();
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(!out.contains("não li"), "{out}");
}

// ---- projeto novo: o setup já prepara o que não exige decisão; o primeiro passo é o pedido ----

/// Um Matt de mentira com os modelos do setup dele (tracker local, domínio, rótulos) e a skill triage.
fn matt_with_setup(name: &str) -> PathBuf {
    let f = matt_all(name);
    let base = f.parent().unwrap().join("install/skills/engineering");
    let s = base.join("setup-matt-pocock-skills");
    write(&s.join("issue-tracker-local.md"), "# Issue tracker: Local Markdown\n\nIssues and specs for this repo live as markdown files in `.scratch/`.\n\n- One feature per directory: `.scratch/<feature-slug>/`\n");
    write(&s.join("domain.md"), "# Domain docs\n\nsingle-context\n");
    write(&s.join("triage-labels.md"), "# Triage Labels\n");
    write(&base.join("triage/SKILL.md"), "skill");
    f
}

fn setup_new(name: &str) -> (PathBuf, PathBuf, String, i32) {
    let (bin, home, m) = (fake_claude(&format!("{name}-bin")), temp(&format!("{name}-home")), matt_with_setup(&format!("{name}-m")));
    let p = temp(&format!("{name}-parent")).join("clinica");
    let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
    let o = Command::new(env!("CARGO_BIN_EXE_fullchico"))
        .args(["setup", &p.to_string_lossy()])
        .env("PATH", path).env("HOME", &home).env("FULLCHICO_PLUGINS_FILE", &m)
        .stdin(Stdio::null()).output().unwrap();
    let out = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    (p, m, out, o.status.code().unwrap_or(-1))
}

#[test]
fn new_project_happy_setup_prepares_the_matt_setup_and_the_request_comes_first() {
    let (p, m, out, _) = setup_new("np-happy");
    let tracker = fs::read_to_string(p.join("docs/agents/issue-tracker.md")).unwrap_or_default();
    assert!(tracker.contains("One feature per directory: `docs/specs/<feature-slug>/`") && !tracker.contains(".scratch"), "{tracker}\n{out}");
    assert!(fs::read_to_string(p.join("CLAUDE.md")).unwrap().contains("## Agent skills"));
    assert!(p.join("docs/agents/domain.md").is_file() && p.join("docs/agents/triage-labels.md").is_file());
    for f in ["flow", "scan", "registry"] {
        assert!(p.join(format!(".git/fullchico/{f}.json")).is_file(), "{f}: {out}");
    }
    let status = Command::new("git").args(["status", "--porcelain"]).current_dir(&p).output().unwrap();
    assert!(String::from_utf8_lossy(&status.stdout).trim().is_empty(), "{out}");
    // o primeiro pedido vai direto para a entrevista do Matt: sem aviso de preparação, e a pergunta é livre
    let ctx = prompt_ctx(&p, &m, "s1", "quero construir um sistema de clínica para gatos");
    assert!(!ctx.contains("/fullchico:flow"), "{ctx}");
    let ask = pre_json(&p, &m, "s1", "AskUserQuestion", serde_json::json!({"questions":[]}), false);
    assert!(!ask.contains("deny"), "{ask}");
}

#[test]
fn new_project_medium_scan_and_registry_are_suggested_not_required() {
    let (p, _, out, _) = setup_new("np-defer");
    for f in ["scan", "registry"] {
        let v: serde_json::Value = serde_json::from_str(&fs::read_to_string(p.join(format!(".git/fullchico/{f}.json"))).unwrap()).unwrap();
        assert!(v["deferred"].as_str().is_some_and(|d| d.contains("1ª entrega")), "{f}: {v} {out}");
    }
}

#[test]
fn new_project_worst_an_existing_project_with_code_is_not_prepared_by_setup() {
    let (bin, home, m) = (fake_claude("np-old-bin"), temp("np-old-home"), matt_with_setup("np-old-m"));
    let r = temp("np-old");
    Command::new("git").args(["init", "-q", "-b", "main"]).current_dir(&r).status().unwrap();
    write(&r.join("src/app.ts"), "export const a = 1\n");
    Command::new("git").args(["add", "src/app.ts"]).current_dir(&r).status().unwrap();
    Command::new("git").args(["commit", "-q", "-m", "código"]).current_dir(&r).status().unwrap();
    let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
    let _ = Command::new(env!("CARGO_BIN_EXE_fullchico")).args(["setup", &r.to_string_lossy()]).env("PATH", path).env("HOME", &home).env("FULLCHICO_PLUGINS_FILE", &m).stdin(Stdio::null()).output().unwrap();
    assert!(!r.join(".git/fullchico/scan.json").exists());
}

/// Os worktrees dos implementadores (`.claude/worktrees/`) ficam fora do git do projeto, sem mexer no `.gitignore` dele.
#[test]
fn setup_keeps_the_worktrees_out_of_git_locally_and_only_once() {
    let (bin, home) = (fake_claude("su-wt-bin"), temp("su-wt-home"));
    let p = temp("su-wt-parent").join("proj");
    fullchico(&["setup", &p.to_string_lossy()], &bin, &home, "");
    fullchico(&["setup", &p.to_string_lossy()], &bin, &home, "");
    let exclude = fs::read_to_string(p.join(".git/info/exclude")).unwrap_or_default();
    assert_eq!(exclude.lines().filter(|l| l.trim() == ".claude/worktrees/").count(), 1, "{exclude}");
    assert!(!p.join(".gitignore").exists());
    write(&p.join(".claude/worktrees/agent-x/src/a.ts"), "x\n");
    let st = Command::new("git").args(["status", "--porcelain"]).current_dir(&p).output().unwrap();
    assert!(!String::from_utf8_lossy(&st.stdout).contains("worktrees"), "{}", String::from_utf8_lossy(&st.stdout));
}

// ---- o setup/install e o estado aprovado: nada legítimo do setup é desfeito pelo gancho seguinte ----

/// `fullchico setup` rodado como o Claude Code o roda: PreToolUse, o comando de verdade, PostToolUse e o gancho seguinte.
fn setup_through_hooks(r: &Path, m: &Path, bin: &Path, home: &Path) -> (String, String) {
    let cmd = format!("fullchico setup {}", r.display());
    let pre = pre_json(r, m, "s1", "Bash", serde_json::json!({ "command": cmd }), false);
    assert!(!pre.contains("deny"), "{pre}");
    let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
    let o = Command::new(env!("CARGO_BIN_EXE_fullchico"))
        .args(["setup", &r.to_string_lossy()])
        .env("PATH", path).env("HOME", home).env("FULLCHICO_PLUGINS_FILE", m)
        .stdin(Stdio::null()).output().unwrap();
    assert!(matches!(o.status.code(), Some(0 | 1)), "{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    let post = hook_event(r, m, "PostToolUse", serde_json::json!({"tool_name":"Bash","tool_input":{"command": cmd}}));
    let next = hook_event(r, m, "UserPromptSubmit", serde_json::json!({"prompt":"oi"}));
    (post, next)
}

const LOOP_MAP: &str = r#"{"version":1,"agents":{"qa":{"description":"d"}},"loop":[{"id":"contra-review","stage":"closing","run":{"agent":"qa"},"enforce":true,"on_findings":"suggest"}]}"#;

#[test]
fn setup_medium_on_a_project_that_already_has_approved_state_undoes_nothing_legitimate() {
    let (bin, home, m) = (fake_claude("su-appr-bin"), temp("su-appr-home"), matt_with_setup("su-appr-m"));
    let r = git_repo("su-appr");
    cfg(&r, LOOP_MAP);
    accept(&r, &["agents.qa"]);
    owner_approved(&r, "fullchico loop add x --stage closing --skill y");
    let (accepted, approved) = (fs::read_to_string(accepted_file(&r)).unwrap(), fs::read_to_string(approved_file(&r)).unwrap());
    let (post, next) = setup_through_hooks(&r, &m, &bin, &home);
    for out in [&post, &next] {
        assert!(!out.contains("fora do prompt") && !out.contains("\"block\""), "o setup legítimo foi desfeito: {out}");
    }
    assert_eq!(fs::read_to_string(accepted_file(&r)).unwrap(), accepted, "o aceite do dono segue");
    assert_eq!(read_cfg(&r)["loop"].as_array().unwrap().len(), 1, "os gates seguem");
    let after: serde_json::Value = serde_json::from_str(&fs::read_to_string(approved_file(&r)).unwrap()).unwrap();
    let before: serde_json::Value = serde_json::from_str(&approved).unwrap();
    assert_eq!(after["registry_hash"], before["registry_hash"]);
    assert_eq!(after["loop_hash"], before["loop_hash"]);
}

#[test]
fn setup_medium_on_a_new_project_the_deferred_registry_becomes_the_base() {
    let (bin, home, m) = (fake_claude("su-newappr-bin"), temp("su-newappr-home"), matt_with_setup("su-newappr-m"));
    let r = temp("su-newappr");
    assert!(Command::new("git").args(["init", "-q", "-b", "main"]).current_dir(&r).status().unwrap().success());
    let (post, next) = setup_through_hooks(&r, &m, &bin, &home);
    for out in [&post, &next] {
        assert!(!out.contains("fora do prompt") && !out.contains("\"block\""), "o setup do projeto novo foi desfeito: {out}");
    }
    let registry = fs::read_to_string(accepted_file(&r)).unwrap();
    assert!(registry.contains("deferred"), "{registry}");
    let approved: serde_json::Value = serde_json::from_str(&fs::read_to_string(approved_file(&r)).unwrap()).unwrap();
    assert_eq!(approved["registry"], registry.as_str(), "o primeiro registro é a base");
    // e depois do setup, uma forja do aceite ainda é pega
    write(&accepted_file(&r), r#"{"decisions":[{"id":"hooks.evil","answer":"yes"}]}"#);
    let out = hook_event(&r, &m, "UserPromptSubmit", serde_json::json!({"prompt":"oi"}));
    assert!(out.contains("fora do prompt"), "{out}");
    assert_eq!(fs::read_to_string(accepted_file(&r)).unwrap(), registry);
}
