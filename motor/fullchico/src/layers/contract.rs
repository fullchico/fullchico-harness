//! Parte comum dos comandos de pauta (`scan`, `flow`): ler o índice da análise, validar a entrada do `--save`
//! e gravar o contrato local `<git-common-dir>/fullchico/<nome>.json` de forma atômica.
use super::analysis;
use crate::base::git;
use crate::base::json::write_atomic;
use serde_json::{json, Value};
use std::io::Read;
use std::path::{Path, PathBuf};

pub struct Context {
    pub root: PathBuf,
    pub head: Option<String>,
    pub analysis: Value,
}

/// O aceite do dono: só nasce do `fullchico registry --save`.
pub const ACCEPT_FILE: &str = "registry.json";

pub fn path(root: &Path, name: &str) -> Option<PathBuf> {
    git::common_dir(root).map(|d| d.join("fullchico").join(name))
}

/// O contrato gravado, se existir, for legível e do `head` atual.
pub fn load_fresh(root: &Path, name: &str) -> Option<Value> {
    let v: Value = serde_json::from_str(&std::fs::read_to_string(path(root, name)?).ok()?).ok()?;
    (v["head"].as_str() == git::head(root).as_deref()).then_some(v)
}

/// Raiz, `head` e índice da análise; sem índice ou com `head` diferente, a mensagem e a saída 2 já foram dadas.
pub fn context(args: &[String]) -> Result<Context, i32> {
    let dir: PathBuf = args.iter().find(|a| !a.starts_with("--")).map(Into::into).unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
    let root = git::toplevel(&dir).unwrap_or(dir);
    let head = git::head(&root);
    let Some(analysis) = analysis::load(&root) else {
        eprintln!("sem análise: rode `fullchico analyze` primeiro");
        return Err(2);
    };
    if analysis["head"].as_str() != head.as_deref() {
        eprintln!("análise desatualizada: rode `fullchico analyze` de novo");
        return Err(2);
    }
    Ok(Context { root, head, analysis })
}

fn is_str(v: &Value) -> bool {
    v.is_string()
}

/// Valida o JSON de entrada contra a pauta atual; cada decisão traz `answer` em texto e as listas `lists` de textos.
fn validate(input: &Value, ids: &[&str], lists: &[&str], with_skills: bool) -> Result<(Value, Value, Value), String> {
    let decisions = input["decisions"].as_array().ok_or("`decisions` deve ser uma lista")?;
    let demands = input["demands"].as_array().ok_or("`demands` deve ser uma lista")?;
    for d in decisions {
        let id = d["id"].as_str().ok_or("decisão sem `id` em texto")?;
        if !ids.contains(&id) {
            return Err(format!("id fora da pauta atual: {id}"));
        }
        if !is_str(&d["answer"]) {
            return Err(format!("decisão {id}: `answer` deve ser texto"));
        }
        for l in lists {
            if !d[*l].as_array().is_some_and(|v| v.iter().all(is_str)) {
                return Err(format!("decisão {id}: `{l}` deve ser lista de caminhos"));
            }
        }
    }
    let missing: Vec<&str> = ids.iter().copied().filter(|id| !decisions.iter().any(|d| d["id"].as_str() == Some(id))).collect();
    if !missing.is_empty() {
        return Err(format!("faltam decisões para: {}", missing.join(", ")));
    }
    if demands.iter().any(|d| !is_str(&d["title"]) || !is_str(&d["evidence"])) {
        return Err("cada demanda precisa de `title` e `evidence` em texto".to_string());
    }
    let skills = if with_skills { validate_skills(&input["skills"])? } else { json!([]) };
    Ok((json!(decisions), json!(demands), skills))
}

/// `skills` opcional: `{"plugin": "nome@marketplace", "gap": texto, "answer": "yes|no"}` com marketplace conhecido.
fn validate_skills(v: &Value) -> Result<Value, String> {
    if v.is_null() {
        return Ok(json!([]));
    }
    let list = v.as_array().ok_or("`skills` deve ser uma lista")?;
    for s in list {
        let plugin = s["plugin"].as_str().ok_or("skill sem `plugin` em texto")?;
        let (name, market) = plugin.split_once('@').ok_or(format!("skill {plugin}: `plugin` deve ser nome@marketplace"))?;
        let ok = |t: &str| !t.is_empty() && !t.contains(['@', '/', '\\']) && !t.contains(char::is_whitespace) && t != "..";
        if !ok(name) || !ok(market) {
            return Err(format!("skill {plugin}: `plugin` deve ser nome@marketplace"));
        }
        if !marketplace_known(market) {
            return Err(format!("skill {plugin}: marketplace desconhecido: {market}"));
        }
        if !is_str(&s["gap"]) {
            return Err(format!("skill {plugin}: `gap` deve ser texto"));
        }
        if !matches!(s["answer"].as_str(), Some("yes" | "no")) {
            return Err(format!("skill {plugin}: `answer` deve ser yes ou no"));
        }
    }
    Ok(json!(list))
}

