//! O aceite do dono: `fullchico registry --save` acumula decisões em `<git-common-dir>/fullchico/registry.json`;
//! o `apply` só materializa o item com decisão `yes` para o id dele **e** cujo conteúdo atual
//! tem o mesmo hash (sha256 do JSON canônico, chaves ordenadas) do conteúdo que o dono aceitou. O hash garante a
//! integridade do mapa depois do aceite.
use super::{find, Report};
use crate::base::json::write_atomic;
use crate::base::git;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};

const FILE: &str = "registry.json";

/// Fora do Git o aceite fica fora da pasta do projeto, por pasta: `~/.local/state/fullchico/<sha256 do caminho>/`.
fn path(root: &Path) -> Option<PathBuf> {
    if let Some(d) = git::common_dir(root) {
        return Some(d.join("fullchico").join(FILE));
    }
    let home = std::env::var_os("HOME").filter(|h| !h.is_empty())?;
    let key = crate::base::json::canonical_hash(&json!(root.to_string_lossy()));
    Some(PathBuf::from(home).join(".local/state/fullchico").join(key).join(FILE))
}

/// Os ids aceitos (`yes`) do projeto, cada um com o hash do conteúdo aceito.
pub struct Accepted(HashMap<String, String>);

/// O que o aceite diz sobre o conteúdo atual de um item.
#[derive(PartialEq, Debug)]
pub enum Verdict {
    Ok,
    /// Sem `yes` para o id (nunca decidido, `no` ou outra resposta).
    NoAccept,
    /// Aceito, mas o conteúdo no mapa já não é o aceito.
    Changed,
}

/// sha256 (hex) do JSON canônico.
pub fn hash(content: &Value) -> String {
    crate::base::json::canonical_hash(content)
}

/// O conteúdo do item `id` (`categoria.nome`) como está no mapa; quem sabe a forma é o submódulo da categoria.
/// `Null` se a categoria é desconhecida ou o item não está no mapa.
pub fn content_of(map: &Value, id: &str) -> Value {
    let Some((kind, rest)) = id.split_once('.') else { return Value::Null };
    find(kind).map_or(Value::Null, |sub| sub.content_of(map, rest))
}

