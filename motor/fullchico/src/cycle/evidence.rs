//! A evidência dos passos: `docs/specs/<demanda>/review-standards.md`, `review-spec.md` e `<passo>.md` de cada passo do loop. Quem escreve é um subagente
//! (a sessão principal é barrada); cada arquivo traz `Commit: <sha>` e só vale sobre a ponta atual da branch de integração.
use super::{delivery, stage};
use crate::base::{git, marks};
use std::path::Path;

/// O passo embutido da entrega: os dois revisores independentes, um por eixo do `code-review` do Matt
/// (um subagente não abre outro, então cada eixo roda no seu próprio subagente), com o título de cada eixo.
pub const REVIEWS: [(&str, &str); 2] = [("review-standards", "## Standards"), ("review-spec", "## Spec")];

/// O arquivo de evidência é de um dos dois revisores?
pub fn is_review(id: &str) -> bool {
    REVIEWS.iter().any(|(r, _)| *r == id)
}

/// Os nomes (sem `.md`) dos arquivos de evidência do projeto: `review` e o `id` de cada passo do loop.
pub fn ids(root: &Path) -> Vec<String> {
    let mut out: Vec<String> = REVIEWS.iter().map(|(r, _)| r.to_string()).collect();
    for s in stage::steps(root) {
        if !out.contains(&s.id) {
            out.push(s.id);
        }
    }
    out
}

/// O agente que deve escrever `<id>.md` quando `agent_type` (o do subagente que escreve, se há) não é ele: o `run.agent` do passo.
/// Os revisores embutidos e o passo de skill aceitam qualquer subagente; `X` e `<plugin>:X` valem como o agente `X`.
pub fn wrong_agent(root: &Path, id: &str, agent_type: Option<&str>) -> Option<String> {
    if is_review(id) {
        return None;
    }
    let agent = stage::steps(root).into_iter().find(|s| s.id == id)?.agent?;
    (agent_type.and_then(|t| t.rsplit(':').next()) != Some(agent.as_str())).then_some(agent)
}

/// O valor da primeira linha `<key>:` (sem `*`, `_` e crases em volta).
fn field(text: &str, key: &str) -> Option<String> {
    text.lines().find_map(|l| {
        let t = l.trim().trim_matches(['*', '_', '`']).trim();
        let rest = t.strip_prefix(key)?.strip_prefix(':')?;
        Some(rest.trim().trim_matches(['*', '_', '`']).trim().to_string())
    })
}

/// O `Commit:` do arquivo vale sobre o código final de alguma branch de integração: é ancestral da ponta e, entre ele e
/// a ponta, nenhum arquivo de código mudou (commitar a própria evidência ou outros docs não a derruba; código novo, sim).
fn commit_is_tip(root: &Path, slug: &str, sha: &str) -> bool {
    let sha = sha.split_whitespace().next().unwrap_or("").to_lowercase();
    if sha.len() < 7 || !sha.chars().all(|c| c.is_ascii_hexdigit()) {
        return false;
    }
    delivery::integration_branches(root, slug).iter().any(|(_, tip)| {
        tip.starts_with(&sha)
            || (git::is_ancestor(root, &sha, tip) && !git::diff_files(root, &sha, tip).iter().any(|f| delivery::is_code(f)))
    })
}

/// O que falta no arquivo de evidência `<id>.md` da demanda (vazio = vale).
/// O gate de início julga a spec: guarda a impressão da spec.md vista junto com cada versão da evidência (no diretório Git
/// comum) e diz se a spec mudou desde então. Evidência nova (outro texto) é um novo julgamento e regrava a impressão.
fn spec_changed_since(root: &Path, slug: &str, id: &str, evidence: &str) -> bool {
    let Some(file) = git::common_dir(root).map(|d| d.join("fullchico").join("spec-gate.json")) else { return false };
    let spec = std::fs::read(root.join(marks::SPECS_DIR).join(slug).join("spec.md")).unwrap_or_default();
    let (ev, sp) = (super::outcome::print_of(evidence.as_bytes()), super::outcome::print_of(&spec));
    let mut doc = crate::base::json::read_json(&file);
    if !doc.is_object() {
        doc = serde_json::json!({});
    }
    let key = format!("{slug}/{id}");
    if doc[&key]["evidence"].as_str() != Some(ev.as_str()) {
        doc[&key] = serde_json::json!({"evidence": ev, "spec": sp});
        let _ = std::fs::create_dir_all(file.parent().unwrap());
        let _ = crate::base::json::write_atomic(&file, &doc);
        return false;
    }
    doc[&key]["spec"].as_str() != Some(sp.as_str())
}

pub fn gaps(root: &Path, slug: &str, id: &str) -> Vec<String> {
    let file = format!("{id}.md");
    let text = std::fs::read_to_string(root.join(marks::SPECS_DIR).join(slug).join(&file)).unwrap_or_default();
    if text.trim().is_empty() {
        let agent = stage::steps(root).into_iter().find(|s| s.id == id).and_then(|s| s.agent);
        return vec![match agent {
            Some(a) => format!("{file} ausente: lance o agente `{a}` (Agent com subagent_type `{a}`)"),
            None => format!("{file} ausente ou vazio (a evidência vem de um subagente)"),
        }];
    }
    let mut gaps = vec![];
    // o gate de início julga a spec, não o código: a ponta da branch andar depois não o invalida
    let of_spec = stage::steps(root).iter().any(|s| s.id == id && s.stage == stage::Stage::Tickets);
    match field(&text, "Commit") {
        None => gaps.push(format!("{file} sem a linha `Commit: <sha>`")),
        Some(sha) if !of_spec && !commit_is_tip(root, slug, &sha) && !delivery::integration_branches(root, slug).is_empty() => {
            gaps.push(format!("{file} é de um commit antigo (não é a ponta da branch de integração); refaça"));
        }
        Some(_) => {}
    }
    if of_spec && spec_changed_since(root, slug, id, &text) {
        gaps.push(format!("{file}: a spec.md mudou depois do passo; rode o passo de novo sobre a spec atual"));
    }
    let blocking = stage::steps(root).iter().any(|s| s.id == id && s.blocks);
    if is_review(id) || blocking {
        let (who, redo) = if is_review(id) { ("o revisor", "refaça a revisão") } else { ("o passo", "refaça o passo") };
        let verdicts: Vec<&str> = text.lines().map(str::trim).filter(|l| *l == "VERDICT: ok" || *l == "VERDICT: findings").collect();
        if verdicts.contains(&"VERDICT: findings") {
            gaps.push(format!("{file}: {who} achou problemas (VERDICT: findings); corrija e {redo}"));
        } else if !verdicts.contains(&"VERDICT: ok") {
            gaps.push(format!("{file} sem a linha `VERDICT: ok`"));
        }
    }
    if let Some((_, heading)) = REVIEWS.iter().find(|(r, _)| *r == id) {
        if !text.lines().any(|l| l.trim() == *heading) {
            gaps.push(format!("{file} sem a seção `{heading}` do code-review do Matt (este revisor roda só esse eixo)"));
        }
        // a suíte roda o revisor de Spec: é ele que confere se o pedido está provado
        if id == "review-spec" && !text.lines().any(|l| l.trim().starts_with("TESTS: pass")) {
            gaps.push(format!("{file} sem a linha `TESTS: pass`"));
        }
    }
    gaps
}
