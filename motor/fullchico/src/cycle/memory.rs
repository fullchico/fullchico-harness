//! `fullchico memory none "<motivo>"` (a retro não achou nada novo), `backup` (cópia de segurança da memória) e
//! `dream-done` (a consolidação terminou: zera o contador).
use super::session::{self, Pick};
use super::stage::{self, Stage};
use crate::base::{git, marks, memory, state};
use std::fs;
use std::path::Path;

/// Quantas cópias de segurança ficam.
const KEEP_BACKUPS: usize = 3;

/// A demanda em fechamento da sessão (ou a única em fechamento).
fn closing_slug(root: &Path, session: Option<&str>) -> Option<String> {
    let st = state::load(root);
    if let Pick::Chosen(d) = session::pick(root, session) {
        return (session::stage_of(root, &st, &d) == Stage::Closing).then_some(d.slug);
    }
    let mut closing: Vec<String> =
        marks::demands(root).into_iter().filter(|d| d.has_spec && session::stage_of(root, &st, d) == Stage::Closing).map(|d| d.slug).collect();
    (closing.len() == 1).then(|| closing.remove(0))
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for e in fs::read_dir(from)? {
        let e = e?;
        let target = to.join(e.file_name());
        if e.file_type()?.is_dir() {
            copy_dir(&e.path(), &target)?;
        } else {
            fs::copy(e.path(), target)?;
        }
    }
    Ok(())
}

/// Copia o diretório de memória para `<git-common-dir>/fullchico/memory-backup/<timestamp>/`, mantém as últimas 3 e devolve o caminho.
fn backup(root: &Path) -> Result<std::path::PathBuf, String> {
    let src = memory::dir(root);
    if !src.is_dir() {
        return Err(format!("não há memória do projeto em {}", src.display()));
    }
    let base = git::common_dir(root).ok_or("o projeto não é um repositório Git")?.join("fullchico/memory-backup");
    let mut stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
    while base.join(format!("{stamp:020}")).exists() {
        stamp += 1;
    }
    let dest = base.join(format!("{stamp:020}"));
    copy_dir(&src, &dest).map_err(|e| format!("não consegui copiar a memória: {e}"))?;
    let mut all: Vec<_> = fs::read_dir(&base).map_err(|e| e.to_string())?.flatten().map(|e| e.path()).collect();
    all.sort();
    for old in all.iter().take(all.len().saturating_sub(KEEP_BACKUPS)) {
        let _ = fs::remove_dir_all(old);
    }
    Ok(dest)
}

pub fn run(args: &[String]) -> i32 {
    let session = args.iter().position(|a| a == "--session").and_then(|i| args.get(i + 1)).map(String::as_str);
    let reason: Vec<&str> = args.iter().skip(1).map(String::as_str).filter(|a| *a != "--session" && Some(*a) != session).collect();
    let sub = args.first().map(String::as_str);
    if !matches!(sub, Some("backup" | "dream-done")) && (sub != Some("none") || reason.join(" ").trim().is_empty()) {
        eprintln!("uso: fullchico memory none \"<motivo>\" | backup | dream-done");
        return 2;
    }
    let cwd = std::env::current_dir().unwrap_or_default();
    let Some(root) = marks::find_root(&cwd) else {
        eprintln!("não achei o projeto (docs/agents/issue-tracker.md)");
        return 1;
    };
    match sub {
        Some("backup") => {
            return match backup(&root) {
                Ok(p) => {
                    println!("{}", p.display());
                    0
                }
                Err(e) => {
                    eprintln!("{e}");
                    1
                }
            }
        }
        Some("dream-done") => {
            state::dream_done(&root, &memory::today());
            if let Some(slug) = closing_slug(&root, session) {
                state::follow(&root, &slug, stage::DREAMS);
            }
            println!("memória: dream feito; contador zerado.");
            return 0;
        }
        _ => {}
    }
    match closing_slug(&root, session) {
        Some(slug) => {
            state::follow(&root, &slug, stage::MEMORY);
            println!("memória: nada novo a guardar na demanda {slug} ({}); passo memory cumprido.", reason.join(" "));
            0
        }
        None => {
            eprintln!("nenhuma demanda (única) no fechamento; o passo memory só vale lá");
            1
        }
    }
}
