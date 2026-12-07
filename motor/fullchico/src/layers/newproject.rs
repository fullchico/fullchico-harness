//! Projeto novo (nenhum código versionado): o setup já faz a preparação que não exige decisão — o setup do Matt com as
//! respostas padrão dele (tracker local, rótulos padrão, domínio de contexto único), só com a pasta `docs/specs/` — e
//! adia o scan e o registry para depois da 1ª entrega. O primeiro passo do dono passa a ser o pedido.
use crate::base::{bridge, git};
use crate::cycle::delivery;
use serde_json::json;
use std::path::Path;

/// Texto gravado no scan e no registry adiados (o fechamento sugere rodá-los).
pub const DEFERRED: &str = "projeto novo: sugerido após a 1ª entrega, quando já houver stack";

/// Projeto novo: nada versionado além da configuração e do contrato (o que o setup e as camadas escrevem), e a
/// preparação ainda não feita.
pub(crate) fn is_new(root: &Path) -> bool {
    !root.join("docs/agents/issue-tracker.md").exists()
        && !crate::base::flow::any_layer_done(root)
        && !git::files(root).iter().any(|f| !git::is_layer_path(f) && delivery::is_code(f))
}

/// O scan ou o registry deste projeto foi adiado pelo projeto novo (e ainda não rodou de verdade)?
pub fn deferred(root: &Path, layer: &str) -> bool {
    crate::layers::contract::path(root, &format!("{layer}.json"))
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .is_some_and(|v| v["deferred"].is_string())
}

fn read_template(dir: &Path, name: &str) -> Result<String, String> {
    std::fs::read_to_string(dir.join(name)).map_err(|_| format!("modelo {name} do setup do Matt não encontrado"))
}

/// Prepara o projeto novo; `file` é onde vai o bloco `## Agent skills` (`CLAUDE.md` ou `AGENTS.md`, escolha do dono).
/// Devolve as linhas do que fez.
pub(crate) fn prepare(root: &Path, file: &str) -> Result<Vec<String>, String> {
    let setup = bridge::skill_path(root, "setup-matt-pocock-skills")
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .ok_or("o setup do Matt (mattpocock-skills) não está instalado")?;
    let agents = root.join("docs/agents");
    std::fs::create_dir_all(&agents).map_err(|e| e.to_string())?;
    let mut done = vec![];

    let tracker = read_template(&setup, "issue-tracker-local.md")?.replace(".scratch/", "docs/specs/");
    let tracker = format!(
        "{}\n## Contrato do FullChico Harness\n\n- Cada demanda é uma pasta `docs/specs/NNN-slug/` com NNN de 3 dígitos; a próxima é o maior NNN existente + 1; só é demanda a pasta que tem `spec.md`.\n- A demanda nasce local e vai ao GitHub só pelo PR (spec e tickets na mesma branch da entrega), sem espelho em GitHub Issues.\n",
        tracker.trim_end()
    );
    std::fs::write(agents.join("issue-tracker.md"), tracker).map_err(|e| e.to_string())?;
    std::fs::write(agents.join("domain.md"), read_template(&setup, "domain.md")?).map_err(|e| e.to_string())?;
    done.push("docs/agents/issue-tracker.md (demandas em docs/specs/) e docs/agents/domain.md (contexto único)".to_string());
    let triage = bridge::skill_path(root, "triage").is_some();
    if triage {
        std::fs::write(agents.join("triage-labels.md"), read_template(&setup, "triage-labels.md")?).map_err(|e| e.to_string())?;
        done.push("docs/agents/triage-labels.md (rótulos padrão)".to_string());
    }

    let mut block = String::from("## Agent skills\n\n### Issue tracker\n\nLocal markdown em `docs/specs/NNN-slug/`. See `docs/agents/issue-tracker.md`.\n\n");
    if triage {
        block.push_str("### Triage labels\n\nOs cinco rótulos padrão. See `docs/agents/triage-labels.md`.\n\n");
    }
    block.push_str("### Domain docs\n\nSingle-context: um `GLOSSARY.md` e `docs/adr/` na raiz. See `docs/agents/domain.md`.\n");
    let path = root.join(file);
    let current = std::fs::read_to_string(&path).unwrap_or_default();
    if !current.lines().any(|l| l.trim() == "## Agent skills") {
        let name = root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let head = if current.trim().is_empty() { format!("# {name}\n") } else { current.trim_end().to_string() };
        std::fs::write(&path, format!("{head}\n\n{block}")).map_err(|e| e.to_string())?;
        done.push(format!("{file} com o bloco `## Agent skills`"));
    }

    // a preparação vale sobre o commit que leva os arquivos dela
    if let Some(sha) = git::commit_layer(root, "projeto novo")? {
        done.push(format!("commit {}", &sha[..sha.len().min(7)]));
    }
    let head = git::head(root);
    let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let flow = json!({"version": 1, "head": head, "generated_at": at, "new_project": true,
        "decisions": [{"id": "setup", "answer": "yes", "applied": ["docs/agents/", file]}], "demands": []});
    let deferred = json!({"version": 1, "head": head, "generated_at": at, "deferred": DEFERRED, "decisions": [], "demands": []});
    for (name, doc) in [("flow.json", &flow), ("scan.json", &deferred), ("registry.json", &deferred)] {
        let p = crate::layers::contract::path(root, name).ok_or("fora de um repositório Git")?;
        crate::base::json::write_atomic(&p, doc).map_err(|e| e.to_string())?;
    }
    done.push("scan e registry adiados para depois da 1ª entrega".to_string());
    Ok(done)
}
