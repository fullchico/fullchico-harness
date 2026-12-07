//! Instalação (camada 1): `fullchico install`, só correções seguras de configuração do projeto.
mod fresh;
pub(crate) use fresh::detect as detect_v5;

use crate::base::git;
use crate::base::json::{load_strict, write_atomic};
use std::path::Path;

/// A regra que impede subagente de subir para o Opus.
pub(crate) const DENY_OPUS_AGENT: &str = "Agent(model:opus)";

/// A regra que faz o Claude Code perguntar ao dono antes de rodar `registro --save` (o aceite só sai do prompt de permissão).
pub(crate) const ASK_REGISTRY_SAVE: &str = "Bash(*registry --save*)";

/// A regra que faz o Claude Code perguntar ao dono antes de rodar `install --fresh --yes` (o "sim" é dele, pelo prompt).
pub(crate) const ASK_FRESH: &str = "Bash(*install --fresh --yes*)";

pub(crate) fn asks_fresh(settings: &serde_json::Value) -> bool {
    settings["permissions"]["ask"].as_array().is_some_and(|l| l.iter().any(|r| r == ASK_FRESH))
}

pub(crate) fn asks_registry_save(settings: &serde_json::Value) -> bool {
    settings["permissions"]["ask"].as_array().is_some_and(|l| l.iter().any(|r| r == ASK_REGISTRY_SAVE))
}

pub(crate) fn denies_opus_agent(settings: &serde_json::Value) -> bool {
    settings["permissions"]["deny"].as_array().is_some_and(|l| l.iter().any(|r| r == DENY_OPUS_AGENT))
}

/// Os worktrees dos implementadores (`.claude/worktrees/`) ficam fora do git do projeto pelo exclude local do
/// repositório (sem tocar no `.gitignore` versionado). `true` se acrescentou a linha agora.
fn exclude_worktrees(dir: &Path) -> Result<bool, String> {
    const LINE: &str = ".claude/worktrees/";
    let Some(common) = git::common_dir(dir) else { return Ok(false) };
    let file = common.join("info/exclude");
    let text = std::fs::read_to_string(&file).unwrap_or_default();
    if text.lines().any(|l| l.trim() == LINE) {
        return Ok(false);
    }
    std::fs::create_dir_all(common.join("info")).map_err(|e| e.to_string())?;
    let sep = if text.is_empty() || text.ends_with('\n') { "" } else { "\n" };
    std::fs::write(&file, format!("{text}{sep}{LINE}\n")).map_err(|e| e.to_string())?;
    Ok(true)
}

