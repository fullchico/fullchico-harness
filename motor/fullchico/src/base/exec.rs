//! O único executor de subprocesso: roda com prazo e devolve o stdout, ou `None` em qualquer falha.
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Roda `program args` em `dir`; devolve o stdout se sair com sucesso dentro de `timeout`.
pub fn capture(dir: &Path, program: &str, args: &[&str], timeout: Duration) -> Option<String> {
    capture_with_stdin(dir, program, args, None, timeout)
}

/// O programa existe em algum diretório do PATH?
pub fn on_path(program: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(program).is_file()))
}

/// Como `capture`, mas entrega `input` ao stdin do programa (e o fecha) antes de esperar.
pub fn capture_with_stdin(dir: &Path, program: &str, args: &[&str], input: Option<&str>, timeout: Duration) -> Option<String> {
    let (ok, out) = run_with_stdin(dir, program, args, input, timeout)?;
    ok.then_some(out)
}

/// Como `capture`, mas devolve também a saída de um programa que terminou com erro: `(sucesso, stdout)`;
/// `None` só se não subiu ou estourou o prazo.
pub fn run(dir: &Path, program: &str, args: &[&str], timeout: Duration) -> Option<(bool, String)> {
    run_with_stdin(dir, program, args, None, timeout)
}

fn run_with_stdin(dir: &Path, program: &str, args: &[&str], input: Option<&str>, timeout: Duration) -> Option<(bool, String)> {
    let mut child = Command::new(program)
        .args(args)
        .current_dir(dir)
        .stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    if let (Some(text), Some(mut stdin)) = (input, child.stdin.take()) {
        let text = text.to_string();
        std::thread::spawn(move || {
            let _ = std::io::Write::write_all(&mut stdin, text.as_bytes());
        });
    }
    let mut out = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = out.read_to_end(&mut bytes);
        String::from_utf8_lossy(&bytes).into_owned()
    });
    let start = Instant::now();
    loop {
        match child.try_wait().ok()? {
            Some(status) => return Some((status.success(), reader.join().unwrap_or_default())),
            None if start.elapsed() > timeout => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
            None => std::thread::sleep(Duration::from_millis(20)),
        }
    }
}
