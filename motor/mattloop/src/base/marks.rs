//! Marcas do tracker local do Matt: `docs/specs/<demanda>/`.
use std::fs;
use std::path::{Path, PathBuf};

/// Onde o tracker local do harness guarda spec e tickets: `docs/specs/<demanda>/`.
pub const SPECS_DIR: &str = "docs/specs";

/// O nome de pasta de uma demanda do contrato: `NNN-slug` (3 dígitos, hífen, slug não vazio).
pub fn is_demand_name(name: &str) -> bool {
    let b = name.as_bytes();
    b.len() > 4 && b[..3].iter().all(u8::is_ascii_digit) && b[3] == b'-'
}

pub const CLOSED: [&str; 4] = ["resolved", "done", "closed", "wontfix"];

#[derive(PartialEq, Clone, Copy, Debug)]
pub enum TicketStatus {
    Open,
    Closed,
}

impl TicketStatus {
    /// Ticket sem linha `Status:` conta como aberto.
    pub fn from_text(text: &str) -> Self {
        match parse_status(text) {
            Some(s) if CLOSED.contains(&s.as_str()) => TicketStatus::Closed,
            _ => TicketStatus::Open,
        }
    }
}

pub struct Demand {
    pub slug: String,
    pub has_spec: bool,
    pub tickets: Vec<TicketStatus>,
}

impl Demand {
    pub fn has_tickets(&self) -> bool {
        !self.tickets.is_empty()
    }

    pub fn has_open(&self) -> bool {
        self.tickets.iter().any(|s| *s == TicketStatus::Open)
    }
}

/// Primeira linha `Status:` antes de `## Comments`, tolerando `*` e `_`.
pub fn parse_status(text: &str) -> Option<String> {
    for line in text.lines() {
        if line.trim_start().starts_with("## Comments") {
            return None;
        }
        let t = line.trim().trim_matches(|c| c == '*' || c == '_').trim();
        if let Some(rest) = t.strip_prefix("Status:") {
            let v = rest.trim().trim_matches(|c| c == '*' || c == '_').trim();
            return Some(v.to_lowercase());
        }
    }
    None
}

/// Sobe a partir de `cwd` até achar a raiz com o tracker configurado.
/// Num worktree ligado sem `docs/specs/` (a spec ainda não commitada fica no principal), a raiz é a do worktree principal.
pub fn find_root(cwd: &Path) -> Option<PathBuf> {
    let found = cwd.ancestors().find(|d| d.join("docs/agents/issue-tracker.md").is_file())?;
    if !found.join(SPECS_DIR).is_dir() {
        if let Some(main) = crate::base::git::main_worktree(found).filter(|m| m.join("docs/agents/issue-tracker.md").is_file()) {
            return Some(main);
        }
    }
    Some(found.to_path_buf())
}

/// A raiz do repositório Git de `cwd`, subindo pelo caminho (sem resolver links, como o resto das raízes).
pub fn git_root(cwd: &Path) -> Option<PathBuf> {
    cwd.ancestors().find(|d| d.join(".git").exists()).map(Path::to_path_buf)
}

/// A raiz onde o estado do ciclo mora: a do tracker, ou, sem tracker, a raiz do repositório Git (o portão das camadas
/// precisa de onde guardar o estado mesmo antes de o `/fc:flow` gravar o tracker). Fora de um repositório, `None`.
pub fn state_root(cwd: &Path) -> Option<PathBuf> {
    find_root(cwd).or_else(|| git_root(cwd))
}

/// O contrato do tracker: o arquivo que as skills do Matt leem e que o `/fc:flow` grava.
pub const TRACKER_FILE: &str = "docs/agents/issue-tracker.md";

