//! Cafeína (Mac): impede o sono enquanto o Claude trabalha e por um período pedido pelo dono.
//! - manual (`fullchico awake 3h`): `caffeinate -is -t <s>` (para controle remoto: o Mac não dorme nem na tomada);
//! - automática (ganchos): `caffeinate -i -t 900`, renovado no máximo a cada 5 min; parou de trabalhar, expira sozinho.
//! Fora do Mac (sem `caffeinate`) não faz nada. Desliga a automática no projeto com `env.FULLCHICO_AWAKE=off`.
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub(crate) const SWITCH: &str = "FULLCHICO_AWAKE";
const AUTO_SECS: u64 = 900;
const AUTO_RENEW: u64 = 300;
const MAX_SECS: u64 = 24 * 3600;

fn caffeinate() -> PathBuf {
    std::env::var_os("FULLCHICO_CAFFEINATE").map_or_else(|| PathBuf::from("/usr/bin/caffeinate"), PathBuf::from)
}

fn state_dir() -> PathBuf {
    std::env::var_os("FULLCHICO_AWAKE_DIR").map_or_else(|| std::env::temp_dir().join("fullchico-awake"), PathBuf::from)
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// "3h", "90m", "2h30m", "45s" em segundos (1 s a 24 h).
fn parse(text: &str) -> Option<u64> {
    let (mut total, mut num) = (0u64, String::new());
    for c in text.trim().chars() {
        if c.is_ascii_digit() {
            num.push(c);
        } else {
            let n: u64 = num.parse().ok()?;
            num.clear();
            let unit = match c { 'h' => 3600, 'm' => 60, 's' => 1, _ => return None };
            total = total.checked_add(n.checked_mul(unit)?)?;
        }
    }
    if !num.is_empty() {
        return None;
    }
    (1..=MAX_SECS).contains(&total).then_some(total)
}

/// O pid é um caffeinate nosso (o sistema reaproveita pids: nunca se mata outro programa).
fn ours(pid: u32) -> bool {
    let out = Command::new("ps").args(["-p", &pid.to_string(), "-o", "args="]).stderr(Stdio::null()).output();
    out.is_ok_and(|o| String::from_utf8_lossy(&o.stdout).contains(&*caffeinate().to_string_lossy()))
}

/// O caffeinate de `kind` (`manual` ou `auto`) registrado e vivo: (pid, até quando).
fn running(kind: &str) -> Option<(u32, u64)> {
    let text = std::fs::read_to_string(state_dir().join(kind)).ok()?;
    let mut it = text.split_whitespace();
    let (pid, until) = (it.next()?.parse().ok()?, it.next()?.parse().ok()?);
    (until > now() && ours(pid)).then_some((pid, until))
}

fn stop(kind: &str) {
    if let Some((pid, _)) = running(kind) {
        let _ = Command::new("kill").arg(pid.to_string()).status();
    }
    let _ = std::fs::remove_file(state_dir().join(kind));
}

fn start(kind: &str, args: &[&str], secs: u64) -> Result<u64, String> {
    let bin = caffeinate();
    if !bin.is_file() {
        return Err("sem `caffeinate` nesta máquina (só existe no Mac)".into());
    }
    stop(kind);
    let child = Command::new(&bin).args(args).arg("-t").arg(secs.to_string())
        .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|e| e.to_string())?;
    let until = now() + secs;
    let written = std::fs::create_dir_all(state_dir()).and_then(|_| std::fs::write(state_dir().join(kind), format!("{} {until}\n", child.id())));
    if let Err(e) = written {
        // sem registro o processo ficaria órfão (nem `off` nem `status` o veriam): desfaz
        let mut child = child;
        let _ = child.kill();
        return Err(e.to_string());
    }
    Ok(until)
}

fn clock(until: u64) -> String {
    let left = until.saturating_sub(now());
    format!("{}h{:02}m", left / 3600, (left % 3600) / 60)
}

/// Os ganchos: renova a cafeína automática enquanto o Claude trabalha (no máximo a cada 5 min).
pub fn renew(project: &Path) {
    if crate::base::belt::switched_off(project, SWITCH) || !caffeinate().is_file() {
        return;
    }
    let fresh = std::fs::metadata(state_dir().join("auto")).and_then(|m| m.modified()).ok()
        .and_then(|t| t.elapsed().ok()).is_some_and(|age| age < Duration::from_secs(AUTO_RENEW));
    if fresh && running("auto").is_some() {
        return;
    }
    // ganchos paralelos (subagentes): só um renova; a trava velha (processo que morreu no meio) vence em 10 s
    let _ = std::fs::create_dir_all(state_dir());
    let lock = state_dir().join("auto.lock");
    let stale = std::fs::metadata(&lock).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|a| a > Duration::from_secs(10));
    if stale {
        let _ = std::fs::remove_file(&lock);
    }
    if std::fs::OpenOptions::new().write(true).create_new(true).open(&lock).is_err() {
        return;
    }
    let _ = start("auto", &["-i"], AUTO_SECS);
    let _ = std::fs::remove_file(&lock);
}

/// `fullchico awake <período>|off|status`.
pub fn run(args: &[String]) -> i32 {
    match args.first().map(String::as_str) {
        Some("off") => {
            stop("manual");
            stop("auto");
            println!("cafeína desligada (manual e automática); a automática volta sozinha se o Claude voltar a trabalhar");
            0
        }
        Some("status") | None => {
            match running("manual") {
                Some((_, until)) => println!("cafeína manual ligada: faltam {}", clock(until)),
                None => println!("cafeína manual desligada"),
            }
            if let Some((_, until)) = running("auto") {
                println!("cafeína automática (Claude trabalhando): faltam {}", clock(until));
            }
            0
        }
        Some(period) => {
            let Some(secs) = parse(period) else {
                eprintln!("período inválido: {period:?}; use algo como 3h, 90m ou 2h30m (até 24h)");
                return 2;
            };
            match start("manual", &["-is"], secs) {
                Ok(until) => {
                    println!("cafeína ligada por {}: o Mac não dorme até lá (a tampa fechada ainda o faz dormir); desligue com `fullchico awake off`", clock(until));
                    0
                }
                Err(e) => {
                    eprintln!("{e}");
                    1
                }
            }
        }
    }
}
