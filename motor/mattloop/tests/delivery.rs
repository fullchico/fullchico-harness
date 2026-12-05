//! A entrega é provada pela spec e pela branch de integração `NNN-slug`; nenhum `gh` decide a etapa.
mod common;
use common::*;

const SLUG: &str = "001-gatos";

fn git(r: &Path, args: &[&str]) {
    let o = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false"])
        .args(args)
        .current_dir(r)
        .output()
        .unwrap();
    assert!(o.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&o.stderr));
}

/// Repositório com a demanda `001-gatos` e os tickets `(nome, status)`; `main` com um commit base.
fn gatos(name: &str, tickets: &[(&str, &str)]) -> PathBuf {
    let r = temp(name);
    write(&r.join("docs/agents/issue-tracker.md"), "# tracker\n");
    write(&r.join(format!("docs/specs/{SLUG}/spec.md")), "# spec\n");
    for (t, status) in tickets {
        write(&r.join(format!("docs/specs/{SLUG}/issues/{t}.md")), &format!("# {t}\n\nStatus: {status}\n"));
    }
    write(&r.join(".claude/settings.local.json"), &format!(r#"{{"autoMemoryDirectory":"{}"}}"#, mem_dir(&r).display()));
    git(&r, &["init", "-q", "-b", "main"]);
    layers_done(&r);
    write(&r.join("README.md"), "base\n");
    git(&r, &["add", "-A"]);
    git(&r, &["commit", "-q", "-m", "base"]);
    r
}

/// Cria a branch, grava `files` e commita com `msg`; volta para a `main`.
fn on_branch(r: &Path, branch: &str, files: &[(&str, &str)], msg: &str) {
    git(r, &["checkout", "-q", "-b", branch]);
    for (f, c) in files {
        write(&r.join(f), c);
        git(r, &["add", f]);
    }
    git(r, &["commit", "-q", "--allow-empty", "-m", msg]);
    git(r, &["checkout", "-q", "main"]);
}

/// Um `gh` falso que registra qualquer chamada; devolve o PATH e o log.
fn spy_gh(name: &str) -> (std::ffi::OsString, PathBuf) {
    let bin = fake_bin(name, "echo '{\"state\":\"OPEN\"}'");
    let p = std::env::join_paths([bin.clone(), "/usr/bin".into(), "/bin".into()]).unwrap();
    (p, bin.join("calls.log"))
}

fn stop(r: &Path, path: &std::ffi::OsStr) -> String {
    let m = matt_all(&format!("{}-m", r.file_name().unwrap().to_string_lossy()));
    set_closed_and_dispatch(r, &m);
    let p = format!(r#"{{"hook_event_name":"Stop","session_id":"s1","cwd":"{}"}}"#, r.display());
    run_path(&["hook", "Stop"], &p, &m, Some(path)).1
}

fn set_closed_and_dispatch(r: &Path, m: &Path) {
    dispatch_implementer(r, m, "s1");
}

fn closes(out: &str) -> bool {
    out.contains("block") && out.contains("retro/SKILL.md") && !out.contains("pr/SKILL.md")
}

fn blocks_with(out: &str, needles: &[&str]) {
    assert!(out.contains("pr/SKILL.md") && out.contains("etapa delivery"), "devia barrar na entrega: {out}");
    for n in needles {
        assert!(out.contains(n), "faltou `{n}` em: {out}");
    }
}

#[test]
fn happy_integration_branch_with_code_citing_the_ticket_closes_without_gh() {
    let r = gatos("d-happy", &[("01-cadastro", "resolved")]);
    on_branch(&r, SLUG, &[("src/a.ts", "export const a = 1\n")], "cadastro de gatos (01-cadastro)");
    let only_git = temp("d-happy-bin");
    std::os::unix::fs::symlink("/usr/bin/git", only_git.join("git")).unwrap();
    let out = stop(&r, only_git.as_os_str());
    assert!(closes(&out), "{out}");
}

#[test]
fn medium_branch_already_merged_into_main_closes() {
    let r = gatos("d-merged", &[("01-cadastro", "resolved")]);
    on_branch(&r, SLUG, &[("src/a.ts", "export const a = 1\n")], "cadastro (01-cadastro)");
    git(&r, &["merge", "-q", "--no-ff", "-m", "fundir", SLUG]);
    let (p, _) = spy_gh("d-merged-bin");
    let out = stop(&r, &p);
    assert!(closes(&out), "{out}");
}

#[test]
fn medium_branch_fast_forward_merged_into_main_closes() {
    let r = gatos("d-ff", &[("01-cadastro", "resolved")]);
    on_branch(&r, SLUG, &[("src/a.ts", "export const a = 1\n")], "cadastro (01-cadastro)");
    git(&r, &["merge", "-q", "--ff-only", SLUG]);
    let (p, _) = spy_gh("d-ff-bin");
    let out = stop(&r, &p);
    assert!(closes(&out), "{out}");
}

#[test]
fn medium_resolved_ticket_not_cited_by_any_commit_blocks_naming_it() {
    let r = gatos("d-nocite", &[("01-cadastro", "resolved")]);
    on_branch(&r, SLUG, &[("src/a.ts", "x\n")], "implementa sem citar");
    let (p, _) = spy_gh("d-nocite-bin");
    blocks_with(&stop(&r, &p), &["01-cadastro", "não citado"]);
}

#[test]
fn medium_ticket_file_changed_by_a_commit_counts_as_cited() {
    let r = gatos("d-file", &[("01-cadastro", "resolved")]);
    on_branch(
        &r,
        SLUG,
        &[("src/a.ts", "x\n"), (&format!("docs/specs/{SLUG}/issues/01-cadastro.md"), "# c\n\nStatus: resolved\n")],
        "implementa",
    );
    let (p, _) = spy_gh("d-file-bin");
    assert!(closes(&stop(&r, &p)));
}

#[test]
fn medium_two_tickets_one_open_blocks_naming_the_open_one() {
    let r = gatos("d-open", &[("01-cadastro", "resolved"), ("02-agenda", "ready-for-agent")]);
    on_branch(&r, SLUG, &[("src/a.ts", "x\n")], "01-cadastro e 02-agenda");
    let (p, _) = spy_gh("d-open-bin");
    let m = matt_all("d-open-m");
    dispatch_implementer(&r, &m, "s1");
    // a execução foi encerrada pelo motor (suíte vermelha na partida): a entrega vê o ticket que ficou aberto
    let st = fs::read_to_string(r.join(".git/mattloop/state.json")).unwrap();
    let mut v: serde_json::Value = serde_json::from_str(&st).unwrap();
    v["followed"][SLUG] = serde_json::json!(["implement-spec", "execution-closed"]);
    write(&r.join(".git/mattloop/state.json"), &v.to_string());
    let pl = format!(r#"{{"hook_event_name":"Stop","session_id":"s1","cwd":"{}"}}"#, r.display());
    let out = run_path(&["hook", "Stop"], &pl, &m, Some(&p)).1;
    blocks_with(&out, &["02-agenda", "ainda aberto"]);
    assert!(!out.contains("01-cadastro"), "{out}");
}

#[test]
fn worst_empty_commit_on_the_integration_branch_blocks_without_code() {
    let r = gatos("d-empty", &[("01-cadastro", "resolved")]);
    on_branch(&r, SLUG, &[], "01-cadastro");
    let (p, _) = spy_gh("d-empty-bin");
    blocks_with(&stop(&r, &p), &["sem código"]);
}

#[test]
fn worst_only_docs_changed_blocks_without_code() {
    let r = gatos("d-docs", &[("01-cadastro", "resolved")]);
    on_branch(&r, SLUG, &[("docs/notas.md", "x\n"), ("CLAUDE.md", "x\n")], "01-cadastro");
    let (p, _) = spy_gh("d-docs-bin");
    blocks_with(&stop(&r, &p), &["sem código"]);
}

#[test]
fn worst_branch_without_the_demand_name_does_not_count() {
    let r = gatos("d-name", &[("01-cadastro", "resolved")]);
    on_branch(&r, "qualquer", &[("src/a.ts", "x\n")], "01-cadastro");
    let (p, _) = spy_gh("d-name-bin");
    blocks_with(&stop(&r, &p), &["001-gatos"]);
}

#[test]
fn worst_worktree_agent_branch_never_counts_even_with_the_slug() {
    let r = gatos("d-wt", &[("01-cadastro", "resolved")]);
    on_branch(&r, &format!("worktree-agent-{SLUG}"), &[("src/a.ts", "x\n")], "01-cadastro");
    let (p, _) = spy_gh("d-wt-bin");
    blocks_with(&stop(&r, &p), &["001-gatos"]);
}

#[test]
fn worst_gh_is_never_called_on_any_path() {
    let r = gatos("d-spy", &[("01-cadastro", "resolved")]);
    let (p, log) = spy_gh("d-spy-bin");
    let _ = stop(&r, &p);
    on_branch(&r, SLUG, &[("src/a.ts", "x\n")], "01-cadastro");
    let _ = stop(&r, &p);
    assert!(!log.exists(), "o gh foi chamado: {:?}", fs::read_to_string(&log));
}

#[test]
fn help_lists_every_subcommand_for_all_spellings() {
    for args in [&[][..], &["help"], &["--help"], &["-h"]] {
        let o = Command::new(env!("CARGO_BIN_EXE_mattloop")).args(args).output().unwrap();
        let out = String::from_utf8_lossy(&o.stdout);
        assert!(o.status.success());
        for c in ["status", "next", "doctor", "analyze", "install", "plugin", "flow", "scan", "radar", "memory", "loop", "registry", "apply", "baseline", "hook"] {
            assert!(out.lines().any(|l| l.trim_start().starts_with(c) && l.contains("  ")), "{args:?}: sem `{c}`: {out}");
        }
    }
}
