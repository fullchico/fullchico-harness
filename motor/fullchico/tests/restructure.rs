//! O núcleo por arquivos: o Stop confere só arquivos (spec, tickets, branch, evidência, retro, memória) e lista tudo o que falta;
//! a evidência (review-standards.md, review-spec.md, <passo>.md) só vem de subagente e vale sobre o commit final da branch de integração.
mod common;
use common::*;

const SLUG: &str = "001-gatos";
const ACTIVE: &str = r#","stop_hook_active":true"#;

fn git(r: &Path, args: &[&str]) -> String {
    let o = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false"])
        .args(args)
        .current_dir(r)
        .output()
        .unwrap();
    assert!(o.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).trim().to_string()
}

/// Repositório com a spec `001-gatos` (sem tickets), `main` com um commit base, camadas prontas e memória ligada.
fn base(name: &str) -> (PathBuf, PathBuf) {
    let r = temp(name);
    write(&r.join("docs/agents/issue-tracker.md"), "# tracker\n");
    write(&r.join(format!("docs/specs/{SLUG}/spec.md")), "# spec\n");
    write(&r.join(".claude/settings.local.json"), &format!(r#"{{"autoMemoryDirectory":"{}"}}"#, mem_dir(&r).display()));
    git(&r, &["init", "-q", "-b", "main"]);
    layers_done(&r);
    write(&r.join("README.md"), "base\n");
    git(&r, &["add", "-A"]);
    git(&r, &["commit", "-q", "-m", "base"]);
    (r, matt_all(&format!("{name}-m")))
}

fn ticket(r: &Path, name: &str, status: &str) {
    write(&r.join(format!("docs/specs/{SLUG}/issues/{name}.md")), &format!("# {name}\n\nStatus: {status}\n"));
}

/// A branch de integração com código que cita o ticket; volta para a `main`. Devolve a ponta.
fn integrate(r: &Path) -> String {
    git(r, &["checkout", "-q", "-b", SLUG]);
    write(&r.join("src/a.ts"), "export const a = 1\n");
    git(r, &["add", "src/a.ts"]);
    git(r, &["commit", "-q", "-m", "cadastro de gatos (01-cadastro)"]);
    let tip = git(r, &["rev-parse", SLUG]);
    git(r, &["checkout", "-q", "main"]);
    tip
}

fn evidence(r: &Path, file: &str, body: &str) {
    write(&r.join(format!("docs/specs/{SLUG}/{file}")), body);
}

/// Os dois revisores com o mesmo veredito; os testes vão no de Spec.
fn review(r: &Path, verdict: &str, tests: &str, commit: &str) {
    evidence(r, "review-standards.md", &format!("# review\n\n## Standards\nok\n\n{verdict}\nCommit: {commit}\n"));
    evidence(r, "review-spec.md", &format!("# review\n\n## Spec\nok\n\n{verdict}\n{tests}\nCommit: {commit}\n"));
}

const OK: &str = "VERDICT: ok";
const PASS: &str = "TESTS: pass (12 testes)";

fn audit(r: &Path, commit: &str) {
    evidence(r, "audit.md", &format!("# audit\n\nnada grave\nCommit: {commit}\n"));
}

fn with_audit_step(r: &Path) {
    cfg(r, &serde_json::json!({"loop": [loop_step("audit", "closing", serde_json::json!({"skill": "ponytail-audit"}), "suggest")]}).to_string());
    owner_approved(r, "fullchico loop add audit --stage closing --skill ponytail-audit"); // o dono aprovou o gate
}

fn stop(r: &Path, m: &Path) -> String {
    stop_json(r, m, "s1", "")
}

/// Demanda completa só por arquivos, no ponto em que só falta o fechamento.
fn at_closing(name: &str) -> (PathBuf, PathBuf, String) {
    let (r, m) = base(name);
    ticket(&r, "01-cadastro", "resolved");
    let tip = integrate(&r);
    with_audit_step(&r);
    review(&r, OK, PASS, &tip);
    (r, m, tip)
}

fn reason(out: &str) -> String {
    let v: serde_json::Value = serde_json::from_str(out).unwrap_or_else(|_| panic!("sem bloqueio: {out:?}"));
    assert_eq!(v["decision"], "block", "{out}");
    v["reason"].as_str().unwrap().to_string()
}

#[test]
fn happy_the_whole_cycle_by_files_reaches_end_and_the_last_stop_releases() {
    let (r, m) = base("rs-happy");
    // tickets
    let t = reason(&stop(&r, &m));
    assert!(t.contains(SLUG) && t.contains("etapa tickets") && t.contains("issues/NN-slug.md"), "{t}");
    // delivery: ticket aberto, sem branch, sem review
    ticket(&r, "01-cadastro", "ready-for-agent");
    let t = reason(&stop(&r, &m));
    assert!(t.contains("etapa delivery") && t.contains("01-cadastro ainda aberto") && t.contains("review"), "{t}");
    ticket(&r, "01-cadastro", "resolved");
    let tip = integrate(&r);
    review(&r, OK, PASS, &tip);
    // closing: audit, retro e memória, tudo junto
    with_audit_step(&r);
    let t = reason(&stop(&r, &m));
    assert!(t.contains("etapa closing") && t.contains("audit.md") && t.contains("retro.md") && t.contains("memória"), "{t}");
    audit(&r, &tip);
    write_retro(&r, SLUG);
    memory_note(&r, &m, "s1");
    assert_eq!(stop(&r, &m), "");
    assert!(status(&r, &m, "s1").contains("end"));
}

#[test]
fn text_is_the_short_one_with_the_list_and_the_pointer_to_the_cycle_skill() {
    let (r, m, _) = at_closing("rs-text");
    let t = reason(&stop(&r, &m));
    assert!(t.starts_with(&format!("Ciclo — demanda {SLUG}, etapa closing. Falta: ")), "{t}");
    assert!(t.ends_with("Como fazer: siga /fullchico:cycle (etapa closing)."), "{t}");
    for banned in ["SKILL.md", "PR", "Leia o texto", "pr/"] {
        assert!(!t.contains(banned), "`{banned}` em: {t}");
    }
}

#[test]
fn medium_audit_by_file_alone_advances_with_no_skill_read_recorded() {
    let (r, m, tip) = at_closing("rs-audit-file");
    write_retro(&r, SLUG);
    memory_note(&r, &m, "s1");
    assert!(reason(&stop(&r, &m)).contains("audit.md"));
    audit(&r, &tip);
    assert_eq!(stop(&r, &m), "");
    let st = state_json(&r);
    assert!(st.get("skills_read").is_none() || st["skills_read"].as_object().is_none_or(|o| o.is_empty()), "{st}");
}

#[test]
fn medium_review_with_findings_stays_in_delivery_and_lists_review() {
    let (r, m) = base("rs-findings");
    ticket(&r, "01-cadastro", "resolved");
    let tip = integrate(&r);
    review(&r, "VERDICT: findings", PASS, &tip);
    let t = reason(&stop(&r, &m));
    assert!(t.contains("etapa delivery") && t.contains("review"), "{t}");
    review(&r, OK, PASS, &tip);
    assert!(reason(&stop(&r, &m)).contains("etapa closing"));
}

#[test]
fn medium_closing_with_three_gaps_lists_the_three_together() {
    let (r, m, _) = at_closing("rs-three");
    let t = reason(&stop(&r, &m));
    for gap in ["audit.md", "retro.md", "memória"] {
        assert!(t.contains(gap), "faltou `{gap}` em: {t}");
    }
}

#[test]
fn worst_review_without_tests_pass_is_a_gap() {
    let (r, m) = base("rs-notests");
    ticket(&r, "01-cadastro", "resolved");
    let tip = integrate(&r);
    review(&r, OK, "", &tip);
    let t = reason(&stop(&r, &m));
    assert!(t.contains("etapa delivery") && t.contains("TESTS: pass"), "{t}");
}

#[test]
fn worst_empty_audit_file_is_a_gap() {
    let (r, m, _) = at_closing("rs-emptyaudit");
    write_retro(&r, SLUG);
    memory_note(&r, &m, "s1");
    evidence(&r, "audit.md", "");
    assert!(reason(&stop(&r, &m)).contains("audit.md"));
}

#[test]
fn worst_three_stops_without_change_are_a_failure() {
    let (r, m, _) = at_closing("rs-cap");
    assert!(stop_json(&r, &m, "s1", "").contains("block"));
    assert!(stop_json(&r, &m, "s1", ACTIVE).contains("block"));
    assert!(stop_json(&r, &m, "s1", ACTIVE).contains("block"));
    let out = stop_json(&r, &m, "s1", ACTIVE);
    assert!(!out.contains("\"block\"") && out.contains("fracasso"), "{out}");
}

#[test]
fn worst_three_stops_with_one_gap_less_each_time_are_not_a_failure() {
    let (r, m, tip) = at_closing("rs-progress");
    assert!(stop_json(&r, &m, "s1", "").contains("block"));
    audit(&r, &tip);
    assert!(stop_json(&r, &m, "s1", ACTIVE).contains("retro.md"));
    write_retro(&r, SLUG);
    assert!(stop_json(&r, &m, "s1", ACTIVE).contains("memória"));
    // o conjunto mudou a cada Stop: o contador zerou, a quarta tentativa ainda bloqueia
    let out = stop_json(&r, &m, "s1", ACTIVE);
    assert!(out.contains("\"block\"") && !out.contains("fracasso"), "{out}");
}

#[test]
fn worst_a_changed_set_of_the_same_size_also_resets_the_cap() {
    let (r, m, tip) = at_closing("rs-swap");
    assert!(stop_json(&r, &m, "s1", "").contains("block"));
    assert!(stop_json(&r, &m, "s1", ACTIVE).contains("block"));
    audit(&r, &tip);
    write(&r.join(format!("docs/specs/{SLUG}/retro.md")), "# Retro: x\n"); // troca "audit" por "retro inválido"
    let out = stop_json(&r, &m, "s1", ACTIVE);
    assert!(out.contains("\"block\"") && !out.contains("fracasso"), "{out}");
}

#[test]
fn regression_the_real_case_spec_tickets_branch_review_audit_retro_memory_reach_end() {
    let (r, m, tip) = at_closing("rs-real");
    audit(&r, &tip);
    write_retro(&r, SLUG);
    write(&mem_dir(&r).join("nota.md"), "---\nname: n\n---\n");
    memory_note(&r, &m, "s1");
    assert_eq!(stop(&r, &m), "");
    assert!(status(&r, &m, "s1").contains("end"));
}

// ---- evidência só de subagente ----

#[test]
fn forgery_main_session_cannot_write_review_or_a_loop_step_file_but_a_subagent_can() {
    let (r, m, _) = at_closing("rs-forge-write");
    for file in ["review-standards.md", "review-spec.md", "audit.md"] {
        let rel = format!("docs/specs/{SLUG}/{file}");
        for tool in ["Write", "Edit", "MultiEdit"] {
            assert_denied_with(&pre(&r, &m, "s1", tool, &rel), &["subagente"]);
            assert_eq!(pre_as(&r, &m, "s1", tool, &rel, true), "", "o subagente escreve {file} com {tool}");
        }
    }
    // o que não é evidência segue livre
    assert_eq!(pre(&r, &m, "s1", "Write", &format!("docs/specs/{SLUG}/notas.md")), "");
    assert_eq!(pre(&r, &m, "s1", "Write", &format!("docs/specs/{SLUG}/retro.md")), "");
}

#[test]
fn forgery_terminal_evidence_by_the_main_session_is_blocked_after_the_command_new_or_changed() {
    let (r, m, _) = at_closing("rs-forge-bash");
    let new = bash_cycle(&r, &m, "s1", &format!("echo 'VERDICT: ok' > docs/specs/{SLUG}/audit.md"), false);
    assert!(new.contains("block") && new.contains("audit.md") && new.contains("subagente"), "{new}");
    let changed = bash_cycle(&r, &m, "s1", &format!("echo 'VERDICT: ok' > docs/specs/{SLUG}/review-spec.md"), false);
    assert!(changed.contains("block") && changed.contains("review-spec.md"), "{changed}");
    // comando que não mexe em evidência passa; o subagente também escreve pelo terminal
    assert_eq!(bash_cycle(&r, &m, "s1", &format!("echo x > docs/specs/{SLUG}/notas.md"), false), "");
    assert_eq!(bash_cycle(&r, &m, "s1", &format!("echo 'Commit: abc1234' > docs/specs/{SLUG}/audit.md"), true), "");
}

// ---- evidência presa ao commit ----

#[test]
fn bound_review_of_an_old_commit_is_a_gap_and_a_short_sha_of_the_tip_counts() {
    let (r, m) = base("rs-old");
    ticket(&r, "01-cadastro", "resolved");
    let tip = integrate(&r);
    review(&r, OK, PASS, &tip[..9]);
    assert!(reason(&stop(&r, &m)).contains("etapa closing"), "sha curto da ponta vale");
    let old = git(&r, &["rev-parse", "main"]);
    review(&r, OK, PASS, &old);
    let t = reason(&stop(&r, &m));
    assert!(t.contains("etapa delivery") && t.contains("commit antigo"), "{t}");
}

#[test]
fn bound_evidence_can_be_committed_but_new_code_after_it_invalidates() {
    // a evidência vale sobre o último commit de CÓDIGO: commitar só docs/specs não a derruba; código novo, sim
    let (r, m) = base("rs-commit-ev");
    ticket(&r, "01-cadastro", "resolved");
    let tip = integrate(&r);
    git(&r, &["checkout", "-q", SLUG]);
    review(&r, OK, PASS, &tip);
    git(&r, &["add", "docs"]);
    git(&r, &["commit", "-q", "-m", "evidência da revisão"]);
    // a sessão fica na branch de integração, onde a evidência commitada está
    assert!(reason(&stop(&r, &m)).contains("etapa closing"), "commit só de docs não invalida a evidência");
    write(&r.join("src/b.ts"), "export const b = 2\n");
    git(&r, &["add", "src/b.ts"]);
    git(&r, &["commit", "-q", "-m", "mais código (01-cadastro)"]);
    let t = reason(&stop(&r, &m));
    assert!(t.contains("etapa delivery") && t.contains("commit antigo"), "código novo depois da revisão invalida: {t}");
    // sha que não pertence à branch de integração não vale
    review(&r, OK, PASS, "deadbeefdeadbeef");
    assert!(reason(&stop(&r, &m)).contains("commit antigo"));
}

#[test]
fn bound_audit_without_a_commit_line_is_a_gap() {
    let (r, m, _) = at_closing("rs-nocommit");
    write_retro(&r, SLUG);
    memory_note(&r, &m, "s1");
    evidence(&r, "audit.md", "# audit\n\nnada grave\n");
    let t = reason(&stop(&r, &m));
    assert!(t.contains("audit.md") && t.contains("Commit:"), "{t}");
}

#[test]
fn bound_new_code_after_the_review_makes_the_review_old() {
    let (r, m, _) = at_closing("rs-newcode");
    git(&r, &["checkout", "-q", SLUG]);
    write(&r.join("src/b.ts"), "export const b = 1\n");
    git(&r, &["add", "src/b.ts"]);
    git(&r, &["commit", "-q", "-m", "mais código (01-cadastro)"]);
    git(&r, &["checkout", "-q", "main"]);
    let t = reason(&stop(&r, &m));
    assert!(t.contains("etapa delivery") && t.contains("commit antigo"), "{t}");
}

// ---- entrevista ----

#[test]
fn interview_with_a_demand_request_and_no_spec_lets_the_stop_through_and_code_stays_denied() {
    let r = temp("rs-interview");
    git(&r, &["init", "-q", "-b", "main"]);
    write(&r.join("docs/agents/issue-tracker.md"), "# tracker\n\nSpecs em `docs/specs/<slug>/`.\n");
    layers_done(&r);
    let m = matt_all("rs-interview-m");
    prompt_ctx(&r, &m, "s1", "crie a api de gatos");
    assert_eq!(stop(&r, &m), "", "a entrevista é conversa com o dono: o Stop libera");
    assert_denied_with(&pre(&r, &m, "s1", "Write", "src/a.ts"), &["não há spec"]);
}

// ---- cancelar uma demanda em fracasso ----

fn failed_demand(name: &str) -> (PathBuf, PathBuf) {
    let (r, m, _) = at_closing(name);
    stop_json(&r, &m, "s1", "");
    for _ in 0..3 {
        stop_json(&r, &m, "s1", ACTIVE);
    }
    assert!(status(&r, &m, "s1").contains("FRACASSO"), "{}", status(&r, &m, "s1"));
    (r, m)
}

#[test]
fn cancel_happy_a_failed_demand_stops_blocking_a_new_one_and_keeps_its_history() {
    let (r, m) = failed_demand("rs-cancel");
    add_demand(&r, "002-novo");
    let (code, out) = run_path_in(&r, &["cancel", SLUG], &m);
    assert_eq!(code, 0, "{out}");
    // a sessão que estava na demanda cancelada e uma nova seguem a única aberta
    assert!(status(&r, &m, "s1").starts_with("002-novo"), "{}", status(&r, &m, "s1"));
    assert!(status(&r, &m, "s2").starts_with("002-novo"), "{}", status(&r, &m, "s2"));
    // o histórico fica: a pasta da demanda cancelada não é apagada
    assert!(r.join(format!("docs/specs/{SLUG}/spec.md")).exists());
}

#[test]
fn cancel_worst_a_demand_that_did_not_fail_cannot_be_cancelled() {
    let (r, m, _) = at_closing("rs-cancel-open");
    let (code, out) = run_path_in(&r, &["cancel", SLUG], &m);
    assert_eq!(code, 2, "{out}");
    assert!(status(&r, &m, "s1").starts_with(SLUG), "{}", status(&r, &m, "s1"));
}

#[test]
fn cancel_worst_an_unknown_demand_is_refused() {
    let (r, m) = failed_demand("rs-cancel-unknown");
    let (code, _) = run_path_in(&r, &["cancel", "999-nada"], &m);
    assert_eq!(code, 2);
    let (code, _) = run_path_in(&r, &["cancel"], &m);
    assert_eq!(code, 2);
}

fn run_path_in(r: &Path, args: &[&str], m: &Path) -> (i32, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_fullchico"))
        .args(args)
        .env("PATH", fake_gh_path())
        .env("FULLCHICO_PLUGINS_FILE", m)
        .current_dir(r)
        .output()
        .unwrap();
    (o.status.code().unwrap_or(-1), format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)))
}