fn marketplace_known(m: &str) -> bool {
    std::env::var_os("HOME").is_some_and(|h| PathBuf::from(h).join(".claude/plugins/marketplaces").join(m).is_dir())
}

/// Os ids da pauta fotografada pelo `--json` (do `head` atual), ou os da pauta viva quando não há fotografia.
fn snapshot_ids(cx: &Context, name: &str) -> Option<Vec<String>> {
    let v = load_fresh(&cx.root, &pauta_name(name))?;
    Some(v["items"].as_array()?.iter().filter_map(|i| i["id"].as_str().map(String::from)).collect())
}

fn pauta_name(name: &str) -> String {
    format!("{}.agenda.json", name.trim_end_matches(".json"))
}

/// `--save`: lê o JSON do stdin, valida contra os ids da pauta e grava `<nome>.json`. Devolve o código de saída.
pub fn save(cx: &Context, name: &str, live: &[&str], lists: &[&str], with_skills: bool) -> i32 {
    let snap = snapshot_ids(cx, name);
    let ids: Vec<&str> = snap.as_ref().map_or_else(|| live.to_vec(), |v| v.iter().map(String::as_str).collect());
    let mut text = String::new();
    let _ = std::io::stdin().read_to_string(&mut text);
    let result = serde_json::from_str::<Value>(&text).map_err(|e| format!("JSON inválido: {e}")).and_then(|v| validate(&v, &ids, lists, with_skills));
    let label = name.trim_end_matches(".json");
    let (decisions, demands, skills) = match result {
        Ok(r) => r,
        Err(e) => {
            eprintln!("{label} inválido: {e}");
            return 2;
        }
    };
    // o commit da camada antes do contrato: ela vale sobre o commit que leva os arquivos dela
    if !crate::base::git::commit_layer_reporting(&cx.root, label) {
        return 1;
    }
    let head = crate::base::git::head(&cx.root).or_else(|| cx.head.clone());
    let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let mut doc = json!({"version": 1, "head": head, "generated_at": at, "decisions": decisions, "demands": demands});
    if with_skills {
        doc["skills"] = skills;
    }
    let Some(path) = path(&cx.root, name) else {
        eprintln!("fora de um repositório Git");
        return 2;
    };
    if let Err(e) = write_atomic(&path, &doc) {
        eprintln!("{e}");
        return 2;
    }
    println!("{label} gravado em {}", path.display());
    0
}

pub fn item(id: &str, kind: &str, title: &str, evidence: &str, skill: Option<&str>) -> Value {
    let mut v = json!({"id": id, "kind": kind, "title": title, "evidence": evidence});
    if let Some(s) = skill {
        v["skill"] = json!(s);
    }
    v
}

/// Texto da pauta agrupada por `kind`; `empty` quando não há itens.
fn render(items: &[Value], empty: &str) -> String {
    if items.is_empty() {
        return empty.to_string();
    }
    let mut out = String::new();
    let mut last = "";
    for i in items {
        let kind = i["kind"].as_str().unwrap_or("");
        if kind != last {
            out.push_str(&format!("{kind}\n"));
            last = kind;
        }
        let skill = i["skill"].as_str().map(|s| format!(" [skill: {s}]")).unwrap_or_default();
        out.push_str(&format!("  {}: {}{skill}: {}\n", i["id"].as_str().unwrap_or(""), i["title"].as_str().unwrap_or(""), i["evidence"].as_str().unwrap_or("")));
    }
    out.trim_end().to_string()
}

/// Imprime a pauta (`--json` ou texto); o `--json` também a fotografa em `<nome>.agenda.json` para o `--save` validar.
pub fn print(cx: &Context, name: &str, items: &[Value], json_out: bool, empty: &str) {
    if json_out {
        if let Some(p) = path(&cx.root, &pauta_name(name)) {
            let _ = write_atomic(&p, &json!({"head": cx.head, "items": items}));
        }
        println!("{}", serde_json::to_string_pretty(&json!({"head": cx.head, "items": items})).unwrap_or_default());
    } else {
        println!("{}", render(items, empty));
    }
}
