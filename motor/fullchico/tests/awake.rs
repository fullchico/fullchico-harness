//! Cafeína: manual com período (`fullchico awake 3h`, para controle remoto) e automática enquanto o Claude trabalha
//! (os ganchos renovam um `caffeinate` curto). Um `caffeinate` de mentira anota as chamadas e fica vivo até ser morto.
mod common;
use common::*;

fn fake_caffeinate(name: &str) -> (PathBuf, PathBuf) {
    let d = temp(name);
    let bin = d.join("caffeinate");
    write(&bin, "#!/bin/sh\necho \"$*\" >> \"$(dirname \"$0\")/calls.log\"\nsleep 30\n");
    Command::new("chmod").args(["+x", &bin.to_string_lossy()]).status().unwrap();
    (bin, d.join("state"))
}

fn awake(args: &[&str], bin: &Path, state: &Path, cwd: &Path) -> (i32, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_fullchico"))
        .args(["awake"]).args(args)
        .env("FULLCHICO_CAFFEINATE", bin).env("FULLCHICO_AWAKE_DIR", state)
        .current_dir(cwd).stdin(Stdio::null()).output().unwrap();
    (o.status.code().unwrap_or(-1), format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)))
}

/// O que o caffeinate de mentira anotou (ele roda solto: espera até 2 s a anotação chegar).
fn calls(bin: &Path) -> String {
    let f = bin.parent().unwrap().join("calls.log");
    for _ in 0..20 {
        if let Ok(t) = std::fs::read_to_string(&f) {
            return t;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    String::new()
}

fn hook(event: &str, r: &Path, bin: &Path, state: &Path) {
    let p = serde_json::json!({"hook_event_name": event, "tool_name": "Read", "session_id": "s1", "cwd": r, "tool_input": {}});
    let mut c = Command::new(env!("CARGO_BIN_EXE_fullchico"))
        .args(["hook", event]).env("FULLCHICO_CAFFEINATE", bin).env("FULLCHICO_AWAKE_DIR", state)
        .stdin(Stdio::piped()).stdout(Stdio::null()).spawn().unwrap();
    c.stdin.take().unwrap().write_all(p.to_string().as_bytes()).unwrap();
    c.wait().unwrap();
}

#[test]
fn manual_happy_a_period_keeps_awake_and_off_stops_it() {
    let (bin, state) = fake_caffeinate("aw-manual");
    let d = temp("aw-manual-cwd");
    let (code, out) = awake(&["2h30m"], &bin, &state, &d);
    assert_eq!(code, 0, "{out}");
    assert!(calls(&bin).contains("-is -t 9000"), "{}", calls(&bin));
    let (_, st) = awake(&["status"], &bin, &state, &d);
    assert!(st.contains("ligada"), "{st}");
    let (code, out) = awake(&["off"], &bin, &state, &d);
    assert_eq!(code, 0, "{out}");
    let (_, st) = awake(&["status"], &bin, &state, &d);
    assert!(st.contains("desligada"), "{st}");
}

#[test]
fn manual_medium_a_new_period_replaces_the_old_one() {
    let (bin, state) = fake_caffeinate("aw-replace");
    let d = temp("aw-replace-cwd");
    awake(&["1h"], &bin, &state, &d);
    awake(&["45m"], &bin, &state, &d);
    let running = Command::new("pgrep").args(["-f", &format!("{} ", bin.display())]).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&running.stdout).lines().count(), 1, "um só caffeinate manual vivo");
    awake(&["off"], &bin, &state, &d);
}

#[test]
fn manual_worst_a_bad_period_is_refused_and_starts_nothing() {
    let (bin, state) = fake_caffeinate("aw-bad");
    let d = temp("aw-bad-cwd");
    for bad in ["", "tres horas", "0m", "25h", "-1h"] {
        let (code, _) = awake(&[bad], &bin, &state, &d);
        assert_eq!(code, 2, "{bad:?}");
    }
    assert!(calls(&bin).is_empty());
}

#[test]
fn auto_happy_working_renews_a_short_caffeinate_at_most_once_in_five_minutes() {
    let (bin, state) = fake_caffeinate("aw-auto");
    let r = git_repo("aw-auto-r");
    hook("PostToolUse", &r, &bin, &state);
    hook("PostToolUse", &r, &bin, &state);
    hook("UserPromptSubmit", &r, &bin, &state);
    let c = calls(&bin);
    assert_eq!(c.lines().count(), 1, "{c}");
    assert!(c.contains("-i -t 900"), "{c}");
    awake(&["off"], &bin, &state, &r);
}

#[test]
fn auto_worst_switched_off_in_the_project_or_without_caffeinate_does_nothing() {
    let (bin, state) = fake_caffeinate("aw-off");
    let r = git_repo("aw-off-r");
    write(&r.join(".claude/settings.json"), r#"{"env":{"FULLCHICO_AWAKE":"off"}}"#);
    hook("PostToolUse", &r, &bin, &state);
    assert!(calls(&bin).is_empty());
    // sem caffeinate na máquina (fora do Mac): segue sem erro e sem saída
    let r2 = git_repo("aw-none-r");
    hook("PostToolUse", &r2, &temp("aw-none").join("caffeinate"), &state);
}

fn alive_count(bin: &Path) -> usize {
    let o = Command::new("pgrep").args(["-f", &bin.to_string_lossy()]).output().unwrap();
    String::from_utf8_lossy(&o.stdout).lines().count()
}

#[test]
fn off_stops_the_automatic_too() {
    let (bin, state) = fake_caffeinate("aw-off-both");
    let r = git_repo("aw-off-both-r");
    hook("PostToolUse", &r, &bin, &state);
    awake(&["1h"], &bin, &state, &r);
    calls(&bin);
    let (_, out) = awake(&["off"], &bin, &state, &r);
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert_eq!(alive_count(&bin), 0, "{out}");
    assert!(out.contains("automática"), "{out}");
}

#[test]
fn worst_a_huge_period_is_refused_not_wrapped() {
    let (bin, state) = fake_caffeinate("aw-huge");
    let d = temp("aw-huge-cwd");
    for bad in ["18446744073709551615h", "1152921504606846977h", "99999999999999999999m"] {
        let (code, _) = awake(&[bad], &bin, &state, &d);
        assert_eq!(code, 2, "{bad}");
    }
}

#[test]
fn worst_a_recycled_pid_of_another_program_is_never_killed() {
    let (bin, state) = fake_caffeinate("aw-pid");
    let d = temp("aw-pid-cwd");
    let mut other = Command::new("sleep").arg("30").spawn().unwrap();
    std::fs::create_dir_all(&state).unwrap();
    let until = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() + 3600;
    std::fs::write(state.join("manual"), format!("{} {until}\n", other.id())).unwrap();
    awake(&["off"], &bin, &state, &d);
    assert!(other.try_wait().unwrap().is_none(), "matou um processo que não era o caffeinate");
    other.kill().unwrap();
}

#[test]
fn worst_parallel_hooks_leave_a_single_automatic() {
    let (bin, state) = fake_caffeinate("aw-race");
    let r = git_repo("aw-race-r");
    let hs: Vec<_> = (0..6).map(|_| { let (r, b, s) = (r.clone(), bin.clone(), state.clone()); std::thread::spawn(move || hook("PostToolUse", &r, &b, &s)) }).collect();
    hs.into_iter().for_each(|h| h.join().unwrap());
    std::thread::sleep(std::time::Duration::from_millis(500));
    assert_eq!(alive_count(&bin), 1, "{}", calls(&bin));
    awake(&["off"], &bin, &state, &r);
}