pub fn load(root: &Path) -> Accepted {
    let doc: Value = path(root).and_then(|p| std::fs::read_to_string(p).ok()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let yes = doc["decisions"].as_array().into_iter().flatten().filter(|d| d["answer"] == "yes");
    Accepted(yes.filter_map(|d| Some((d["id"].as_str()?.to_string(), d["hash"].as_str()?.to_string()))).collect())
}

pub fn warning(id: &str) -> String {
    format!("sem aceite do dono: {id}")
}

pub fn changed_warning(id: &str) -> String {
    format!("o mapa mudou depois do aceite: {id}")
}

impl Verdict {
    /// O relato de quem não passou; `None` para `Ok`.
    pub fn warning(&self, id: &str) -> Option<String> {
        match self {
            Verdict::Ok => None,
            Verdict::NoAccept => Some(warning(id)),
            Verdict::Changed => Some(changed_warning(id)),
        }
    }
}

impl Accepted {
    /// O conteúdo `content` do item `id` é o que o dono aceitou?
    pub fn check(&self, id: &str, content: &Value) -> Verdict {
        match self.0.get(id) {
            None => Verdict::NoAccept,
            Some(h) if *h == hash(content) => Verdict::Ok,
            Some(_) => Verdict::Changed,
        }
    }

    /// Separa os itens que podem ser materializados (aceitos, com o conteúdo do mapa igual ao aceito), os `held`
    /// (já aplicados antes mas sem aceite válido: ficam como estão, sem apagar nem atualizar) e o relato dos que não passaram.
    pub fn split<T>(&self, items: Vec<T>, id: impl Fn(&T) -> String, applied: impl Fn(&T) -> bool, map: &Value) -> Split<T> {
        let mut out = Split { kept: vec![], held: vec![], report: Report::new() };
        for item in items {
            let key = id(&item);
            match self.check(&key, &content_of(map, &key)).warning(&key) {
                None => out.kept.push(item),
                Some(why) => {
                    out.report.push(Ok(why));
                    if applied(&item) {
                        out.held.push(key);
                    }
                }
            }
        }
        out
    }
}

/// O resultado do `split`.
pub struct Split<T> {
    pub kept: Vec<T>,
    /// Ids já aplicados antes que não passaram: o artefato e o registro de dono continuam como estão.
    pub held: Vec<String>,
    pub report: Report,
}

/// `categoria.nome` com categoria conhecida; o formato do nome é do submódulo (`guardrails` exige `<lista>:<regra>`).
fn valid_id(id: &str) -> bool {
    let Some((kind, rest)) = id.split_once('.') else { return false };
    if rest.is_empty() || rest != rest.trim() {
        return false;
    }
    find(kind).is_some_and(|sub| sub.valid_id(rest))
}

fn validate(input: &Value) -> Result<Vec<Value>, String> {
    let decisions = input["decisions"].as_array().ok_or("`decisions` deve ser uma lista")?;
    for d in decisions {
        let id = d["id"].as_str().ok_or("decisão sem `id` em texto")?;
        if !valid_id(id) {
            return Err(format!("id fora do formato: {id} (use agents.<x>, hooks.<x>, guardrails.<lista>:<regra>, mcp.<x> ou skills.<x>)"));
        }
        if !d["answer"].is_string() {
            return Err(format!("decisão {id}: `answer` deve ser texto"));
        }
        if d["answer"] == "yes" && d.get("content").is_none_or(Value::is_null) {
            return Err(format!("decisão {id}: `yes` exige `content` (o JSON do item exatamente como está no mapa)"));
        }
    }
    Ok(decisions
        .iter()
        .map(|d| match d["answer"] == "yes" {
            true => json!({"id": d["id"], "answer": d["answer"], "hash": hash(&d["content"])}),
            false => json!({"id": d["id"], "answer": d["answer"]}),
        })
        .collect())
}

/// Soma as decisões novas às já gravadas; a nova de um mesmo id substitui a anterior.
fn merge(old: &Value, new: Vec<Value>) -> Vec<Value> {
    let mut all: Vec<Value> = old["decisions"].as_array().cloned().unwrap_or_default();
    for d in new {
        match all.iter_mut().find(|o| o["id"] == d["id"]) {
            Some(slot) => *slot = d,
            None => all.push(d),
        }
    }
    all
}

/// `fullchico registry --save` (JSON no stdin); devolve o código de saída.
pub fn run(root: &Path, args: &[String]) -> i32 {
    if !args.iter().any(|a| a == "--save") {
        eprintln!("uso: fullchico registry --save  (stdin: {{\"decisions\":[{{\"id\":\"agents.x\",\"answer\":\"yes\",\"content\":{{...}}}}]}})");
        return 2;
    }
    let mut text = String::new();
    let _ = std::io::stdin().read_to_string(&mut text);
    let new = match serde_json::from_str::<Value>(&text).map_err(|e| format!("JSON inválido: {e}")).and_then(|v| validate(&v)) {
        Ok(n) => n,
        Err(e) => {
            eprintln!("registro inválido: {e}");
            return 2;
        }
    };
    match save(root, new) {
        Ok(path) => {
            println!("registro gravado em {}", path.display());
            0
        }
        Err(e) => {
            eprintln!("{e}");
            2
        }
    }
}

/// Soma `decisions` (já validadas) ao aceite do projeto e grava; devolve o arquivo.
pub fn save(root: &Path, new: Vec<Value>) -> Result<PathBuf, String> {
    let path = path(root).ok_or("fora de um repositório Git")?;
    let old: Value = std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let doc = json!({"version": 1, "head": crate::base::git::head(root), "generated_at": at, "decisions": merge(&old, new)});
    write_atomic(&path, &doc)?;
    Ok(path)
}

/// Valida e normaliza uma entrada `{"decisions":[...]}` (mesmo formato do `registry --save`).
pub fn decisions(input: &Value) -> Result<Vec<Value>, String> {
    validate(input)
}
