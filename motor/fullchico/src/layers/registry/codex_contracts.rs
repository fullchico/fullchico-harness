//! Materialização dos contratos do maker para o Codex.
use super::codex::CONFIG_FILE;
use super::core::{map::set_owned, Report};
use crate::base::json::{load_strict, write_text_atomic};
use serde_json::Value;
use std::{fs, path::Path};
use toml_edit::{Array, DocumentMut, InlineTable, Item, Table};

const AGENT_MARK: &str = "# Gerado pelo FullChico a partir do mapa do projeto\n";

fn read(file: &Path) -> Result<String, String> {
    match fs::read_to_string(file) {
        Ok(text) => Ok(text),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(err) => Err(format!("{}: {err}", file.display())),
    }
}

pub fn agent(
    root: &Path,
    name: &str,
    description: &str,
    instructions: &str,
    model: Option<&str>,
) -> Result<String, String> {
    let relative = format!(".codex/agents/{name}.toml");
    let file = root.join(&relative);
    let existing = read(&file)?;
    if file.exists() && !existing.starts_with(AGENT_MARK) {
        return Ok(format!("{relative}: arquivo do projeto; preservado"));
    }
    let mut doc = DocumentMut::new();
    doc["name"] = toml_edit::value(name);
    doc["description"] = toml_edit::value(description);
    doc["developer_instructions"] = toml_edit::value(instructions);
    if let Some(model) = model {
        doc["model"] = toml_edit::value(model);
    }
    let text = format!("{AGENT_MARK}{doc}");
    if text != existing {
        write_text_atomic(&file, &text)?;
    }
    Ok(format!("{name}: {relative}"))
}

pub fn remove_agent(root: &Path, name: &str) -> Result<(), String> {
    if !crate::config::valid_agent_name(name) {
        return Err("nome de agente inválido".into());
    }
    let file = root.join(format!(".codex/agents/{name}.toml"));
    if read(&file)?.starts_with(AGENT_MARK) {
        fs::remove_file(file).map_err(|err| err.to_string())?;
    }
    Ok(())
}

fn variable(raw: &str) -> Option<&str> {
    let key = raw.strip_prefix("${")?.strip_suffix('}')?;
    (!key.is_empty()
        && key
            .bytes()
            .enumerate()
            .all(|(i, b)| b == b'_' || b.is_ascii_alphabetic() || (i > 0 && b.is_ascii_digit())))
    .then_some(key)
}

fn plain(value: &Value) -> Result<&str, String> {
    value
        .as_str()
        .filter(|s| !s.contains("${") && !super::mcp::looks_like_secret(s))
        .ok_or_else(|| {
            "valor inválido, variável não suportada neste campo ou possível segredo literal".into()
        })
}

fn table(server: &Value) -> Result<Table, String> {
    let mut result = Table::new();
    if let Some(command) = server.get("command") {
        result["command"] = toml_edit::value(plain(command)?);
        if let Some(args) = server.get("args") {
            let args = args.as_array().ok_or("args deve ser uma lista")?;
            let mut array = Array::new();
            for arg in args {
                array.push(plain(arg)?);
            }
            result["args"] = toml_edit::value(array);
        }
        if let Some(env) = server.get("env") {
            let mut vars = Array::new();
            for (key, value) in env.as_object().ok_or("env deve ser um objeto")? {
                if value.as_str().and_then(variable) != Some(key) {
                    return Err(format!(
                        "env.{key}: use uma referência à variável de mesmo nome"
                    ));
                }
                vars.push(key.as_str());
            }
            result["env_vars"] = toml_edit::value(vars);
        }
    } else if let Some(url) = server.get("url") {
        if server["type"] != "http" {
            return Err("somente o transporte HTTP streamable tem equivalente remoto".into());
        }
        let url = plain(url)?;
        let authority = url
            .split_once("://")
            .map_or("", |(_, rest)| rest.split('/').next().unwrap_or(""));
        if !(url.starts_with("https://") || url.starts_with("http://"))
            || authority.is_empty()
            || authority.contains('@')
            || url.contains(['?', '#'])
        {
            return Err("use URL HTTP(S) sem credenciais, consulta ou fragmento".into());
        }
        result["url"] = toml_edit::value(url);
        if let Some(headers) = server.get("headers") {
            let mut env_headers = InlineTable::new();
            for (key, value) in headers.as_object().ok_or("headers deve ser um objeto")? {
                if let Some(token) = value
                    .as_str()
                    .and_then(|s| s.strip_prefix("Bearer "))
                    .and_then(variable)
                    .filter(|_| key.eq_ignore_ascii_case("Authorization"))
                {
                    result["bearer_token_env_var"] = toml_edit::value(token);
                } else if let Some(var) = value.as_str().and_then(variable) {
                    env_headers.insert(key, var.into());
                } else {
                    return Err(format!("header {key}: use referência de ambiente"));
                }
            }
            if !env_headers.is_empty() {
                result["env_http_headers"] = toml_edit::value(env_headers);
            }
        }
    } else {
        return Err("transporte sem equivalente".into());
    }
    Ok(result)
}