/// O lugar que o `docs/agents/issue-tracker.md` declara para as demandas, lido pela estrutura: a linha do modelo do Matt
/// ("One feature per directory: `<pasta>/<slug>/`") ou a que o `/fc:flow` grava ("Specs em `<pasta>/<slug>/`"). Texto solto que
/// só cita `docs/specs` não é declaração.
fn declared_dir(text: &str) -> Option<String> {
    text.lines().find_map(|l| {
        let l = l.trim().trim_start_matches(['-', '*', ' ']).trim_start_matches("**");
        let lower = l.to_lowercase();
        let declares = ["one feature per directory", "specs em ", "specs in "].iter().any(|p| lower.starts_with(p));
        let path = l.split('`').nth(1)?;
        declares.then(|| path.trim_start_matches("./").to_string())
    })
}

/// O `docs/agents/issue-tracker.md` do projeto declara `docs/specs/`? Sem o arquivo, devolve `true` (nada declarado, nada divergente);
/// com o arquivo e sem a linha estrutural de declaração, ou com outro lugar, devolve `false`.
pub fn declares_specs(root: &Path) -> bool {
    fs::read_to_string(root.join(TRACKER_FILE)).map_or(true, |t| declared_dir(&t).is_some_and(|d| d == SPECS_DIR || d.starts_with("docs/specs/")))
}

/// Grupos de pastas `docs/specs/NNN-*` que repetem o mesmo NNN (cada grupo com os nomes das pastas), em ordem.
pub fn duplicate_numbers(root: &Path) -> Vec<Vec<String>> {
    let mut by: std::collections::BTreeMap<String, Vec<String>> = Default::default();
    let Ok(rd) = fs::read_dir(root.join(SPECS_DIR)) else { return vec![] };
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if e.path().is_dir() && is_demand_name(&name) {
            by.entry(name[..3].to_string()).or_default().push(name);
        }
    }
    by.into_values().filter(|v| v.len() > 1).map(|mut v| { v.sort(); v }).collect()
}

pub fn demands(root: &Path) -> Vec<Demand> {
    let mut out = vec![];
    let Ok(rd) = fs::read_dir(root.join(SPECS_DIR)) else { return out };
    for e in rd.flatten() {
        let p = e.path();
        // só conta a pasta `NNN-slug` que tenha `spec.md`: o contrato, não qualquer subpasta
        if !p.is_dir() || !is_demand_name(&e.file_name().to_string_lossy()) || !p.join("spec.md").is_file() {
            continue;
        }
        let mut tickets = vec![];
        if let Ok(rd) = fs::read_dir(p.join("issues")) {
            for t in rd.flatten() {
                let tp = t.path();
                if tp.extension().is_some_and(|x| x == "md") {
                    let status = fs::read_to_string(&tp).map_or(TicketStatus::Open, |s| TicketStatus::from_text(&s));
                    tickets.push(status);
                }
            }
        }
        out.push(Demand {
            slug: e.file_name().to_string_lossy().to_string(),
            has_spec: true,
            tickets,
        });
    }
    out.sort_by(|a, b| a.slug.cmp(&b.slug));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn p1_only_nnn_dirs_with_spec_are_demands() {
        let d = std::env::temp_dir().join(format!("marks-p1-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        let specs = d.join(SPECS_DIR);
        for (dir, file) in [("001-cats", "spec.md"), ("002-sem-spec", "notes.md"), ("cats-api", "spec.md"), ("01-curto", "spec.md"), ("0001-longo", "spec.md"), ("003-", "spec.md")] {
            fs::create_dir_all(specs.join(dir)).unwrap();
            fs::write(specs.join(dir).join(file), "x").unwrap();
        }
        let slugs: Vec<String> = demands(&d).into_iter().map(|x| x.slug).collect();
        assert_eq!(slugs, ["001-cats"]);
    }

    #[test]
    fn status_forms() {
        assert_eq!(parse_status("**Status:** Ready-For-Agent"), Some("ready-for-agent".into()));
        assert_eq!(parse_status("_Status: done_"), Some("done".into()));
        assert_eq!(parse_status("# t\n## Comments\nStatus: done"), None);
    }
}
