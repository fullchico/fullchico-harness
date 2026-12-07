//! A entrega: provada pela spec (tickets fechados e citados em commits de código da branch `NNN-slug`), sem demanda em fracasso e sem exposição em `docs/`.
use super::exposure;
use crate::base::{git, marks};
use std::path::Path;

/// Arquivos que não contam como código da entrega.
pub(crate) fn is_code(path: &str) -> bool {
    !(path.starts_with("docs/") || path.starts_with(".claude/") || super::guard::is_agent_tool_config(path) || path.starts_with(".git/") || path == "CLAUDE.md" || path == "GLOSSARY.md" || path == "skills-lock.json")
}

/// O que falta numa branch para provar a entrega (vazio = provada): commits próprios, código, ticket citado.
fn branch_gaps(root: &Path, base: &str, branch: &str, tip: &str, slug: &str, stems: &[String]) -> Vec<String> {
    let merged = git::is_ancestor(root, tip, base);
    let fork = if merged { git::branch_origin(root, branch) } else { git::merge_base(root, base, tip) };
    let Some(fork) = fork.filter(|f| git::count_between(root, f, tip) > 0) else {
        return vec![format!("a branch {branch} não tem commits próprios (além de {base})")];
    };
    let mut gaps = vec![];
    if !git::diff_files(root, &fork, tip).iter().any(|f| is_code(f)) {
        gaps.push(format!("a branch {branch} está sem código: o diff contra {base} só toca docs/, .claude/, CLAUDE.md ou GLOSSARY.md"));
    }
    let (msgs, files) = git::messages_and_files(root, &fork, tip);
    for stem in stems {
        let file = format!("{}/{slug}/issues/{stem}.md", marks::SPECS_DIR);
        if !msgs.contains(stem.as_str()) && !files.contains(&file) {
            gaps.push(format!("ticket {stem} não citado em nenhum commit de {branch}"));
        }
    }
    gaps
}

/// As branches locais de integração da demanda (nome -> ponta): `NNN-slug` no nome, `worktree-agent-*` não conta.
pub fn integration_branches(root: &Path, slug: &str) -> Vec<(String, String)> {
    git::branch_tips(root).into_iter().filter(|(n, _)| n.contains(slug) && !n.starts_with("worktree-agent-")).collect()
}

/// O que falta para a entrega da demanda estar provada pela spec e pela branch de integração (vazio = provada).
/// Nenhum comando externo (gh, rede) decide: só o `git` local e os arquivos da spec.
pub fn missing(root: &Path, slug: &str) -> Vec<String> {
    let mut gaps = vec![];
    let mut stems = vec![];
    let issues = root.join(marks::SPECS_DIR).join(slug).join("issues");
    let mut files: Vec<_> = std::fs::read_dir(issues).map(|rd| rd.flatten().map(|e| e.path()).collect()).unwrap_or_default();
    files.sort();
    for p in files.iter().filter(|p| p.extension().is_some_and(|x| x == "md")) {
        let stem = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let closed = std::fs::read_to_string(p).is_ok_and(|t| marks::TicketStatus::from_text(&t) == marks::TicketStatus::Closed);
        if !closed {
            gaps.push(format!("ticket {stem} ainda aberto"));
        }
        stems.push(stem);
    }
    let Some(base) = git::base_ref(root) else {
        gaps.push("a base da integração (origin/HEAD, main ou master) não existe".into());
        return gaps;
    };
    let tips = integration_branches(root, slug);
    let mut candidates: Vec<_> = tips.iter().collect();
    candidates.sort();
    if candidates.is_empty() {
        gaps.push(format!("não há branch de integração com `{slug}` no nome (worktree-agent-* não conta)"));
        return gaps;
    }
    let mut best: Option<Vec<String>> = None;
    for (name, tip) in candidates {
        let g = branch_gaps(root, &base, name, tip, slug, &stems);
        if g.is_empty() {
            best = Some(vec![]);
            break;
        }
        if best.as_ref().is_none_or(|b| g.len() < b.len()) {
            best = Some(g);
        }
    }
    gaps.extend(best.unwrap_or_default());
    gaps
}

/// Por que a entrega é recusada mesmo com a prova da spec: demanda em fracasso, ou exposição em `docs/` (arquivo e tipo).
pub fn refusal(root: &Path, slug: &str) -> Option<String> {
    if let Some(reason) = crate::base::state::failure_of(root, slug) {
        return Some(format!("a demanda {slug} é considerada fracasso ({reason}); cancele com `fullchico cancel {slug}` e recomece limpo"));
    }
    let found = exposure::scan_docs(root);
    (!found.is_empty()).then(|| {
        let list = found.iter().map(|(f, k)| format!("{f} ({k})")).collect::<Vec<_>>().join(", ");
        format!("recuse a entrega: há exposição em docs/: {list}. Corrija os arquivos antes")
    })
}
