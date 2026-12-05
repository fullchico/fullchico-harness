//! Como mostrar um caminho ao usuário.
use std::path::Path;

/// Caminho para o texto: relativo à pasta do projeto se estiver dentro dela, `~/...` se estiver no HOME, senão absoluto.
pub(crate) fn shown(project: &Path, path: &Path) -> String {
    let canon = project.canonicalize().ok();
    let rel = path.strip_prefix(project).ok().or_else(|| canon.as_deref().and_then(|c| path.strip_prefix(c).ok()));
    if let Some(r) = rel {
        return r.display().to_string();
    }
    match path.strip_prefix(super::json::home()) {
        Ok(r) => format!("~/{}", r.display()),
        Err(_) => path.display().to_string(),
    }
}