pub fn sync_mcp(root: &Path, map: &mut Value) -> Report {
    let wanted = map["owned"]["mcp"].as_array().cloned().unwrap_or_default();
    let previous = map["owned"]["codex_mcp"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    if wanted.is_empty() && previous.is_empty() {
        return vec![];
    }
    let native = match load_strict(&root.join(crate::config::MCP_FILE)) {
        Ok(native) => native,
        Err(err) => return vec![Err(err)],
    };
    let mut desired = Vec::new();
    let mut report = Vec::new();
    for name in wanted.iter().filter_map(Value::as_str) {
        match table(&native["mcpServers"][name]) {
            Ok(table) => desired.push((name, table)),
            Err(reason) => report.push(Ok(format!("{name}: MCP do Codex não espelhado: {reason}"))),
        }
    }
    match edit_mcp(root, desired, &previous) {
        Ok((owned, messages)) => {
            set_owned(map, "codex_mcp", owned);
            report.extend(messages);
        }
        Err(err) => report.push(Err(err)),
    }
    report
}

fn edit_mcp(
    root: &Path,
    desired: Vec<(&str, Table)>,
    previous: &[Value],
) -> Result<(Vec<Value>, Report), String> {
    let file = root.join(CONFIG_FILE);
    let before = read(&file)?;
    let mut doc = before
        .parse::<DocumentMut>()
        .map_err(|_| format!("{CONFIG_FILE}: TOML inválido"))?;
    let had_servers = doc.contains_key("mcp_servers");
    let servers = doc
        .entry("mcp_servers")
        .or_insert_with(|| Item::Table(Table::new()));
    let mut report = vec![];
    let mut owned = vec![];
    let servers = servers
        .as_table_mut()
        .ok_or("mcp_servers já existe em um formato que requer edição manual")?;
    for name in previous.iter().filter_map(Value::as_str) {
        if !desired.iter().any(|(candidate, _)| *candidate == name) {
            servers.remove(name);
        }
    }
    for (name, table) in desired {
        if servers.contains_key(name) && !previous.iter().any(|old| old == name) {
            report.push(Ok(format!(
                "{name}: MCP do Codex já configurado pelo projeto; preservado"
            )));
            continue;
        }
        servers.insert(name, Item::Table(table));
        owned.push(Value::from(name));
        report.push(Ok(format!("{name}: MCP em {CONFIG_FILE}")));
    }
    if servers.is_empty() && !had_servers {
        doc.remove("mcp_servers");
    }
    let after = doc.to_string();
    if after != before {
        write_text_atomic(&file, &after)?;
    }
    Ok((owned, report))
}

pub fn import_mcp(root: &Path, name: &str, server: &Value) -> Report {
    match table(server).and_then(|table| edit_mcp(root, vec![(name, table)], &[])) {
        Ok((_, report)) => report,
        Err(err) => vec![Err(format!("{name}: {err}"))],
    }
}
