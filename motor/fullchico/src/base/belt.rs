//! O cinto: os cinco itens que o fullchico traz (três plugins e dois programas de gancho) e o estado de cada um no projeto.
//! Estado = instalado (na máquina), ligado (no projeto) e ativo (a integração funcionando). Só leitura: quem muda é `layers::plugin`.
use super::json::read_json;
use super::{bridge, exec, plugins};
use serde_json::Value;
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub(crate) const ITEMS: [&str; 5] = ["mattpocock-skills", "ponytail", "headroom", "rtk", "graphify"];
/// Chaves do projeto que desligam o gancho do rtk e o grafo do `analyze` (`env.<chave>` = "off" em `.claude/settings.json`); ausente = ligado.
pub(crate) const RTK_SWITCH: &str = "FULLCHICO_RTK";
pub(crate) const GRAPHIFY_SWITCH: &str = "FULLCHICO_GRAPHIFY";
/// ponytail e headroom são dependências do fullchico: o Claude Code não deixa desligar o plugin com o fullchico ligado, então o
/// `off` desfaz só a ativação e marca a escolha aqui.
pub(crate) const PONYTAIL_SWITCH: &str = "FULLCHICO_PONYTAIL";
pub(crate) const HEADROOM_SWITCH: &str = "FULLCHICO_HEADROOM";

/// A chave de escolha do dono para um item do cinto, se ele tiver uma.
pub(crate) fn switch_of(name: &str) -> Option<&'static str> {
    match name {
        "ponytail" => Some(PONYTAIL_SWITCH),
        "headroom" => Some(HEADROOM_SWITCH),
        "rtk" => Some(RTK_SWITCH),
        "graphify" => Some(GRAPHIFY_SWITCH),
        _ => None,
    }
}
/// Marca que o `headroom init claude` grava nos ganchos dele.
pub(crate) const HEADROOM_MARKER: &str = "headroom-init-claude";
pub(crate) const GRAPH_REL: &str = "graphify-out/graph.json";

pub(crate) struct State {
    pub installed: bool,
    pub enabled: bool,
    pub active: bool,
    /// O que falta, em frases curtas.
    pub missing: Vec<String>,
    /// Observações que não derrubam o estado (ex.: grafo mais velho que o HEAD).
    pub notes: Vec<String>,
}

impl State {
    pub fn ok(&self) -> bool {
        self.installed && self.enabled && self.active
    }
}

pub(crate) fn settings_files(dir: &Path) -> [PathBuf; 2] {
    [dir.join(".claude/settings.json"), dir.join(".claude/settings.local.json")]
}

fn default_key(name: &str) -> &'static str {
    match name {
        "ponytail" => "ponytail@ponytail",
        "headroom" => "headroom@headroom-marketplace",
        _ => "mattpocock-skills@claude-plugins-official",
    }
}

/// A chave `nome@marketplace` instalada, senão a padrão.
pub(crate) fn plugin_key(name: &str) -> String {
    let prefix = format!("{name}@");
    bridge::installed_keys().into_iter().find(|k| k.starts_with(&prefix)).unwrap_or_else(|| default_key(name).to_string())
}

/// O comando que instala o programa, só para mostrar (o motor não instala nada na máquina).
pub(crate) fn install_hint(name: &str) -> &'static str {
    match name {
        "rtk" => "brew install rtk",
        "graphify" => "uv tool install graphifyy",
        "headroom" => "uv tool install headroom-ai (ou pip install headroom-ai)",
        _ => "",
    }
}

/// `env.<key>` do projeto (settings.local manda sobre settings.json).
pub(crate) fn env_of(dir: &Path, key: &str) -> Option<String> {
    let [shared, local] = settings_files(dir);
    [local, shared].iter().find_map(|f| read_json(f)["env"][key].as_str().map(str::to_string))
}

/// O item foi desligado no projeto por `env.<key> = "off"`? Sobe as pastas até a raiz do repositório.
pub(crate) fn switched_off(from: &Path, key: &str) -> bool {
    for d in from.ancestors() {
        if env_of(d, key).is_some_and(|v| v == "off") {
            return true;
        }
        if d.join(".git").exists() {
            break;
        }
    }
    false
}

/// O plugin está ligado nas settings do projeto (compartilhada ou local), sem olhar o usuário?
pub(crate) fn project_enables(dir: &Path, prefix: &str) -> bool {
    settings_files(dir).iter().any(|f| plugins::enabled_here(&read_json(f), prefix))
}

fn merged_plugins(dir: &Path) -> Value {
    let [shared, local] = settings_files(dir);
    let mut out = read_json(&shared);
    if let Some(m) = read_json(&local)["enabledPlugins"].as_object() {
        for (k, v) in m {
            out["enabledPlugins"][k] = v.clone();
        }
    }
    out
}