/// `install`: aplica só correções seguras de configuração do projeto (ultra do ponytail, modelo dos subagentes e regras de permissão), mostrando cada mudança. Tudo ou nada: `settings.json` ilegível recusa e nada é gravado. O exclude dos worktrees é gravado só depois do `settings.json`.
pub(crate) fn fix(dir: &Path) -> Result<Vec<String>, String> {
    if git::toplevel(dir).is_none() {
        return Err("recusado: pasta fora de um repositório Git; nada gravado".into());
    }
    let file = dir.join(".claude/settings.json");
    let mut settings = load_strict(&file).map_err(|e| format!("recusado: {e}"))?;
    if !settings["env"].is_null() && !settings["env"].is_object() {
        return Err(format!("recusado: `env` em {} não é um objeto; nada gravado", file.display()));
    }
    let (deny, ask) = (&settings["permissions"]["deny"], &settings["permissions"]["ask"]);
    if !(settings["permissions"].is_null() || settings["permissions"].is_object()) || !(deny.is_null() || deny.is_array()) || !(ask.is_null() || ask.is_array()) {
        return Err(format!("recusado: `permissions.deny` ou `permissions.ask` em {} não é uma lista; nada gravado", file.display()));
    }
    let mut done = vec![];
    if settings["env"]["PONYTAIL_DEFAULT_MODE"] != "ultra" {
        settings["env"]["PONYTAIL_DEFAULT_MODE"] = "ultra".into();
        done.push("gravei env.PONYTAIL_DEFAULT_MODE=\"ultra\" em .claude/settings.json".to_string());
    }
    // a telemetria do headroom vem ligada (opt-out): desligada por padrão; só o envio, a compressão segue igual
    if settings["env"].get("HEADROOM_BEACON").is_none() {
        settings["env"]["HEADROOM_BEACON"] = "off".into();
        done.push("gravei env.HEADROOM_BEACON=\"off\" em .claude/settings.json (telemetria do headroom desligada)".to_string());
    }
    if settings.get("model").is_none() {
        settings["model"] = "opus".into();
        done.push("gravei model=\"opus\" em .claude/settings.json".to_string());
    }
    if settings["env"].get("CLAUDE_CODE_SUBAGENT_MODEL").is_none() {
        settings["env"]["CLAUDE_CODE_SUBAGENT_MODEL"] = "sonnet".into();
        done.push("gravei env.CLAUDE_CODE_SUBAGENT_MODEL=\"sonnet\" em .claude/settings.json".to_string());
    }
    if !denies_opus_agent(&settings) {
        match settings["permissions"]["deny"].as_array_mut() {
            Some(list) => list.push(DENY_OPUS_AGENT.into()),
            None => settings["permissions"]["deny"] = serde_json::json!([DENY_OPUS_AGENT]),
        }
        done.push(format!("gravei \"{DENY_OPUS_AGENT}\" em permissions.deny de .claude/settings.json"));
    }
    if !asks_registry_save(&settings) {
        match settings["permissions"]["ask"].as_array_mut() {
            Some(list) => list.push(ASK_REGISTRY_SAVE.into()),
            None => settings["permissions"]["ask"] = serde_json::json!([ASK_REGISTRY_SAVE]),
        }
        done.push(format!("gravei \"{ASK_REGISTRY_SAVE}\" em permissions.ask de .claude/settings.json (o aceite do registro passa pelo prompt de permissão)"));
    }
    if !asks_fresh(&settings) {
        match settings["permissions"]["ask"].as_array_mut() {
            Some(list) => list.push(ASK_FRESH.into()),
            None => settings["permissions"]["ask"] = serde_json::json!([ASK_FRESH]),
        }
        done.push(format!("gravei \"{ASK_FRESH}\" em permissions.ask de .claude/settings.json (o `install --fresh --yes` passa pelo prompt de permissão)"));
    }
    if !done.is_empty() {
        write_atomic(&file, &settings)?;
    }
    if exclude_worktrees(dir)? {
        done.push("deixei `.claude/worktrees/` fora do git (no exclude local do repositório, vale para todos os worktrees dele; o `.gitignore` versionado não muda)".to_string());
    }
    Ok(done)
}

/// `fullchico install [pasta]` (ou `--fresh [--yes]`: o projeto arranca como config nova); mostra cada mudança e devolve o código de saída (1 se recusou).
pub fn run(args: &[String]) -> i32 {
    let dir = args.iter().find(|a| !a.starts_with("--")).map(Into::into).unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
    if args.iter().any(|a| a == "--fresh") {
        return fresh::run(&dir, args.iter().any(|a| a == "--yes"));
    }
    match fix(&dir) {
        Ok(done) if done.is_empty() => println!("install: nada a corrigir."),
        Ok(done) => done.iter().for_each(|d| println!("install: {d}")),
        Err(e) => {
            println!("install: {e}");
            return 1;
        }
    }
    // O cinto inteiro liga no projeto; falha de um item não desfaz o resto: o doctor cobra (Required) com a correção.
    let (lines, ok) = crate::layers::plugin::on(&dir, "all");
    lines.iter().for_each(|l| println!("install: {l}"));
    println!("install: as ferramentas valem na próxima sessão do Claude Code (abra uma nova).");
    if !ok {
        println!("install: alguma ferramenta não ligou; veja acima e rode `fullchico doctor`.");
    }
    0
}
