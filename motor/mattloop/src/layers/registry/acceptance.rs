//! O aceite do dono: `mattloop registry --save` acumula decisões em `<git-common-dir>/mattloop/registry.json`;
//! o `apply` e o `loop add` só materializam o item com decisão `yes` para o id dele **e** cujo conteúdo atual
//! tem o mesmo hash (sha256 do JSON canônico, chaves ordenadas) do conteúdo que o dono aceitou. O hash garante a
//! integridade do mapa depois do aceite, não a autoria: o "yes" do dono vem do prompt de permissão (`permissions.ask`).
use super::Report;
use crate::base::json::write_atomic;
use crate::layers::contract;
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io::Read;
use std::path::Path;

const FILE: &str = "registry.json";
const KINDS: [&str; 5] = ["agents", "hooks", "guardrails", "mcp", "loop"];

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

/// JSON com as chaves de todos os objetos em ordem (o `serde_json` aqui preserva a ordem de inserção).
fn canonical(v: &Value) -> Value {
    match v {
        Value::Object(m) => {
            let mut keys: Vec<&String> = m.keys().collect();
            keys.sort();
            Value::Object(keys.into_iter().map(|k| (k.clone(), canonical(&m[k]))).collect::<Map<_, _>>())
        }
        Value::Array(a) => Value::Array(a.iter().map(canonical).collect()),
        other => other.clone(),
    }
}

/// sha256 (hex) do JSON canônico.
pub fn hash(content: &Value) -> String {
    let text = canonical(content).to_string();
    Sha256::digest(text.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

/// O conteúdo do item `id` como está no mapa: o objeto de `agents`/`hooks`/`mcp`, a regra de `guardrails.<lista>:<regra>`
/// ou o passo de `loop`. `Null` se o item não está no mapa.
pub fn content_of(map: &Value, id: &str) -> Value {
    let Some((kind, rest)) = id.split_once('.') else { return Value::Null };
    match kind {
        "guardrails" => match rest.split_once(':') {
            Some((list, rule)) if map["guardrails"][list].as_array().is_some_and(|l| l.iter().any(|r| r == rule)) => json!(rule),
            _ => Value::Null,
        },
        "loop" => map["loop"].as_array().into_iter().flatten().find(|s| s["id"] == rest).cloned().unwrap_or(Value::Null),
        _ => map[kind][rest].clone(),
    }
}

pub fn load(root: &Path) -> Accepted {
    let doc: Value = contract::path(root, FILE).and_then(|p| std::fs::read_to_string(p).ok()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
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
    pub fn gate<T>(&self, items: Vec<T>, id: impl Fn(&T) -> String, applied: impl Fn(&T) -> bool, map: &Value) -> Gate<T> {
        let mut gate = Gate { kept: vec![], held: vec![], report: Report::new() };
        for item in items {
            let key = id(&item);
            match self.check(&key, &content_of(map, &key)).warning(&key) {
                None => gate.kept.push(item),
                Some(why) => {
                    gate.report.push(Ok(why));
                    if applied(&item) {
                        gate.held.push(key);
                    }
                }
            }
        }
        gate
    }
}

/// O resultado do `gate`.
pub struct Gate<T> {
    pub kept: Vec<T>,
    /// Ids já aplicados antes que não passaram: o artefato e o registro de dono continuam como estão.
    pub held: Vec<String>,
    pub report: Report,
}

/// `categoria.nome` com categoria conhecida; `guardrails` exige `<lista>:<regra>`.
fn valid_id(id: &str) -> bool {
    let Some((kind, rest)) = id.split_once('.') else { return false };
    if !KINDS.contains(&kind) || rest.is_empty() || rest != rest.trim() {
        return false;
    }
    if kind == "guardrails" {
        return rest.split_once(':').is_some_and(|(list, rule)| !list.is_empty() && !rule.is_empty());
    }
    true
}

fn validate(input: &Value) -> Result<Vec<Value>, String> {
    let decisions = input["decisions"].as_array().ok_or("`decisions` deve ser uma lista")?;
    for d in decisions {
        let id = d["id"].as_str().ok_or("decisão sem `id` em texto")?;
        if !valid_id(id) {
            return Err(format!("id fora do formato: {id} (use agents.<x>, hooks.<x>, guardrails.<lista>:<regra>, mcp.<x> ou loop.<x>)"));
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

/// `mattloop registry --save` (JSON no stdin); devolve o código de saída.
pub fn run(root: &Path, args: &[String]) -> i32 {
    if !args.iter().any(|a| a == "--save") {
        eprintln!("uso: mattloop registry --save  (stdin: {{\"decisions\":[{{\"id\":\"agents.x\",\"answer\":\"yes\",\"content\":{{...}}}}]}})");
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
    let Some(path) = contract::path(root, FILE) else {
        eprintln!("fora de um repositório Git");
        return 2;
    };
    let old: Value = std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let doc = json!({"version": 1, "head": crate::base::git::head(root), "generated_at": at, "decisions": merge(&old, new)});
    if let Err(e) = write_atomic(&path, &doc) {
        eprintln!("{e}");
        return 2;
    }
    println!("registro gravado em {}", path.display());
    0
}
