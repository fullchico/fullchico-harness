//! Atualizações das dependências (Matt, ponytail, headroom): instalado x marketplace local já baixado. Sem rede.
use crate::base::json::{home, read_json};
use crate::base::finding::{Finding, Level};
use crate::base::bridge;
use serde_json::Value;
use std::path::Path;
use std::time::SystemTime;

const DEPS: [&str; 3] = ["mattpocock-skills", "ponytail", "headroom"];
const STALE_DAYS: u64 = 7;

/// A instalação que vale para este projeto: a do projeto, senão a do usuário, senão a mais recente.
fn pick<'a>(installs: &'a [Value], project: &Path) -> Option<&'a Value> {
    let here = |i: &&Value| i["scope"] == "project" && i["projectPath"].as_str().is_some_and(|p| Path::new(p) == project);
    installs
        .iter()
        .find(here)
        .or_else(|| installs.iter().find(|i| i["scope"] == "user"))
        .or_else(|| installs.iter().max_by_key(|i| i["lastUpdated"].as_str().unwrap_or("").to_string()))
}

/// Versão (ou sha) que o marketplace local oferece para `name`, e se é sha.
fn offered(market_dir: &Path, entry: &Value) -> Option<(String, bool)> {
    if let Some(v) = entry["version"].as_str().filter(|v| !v.is_empty()) {
        return Some((v.to_string(), false));
    }
    match &entry["source"] {
        Value::String(rel) => {
            let plugin = read_json(&market_dir.join(rel).join(".claude-plugin/plugin.json"));
            plugin["version"].as_str().filter(|v| !v.is_empty()).map(|v| (v.to_string(), false))
        }
        src => src["sha"].as_str().filter(|v| !v.is_empty()).map(|v| (v.to_string(), true)),
    }
}

fn short(sha: &str) -> &str {
    sha.get(..7).unwrap_or(sha)
}

pub fn collect(project: &Path) -> Vec<Finding> {
    let installed = read_json(&bridge::plugins_file().unwrap_or_default());
    let root = home().join(".claude/plugins/marketplaces");
    let project = project.canonicalize().unwrap_or_else(|_| project.to_path_buf());
    let mut out = vec![];
    let mut markets: Vec<String> = vec![];
    for dep in DEPS {
        let prefix = format!("{dep}@");
        let Some((key, installs)) = installed["plugins"].as_object().and_then(|m| m.iter().find(|(k, _)| k.starts_with(&prefix))) else { continue };
        let Some(install) = installs.as_array().and_then(|a| pick(a, &project)) else { continue };
        let market = key.split_once('@').map_or("", |(_, m)| m).to_string();
        let mdir = root.join(&market);
        let mj = read_json(&mdir.join(".claude-plugin/marketplace.json"));
        let Some(entry) = mj["plugins"].as_array().and_then(|a| a.iter().find(|p| p["name"] == dep)) else { continue };
        let Some((new, is_sha)) = offered(&mdir, entry) else { continue };
        let (old, same) = if is_sha {
            let sha = install["gitCommitSha"].as_str().unwrap_or("");
            (short(sha).to_string(), !sha.is_empty() && sha == new)
        } else {
            let v = install["version"].as_str().unwrap_or("");
            (v.to_string(), v == new)
        };
        let new_shown = if is_sha { short(&new).to_string() } else { new };
        if !markets.contains(&market) {
            markets.push(market.clone());
        }
        out.push(if same {
            Finding::new(&format!("machine.update-{dep}"), Level::Recommended, true, &format!("{dep} em dia ({old})"), "", "")
        } else {
            Finding::new(&format!("machine.update-{dep}"), Level::Recommended, false,
                &format!("{dep}: atualização disponível: {old} → {new_shown}"),
                &format!("instalado {old}; o marketplace local `{market}` já tem {new_shown}"),
                &format!("claude plugin update {key}"))
        });
    }
    for m in markets {
        let file = root.join(&m).join(".claude-plugin/marketplace.json");
        let Some(age) = std::fs::metadata(&file).and_then(|md| md.modified()).ok().and_then(|t| SystemTime::now().duration_since(t).ok()) else { continue };
        let days = age.as_secs() / 86_400;
        let stale = days > STALE_DAYS;
        out.push(Finding::new(&format!("machine.marketplace-{m}"), Level::Info, !stale,
            &format!("marketplace {m} atualizado há {days} dias"),
            &format!("o marketplace local `{m}` tem {days} dias; pode haver versões novas que o doctor não vê"),
            &format!("Rode `claude plugin marketplace update {m}`.")));
    }
    out
}
