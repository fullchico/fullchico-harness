//! Gate: exige prova antes de um passo. No mapa é um gancho (`hooks.gate-<id>`) com o campo `gate` (o que o dono pediu); o
//! evento, o matcher e o comando são derivados dele. Assim o `apply`, o aceite, a poda e o doctor são os dos ganchos.
//! Quem confere a prova é `gate.py`, gravado no projeto: vale sem o plugin.
use crate::base::json::write_text_atomic;
use serde_json::{json, Value};
use std::path::Path;

pub(super) const SCRIPT_FILE: &str = ".claude/hooks/fullchico-gate.py";
const SCRIPT: &str = include_str!("gate.py");
pub(super) const PREFIX: &str = "gate-";

fn text<'a>(v: &'a Value, what: &str) -> Result<&'a str, String> {
    v.as_str().filter(|s| !s.trim().is_empty()).ok_or_else(|| format!("{what} deve ser um texto"))
}

fn project_path(v: &Value, what: &str) -> Result<(), String> {
    let p = text(v, what)?;
    if p.starts_with(['/', '~']) || p.split('/').any(|s| s == "..") {
        return Err(format!("{what}: use caminho relativo à raiz do projeto"));
    }
    Ok(())
}

fn only_keys(v: &Value, allowed: &[&str], what: &str) -> Result<(), String> {
    let o = v.as_object().filter(|o| !o.is_empty()).ok_or_else(|| format!("{what} deve ser um objeto com: {}", allowed.join(", ")))?;
    match o.keys().find(|k| !allowed.contains(&k.as_str())) {
        Some(k) => Err(format!("{what}: `{k}` não existe; use {}", allowed.join(", "))),
        None => Ok(()),
    }
}

/// O gancho nativo de um gate, ou o motivo da recusa.
pub(super) fn compile(id: &str, gate: &Value) -> Result<Value, String> {
    only_keys(gate, &["antes_de", "exige", "quando_mudou"], "gate")?;
    let before = &gate["antes_de"];
    only_keys(before, &["comando", "arquivo", "ferramenta", "encerrar"], "antes_de")?;
    let stop = before.get("encerrar").is_some();
    let mut tools: Vec<String> = vec![];
    if stop {
        if before["encerrar"] != true || before.as_object().is_some_and(|o| o.len() > 1) {
            return Err("antes_de: `encerrar` é `true` e vai sozinho".into());
        }
        if gate.get("quando_mudou").is_none() {
            return Err("gate de encerrar exige `quando_mudou` (ex.: \"src/**\"): sem isso ele travaria até uma conversa sem mudança".into());
        }
    }
    if before.get("arquivo").is_some() {
        project_path(&before["arquivo"], "antes_de.arquivo")?;
        tools.extend(["Write", "Edit", "MultiEdit", "NotebookEdit", "Bash"].map(String::from));
    }
    if before.get("comando").is_some() {
        text(&before["comando"], "antes_de.comando")?;
        if !tools.iter().any(|t| t == "Bash") {
            tools.push("Bash".into());
        }
    }
    if before.get("ferramenta").is_some() {
        tools.push(text(&before["ferramenta"], "antes_de.ferramenta")?.into());
    }
    if gate.get("quando_mudou").is_some() {
        project_path(&gate["quando_mudou"], "quando_mudou")?;
    }
    let proofs = gate["exige"].as_array().filter(|l| !l.is_empty()).ok_or("exige deve ser uma lista com pelo menos uma prova")?;
    for p in proofs {
        only_keys(p, &["leu", "viu_imagem", "abriu", "comando_passou", "arquivo_tem"], "exige")?;
        let (kind, value) = p.as_object().filter(|o| o.len() == 1).and_then(|o| o.iter().next()).ok_or("exige: uma prova por item da lista")?;
        match kind.as_str() {
            "leu" | "viu_imagem" => project_path(value, kind)?,
            "arquivo_tem" => {
                only_keys(value, &["arquivo", "secao"], "arquivo_tem")?;
                project_path(&value["arquivo"], "arquivo_tem.arquivo")?;
                text(&value["secao"], "arquivo_tem.secao")?;
            }
            _ => {
                text(value, kind)?;
            }
        }
    }
    let mut definition = gate.clone();
    definition["id"] = json!(id);
    // Aspas simples no shell: o apóstrofo vai como \u0027, que o JSON entende e o shell não vê.
    let argument = definition.to_string().replace('\'', "\\u0027");
    let mut hook = json!({"event": if stop { "Stop" } else { "PreToolUse" }});
    if !stop {
        hook["matcher"] = json!(tools.join("|"));
    }
    hook["command"] = json!(format!("python3 \"$CLAUDE_PROJECT_DIR\"/{SCRIPT_FILE} '{argument}'"));
    hook["timeout"] = json!(30);
    hook["gate"] = gate.clone();
    Ok(hook)
}

/// O gancho `name` do mapa, se for gate, ainda é o que o pedido do dono gera?
pub(super) fn validate(name: &str, hook: &Value) -> Result<(), String> {
    let Some(gate) = hook.get("gate") else { return Ok(()) };
    let id = name.strip_prefix(PREFIX).ok_or_else(|| format!("{name}: só `fullchico add gate` grava o campo `gate`"))?;
    if compile(id, gate)? != *hook {
        return Err(format!("{name}: o gate foi alterado à mão; refaça com `fullchico add gate {id}`"));
    }
    Ok(())
}

/// Há gate no mapa e o conferidor do projeto não é o deste motor?
pub(super) fn script_outdated(root: &Path, map: &Value) -> bool {
    let any = map["hooks"].as_object().is_some_and(|h| h.values().any(|v| v.get("gate").is_some()));
    any && std::fs::read_to_string(root.join(SCRIPT_FILE)).ok().as_deref() != Some(SCRIPT)
}

pub(super) fn write_script(root: &Path, map: &Value) -> Result<(), String> {
    if script_outdated(root, map) {
        write_text_atomic(&root.join(SCRIPT_FILE), SCRIPT)?;
    }
    Ok(())
}