pub(crate) fn proxy_port() -> u16 {
    std::env::var("FULLCHICO_HEADROOM_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(8787)
}

fn proxy_up() -> bool {
    TcpStream::connect_timeout(&SocketAddr::from(([127, 0, 0, 1], proxy_port())), Duration::from_millis(500)).is_ok()
}

/// O roteamento do projeto aponta para um proxy local?
pub(crate) fn routed(dir: &Path) -> bool {
    env_of(dir, "ANTHROPIC_BASE_URL").is_some_and(|u| u.contains("127.0.0.1") || u.contains("localhost"))
}

/// Há ganchos do `headroom init claude` nas settings do projeto?
pub(crate) fn headroom_hooks(dir: &Path) -> bool {
    settings_files(dir).iter().any(|f| std::fs::read_to_string(f).is_ok_and(|t| t.contains(HEADROOM_MARKER)))
}

/// O `graphify-mcp` está registrado no `.mcp.json` do projeto?
pub(crate) fn graphify_mcp_registered(dir: &Path) -> bool {
    read_json(&dir.join(".mcp.json"))["mcpServers"]["graphify"].is_object()
}

/// O trilho do grafo vale no projeto: grafo ligado (sem `FULLCHICO_GRAPHIFY=off`), `graph.json` existente e o `graphify-mcp` registrado.
pub(crate) fn graph_rail(dir: &Path) -> bool {
    !switched_off(dir, GRAPHIFY_SWITCH) && dir.join(GRAPH_REL).is_file() && graphify_mcp_registered(dir)
}

fn graph_older_than_head(dir: &Path) -> Option<bool> {
    let graph = std::fs::metadata(dir.join(GRAPH_REL)).ok()?.modified().ok()?;
    let secs: u64 = exec::capture(dir, "git", &["log", "-1", "--format=%ct"], Duration::from_secs(5))?.trim().parse().ok()?;
    Some(graph < std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(secs))
}

pub(crate) fn state(dir: &Path, name: &'static str) -> State {
    let mut s = State { installed: false, enabled: false, active: false, missing: vec![], notes: vec![] };
    match name {
        "mattpocock-skills" | "ponytail" | "headroom" => {
            let prefix = format!("{name}@");
            let plugin = bridge::plugin_installed(&prefix);
            let program = name != "headroom" || exec::on_path("headroom");
            s.installed = plugin && program;
            if !plugin {
                s.missing.push(format!("plugin `{prefix}*` não instalado"));
            }
            if !program {
                s.missing.push(format!("programa `headroom` fora do PATH (instale: {})", install_hint("headroom")));
            }
            s.enabled = plugins::enabled(&merged_plugins(dir), &prefix);
            if !s.enabled {
                s.missing.push(format!("`{prefix}*` não está ligado em enabledPlugins"));
            }
            if switch_of(name).is_some_and(|k| switched_off(dir, k)) {
                s.enabled = false;
                s.missing.push(format!(
                    "desligado por escolha no projeto (`fullchico plugin off {name}`); o plugin segue ligado no Claude porque o fullchico depende dele"
                ));
                return s;
            }
            match name {
                "ponytail" => {
                    s.active = env_of(dir, "PONYTAIL_DEFAULT_MODE").as_deref() == Some("ultra");
                    if !s.active {
                        s.missing.push("env.PONYTAIL_DEFAULT_MODE não é \"ultra\"".into());
                    }
                }
                "headroom" => {
                    let (r, h, p) = (routed(dir), headroom_hooks(dir), proxy_up());
                    s.active = r && h && p;
                    if !r {
                        s.missing.push("sem roteamento: env.ANTHROPIC_BASE_URL não aponta para o proxy local nas settings do projeto".into());
                    }
                    if !h {
                        s.missing.push("sem os ganchos do `headroom init claude` nas settings do projeto".into());
                    }
                    if !p {
                        let why = if r {
                            " O projeto está roteado para o proxy: o Claude fica sem caminho até a próxima sessão subir o proxy (o gancho SessionStart do headroom o sobe) ou até `fullchico plugin off headroom`."
                        } else {
                            ""
                        };
                        s.missing.push(format!("nada escutando o proxy em 127.0.0.1:{}.{why}", proxy_port()));
                    }
                }
                _ => s.active = s.enabled,
            }
        }
        "rtk" => {
            s.installed = exec::on_path("rtk");
            if !s.installed {
                s.missing.push(format!("programa `rtk` fora do PATH (instale: {})", install_hint("rtk")));
            }
            s.enabled = !switched_off(dir, RTK_SWITCH);
            if !s.enabled {
                s.missing.push(format!("gancho do fullchico desligado no projeto (env.{RTK_SWITCH}=off)"));
            }
            s.active = s.installed && s.enabled;
        }
        _ => {
            s.installed = exec::on_path("graphify");
            if !s.installed {
                s.missing.push(format!("programa `graphify` fora do PATH (instale: {})", install_hint("graphify")));
            }
            s.enabled = !switched_off(dir, GRAPHIFY_SWITCH);
            if !s.enabled {
                s.missing.push(format!("grafo desligado no projeto (env.{GRAPHIFY_SWITCH}=off)"));
            }
            let graph = dir.join(GRAPH_REL).is_file();
            let mcp_missing = exec::on_path("graphify-mcp") && !graphify_mcp_registered(dir);
            if s.enabled && !graph {
                s.missing.push("sem graphify-out/graph.json (rode `fullchico analyze`)".into());
            }
            if s.installed && s.enabled && mcp_missing {
                s.missing.push("`graphify-mcp` não registrado no .mcp.json".into());
            }
            s.active = s.installed && s.enabled && graph && !mcp_missing;
            if graph_older_than_head(dir) == Some(true) {
                s.notes.push("o grafo é mais velho que o HEAD: rode `fullchico analyze`".into());
            }
        }
    }
    s
}