// ---- projeto novo: depois da 1ª entrega, o fechamento sugere scan e registry (não trava) ----

#[test]
fn new_project_closing_suggests_scan_and_registry_without_blocking() {
    let (r, m, _) = at_closing("rs-deferred");
    for f in ["scan", "registry"] {
        write(&r.join(format!(".git/fullchico/{f}.json")), r#"{"version":1,"deferred":"projeto novo: sugerido após a 1ª entrega, quando já houver stack","decisions":[],"demands":[]}"#);
    }
    let st = status(&r, &m, "s1");
    assert!(st.contains("/fullchico:scan") && st.contains("/fullchico:registry") && st.contains("não trava"), "{st}");
    // o que falta no fechamento continua sendo só o de sempre: a sugestão não entra na lista de faltas
    let why = reason(&stop(&r, &m));
    assert!(!why.contains("scan"), "{why}");
}

// ---- revisão em dois revisores (os dois eixos do code-review do Matt, cada um no seu subagente) ----

fn axis_file(r: &Path, file: &str, heading: &str, verdict: &str, tests: &str, commit: &str) {
    evidence(r, file, &format!("# {file}\n\n{heading}\nachados\n\n{verdict}\n{tests}\nCommit: {commit}\n"));
}

#[test]
fn two_reviewers_happy_each_axis_in_its_own_file_closes_the_delivery() {
    let (r, m) = base("rs-two");
    ticket(&r, "01-cadastro", "resolved");
    let tip = integrate(&r);
    axis_file(&r, "review-standards.md", "## Standards", OK, "", &tip);
    axis_file(&r, "review-spec.md", "## Spec", OK, PASS, &tip);
    let st = status(&r, &m, "s1");
    assert!(st.contains("closing"), "{st}");
}

#[test]
fn two_reviewers_worst_one_axis_missing_or_with_findings_holds_the_delivery() {
    let (r, m) = base("rs-two-worst");
    ticket(&r, "01-cadastro", "resolved");
    let tip = integrate(&r);
    axis_file(&r, "review-standards.md", "## Standards", OK, "", &tip);
    let why = reason(&stop(&r, &m));
    assert!(why.contains("review-spec.md ausente"), "{why}");
    axis_file(&r, "review-spec.md", "## Spec", "VERDICT: findings", PASS, &tip);
    let why = reason(&stop(&r, &m));
    assert!(why.contains("review-spec.md: o revisor achou problemas"), "{why}");
}

#[test]
fn two_reviewers_medium_the_spec_reviewer_runs_the_tests_and_keeps_its_heading() {
    let (r, m) = base("rs-two-medium");
    ticket(&r, "01-cadastro", "resolved");
    let tip = integrate(&r);
    axis_file(&r, "review-standards.md", "## Standards", OK, "", &tip);
    axis_file(&r, "review-spec.md", "## Outro", OK, "", &tip);
    let why = reason(&stop(&r, &m));
    assert!(why.contains("review-spec.md sem a seção `## Spec`") && why.contains("review-spec.md sem a linha `TESTS: pass`"), "{why}");
}

/// Fechada é fechada: depois do fim (retro feita), mudar a regra da evidência não reabre a demanda.
#[test]
fn closed_demand_stays_closed_when_the_evidence_rules_change() {
    let (r, m, tip) = at_closing("rs-frozen");
    audit(&r, &tip);
    write_retro(&r, SLUG);
    memory_nothing(&r, &m);
    assert!(status(&r, &m, "s1").starts_with("sem demanda"), "{}", status(&r, &m, "s1"));
    // a regra mudou: a evidência da revisão de antes não vale mais (aqui, simulada apagando os arquivos)
    for f in ["review-standards.md", "review-spec.md"] {
        std::fs::remove_file(r.join(format!("docs/specs/{SLUG}/{f}"))).unwrap();
    }
    assert!(status(&r, &m, "s1").starts_with("sem demanda"), "{}", status(&r, &m, "s1"));
    assert!(status(&r, &m, "s2").starts_with("sem demanda"), "{}", status(&r, &m, "s2"));
}
