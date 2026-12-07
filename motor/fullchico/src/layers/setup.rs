//! `fullchico setup <projeto>`: o assistente de instalação — confere o núcleo travado, liga o `fullchico` vivo no projeto
//! (dev-sync), grava as regras (install) e mostra o doctor. No terminal interativo usa o `cliclack`; sem terminal
//! (o Claude rodando, CI) cai para texto simples e não pergunta nada.
use super::{devsync, doctor, install};
use crate::base::exec;
use crate::base::finding::{exit_code, Finding, Level};
use std::io::IsTerminal;
use std::path::{Path, PathBuf};

/// Saída do assistente: `cliclack` com terminal, linhas simples sem ele.
struct Ui {
    tty: bool,
    spin: Option<cliclack::ProgressBar>,
}

impl Ui {
    fn intro(&self, title: &str) {
        if self.tty {
            let _ = cliclack::intro(title);
        } else {
            println!("== {title}");
        }
    }
    fn start(&mut self, what: &str) {
        if self.tty {
            let s = cliclack::spinner();
            s.start(what);
            self.spin = Some(s);
        } else {
            println!("… {what}");
        }
    }
    fn stop(&mut self, ok: bool, msg: &str) {
        match self.spin.take() {
            Some(s) if ok => s.stop(msg),
            Some(s) => s.error(msg),
            None => println!("{} {msg}", if ok { "✓" } else { "✗" }),
        }
    }
    fn line(&self, ok: bool, msg: &str) {
        if self.tty {
            let _ = if ok { cliclack::log::success(msg) } else { cliclack::log::warning(msg) };
        } else {
            println!("  {} {msg}", if ok { "✓" } else { "!" });
        }
    }
    /// Onde vai o bloco do Matt num projeto sem `CLAUDE.md` nem `AGENTS.md`: o setup do Matt manda o dono escolher.
    fn choose_instructions_file(&self, dir: &Path) -> String {
        for f in ["CLAUDE.md", "AGENTS.md"] {
            if dir.join(f).is_file() {
                return f.into();
            }
        }
        if !self.tty {
            return "CLAUDE.md".into();
        }
        cliclack::select("Onde ficam as instruções do projeto para o agente?")
            .item("CLAUDE.md", "CLAUDE.md (Recomendado)", "o arquivo nativo do Claude Code")
            .item("AGENTS.md", "AGENTS.md", "o formato aberto, lido também por outros agentes")
            .interact()
            .map(str::to_string)
            .unwrap_or_else(|_| "CLAUDE.md".into())
    }

    fn outro(&self, msg: &str) {
        if self.tty {
            let _ = cliclack::outro(msg);
        } else {
            println!("== {msg}");
        }
    }
}

fn summary(f: &Finding) -> String {
    if f.ok { f.title.clone() } else { format!("{}: {} → {}", f.title, f.detail, f.fix) }
}

pub fn run(args: &[String]) -> i32 {
    let [project] = args else {
        eprintln!("uso: fullchico setup <pasta do projeto>");
        return 2;
    };
    let dir = match where_to(Path::new(project)) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("setup: {e}");
            return 2;
        }
    };
    // sem TERM (ou "dumb") o spinner do cliclack não desenha nada, nem a linha final de cada etapa: texto simples
    let term_ok = std::env::var("TERM").is_ok_and(|t| !t.is_empty() && t != "dumb");
    let tty = term_ok && std::io::stdin().is_terminal() && std::io::stdout().is_terminal();
    let mut ui = Ui { tty, spin: None };
    ui.intro("FullChico Harness · setup");
    if tty {
        let ask = if dir.repo { format!("Ligar o fullchico em {}?", dir.path.display()) } else { format!("Criar o projeto em {} (pasta e repositório git) e ligar o fullchico?", dir.path.display()) };
        let go = cliclack::confirm(ask).initial_value(true).interact();
        if !matches!(go, Ok(true)) {
            let _ = cliclack::outro_cancel("nada foi feito");
            return 1;
        }
    }
    if !dir.repo {
        ui.start("criando o projeto (pasta e repositório git)");
        match create(&dir.path) {
            Ok(()) => ui.stop(true, "repositório criado, com um commit inicial vazio na main"),
            Err(e) => {
                ui.stop(false, &format!("não criei o projeto: {e}"));
                ui.outro("setup parado: corrija e rode de novo");
                return 1;
            }
        }
    }
    steps(&mut ui, &dir.path)
}

/// Para onde o setup vai e se já é a raiz de um repositório.
struct Target {
    path: PathBuf,
    repo: bool,
}

/// A pasta do projeto: já raiz de um repositório; ou pasta (existente, ou nova com o pai existente) fora de qualquer
/// repositório, que o setup transforma em um. Pasta dentro de outro repositório é recusada (repositório aninhado).
fn where_to(project: &Path) -> Result<Target, String> {
    let exists = project.is_dir();
    let anchor = if exists { project.to_path_buf() } else { project.parent().filter(|p| p.is_dir()).ok_or(format!("{} não existe, nem a pasta onde ela seria criada", project.display()))?.to_path_buf() };
    let anchor = anchor.canonicalize().map_err(|e| e.to_string())?;
    let path = if exists { anchor.clone() } else { anchor.join(project.file_name().ok_or("nome de pasta inválido")?) };
    // a pasta pessoal (e as acima dela) nunca vira projeto: a configuração ali é a global do Claude Code
    if let Some(home) = std::env::var_os("HOME").and_then(|h| PathBuf::from(h).canonicalize().ok()) {
        if home.starts_with(&path) {
            return Err(format!(
                "{} é a sua pasta pessoal (ou fica acima dela): ali a configuração é a global do Claude Code. Crie a pasta do projeto e rode de dentro dela: `mkdir ~/www/<projeto> && cd ~/www/<projeto> && fullchico setup .`",
                path.display()
            ));
        }
    }
    let top = exec::capture(&anchor, "git", &["rev-parse", "--show-toplevel"], GIT_TIMEOUT).map(|t| PathBuf::from(t.trim()));
    match top {
        Some(t) if t.canonicalize().ok() == Some(path.clone()) => Ok(Target { path, repo: true }),
        Some(t) => Err(format!("{} fica dentro do repositório {}; aponte a raiz dele ou uma pasta fora", path.display(), t.display())),
        // pasta com arquivos e sem git: não cabe ao setup decidir que ela é um projeto
        None if exists && std::fs::read_dir(&path).is_ok_and(|mut d| d.next().is_some()) => Err(format!(
            "{} tem arquivos e não é um repositório git; o setup só cria o repositório numa pasta nova ou vazia. Se esta pasta é mesmo o projeto, rode `git init` nela e depois `fullchico setup .`",
            path.display()
        )),
        None => Ok(Target { path, repo: false }),
    }
}

const GIT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);

/// Cria a pasta, o repositório na `main` e um commit inicial vazio (a base da primeira branch de integração).
fn create(path: &Path) -> Result<(), String> {
    std::fs::create_dir_all(path).map_err(|e| e.to_string())?;
    for args in [&["init", "-q", "-b", "main"][..], &["commit", "-q", "--allow-empty", "-m", "início do projeto"][..]] {
        match exec::run(path, "git", args, GIT_TIMEOUT) {
            Some((true, _)) => {}
            Some((false, out)) => return Err(format!("git {}: {}", args[0], out.trim())),
            None => return Err(format!("git {} não respondeu", args[0])),
        }
    }
    Ok(())
}

fn steps(ui: &mut Ui, dir: &Path) -> i32 {
    ui.start("conferindo as versões das ferramentas");
    let core = doctor::core_findings(dir);
    let core_ok = core.iter().all(|f| f.ok);
    ui.stop(core_ok, if core_ok { "ferramentas nas versões travadas" } else { "ferramentas fora das versões travadas" });
    core.iter().for_each(|f| ui.line(f.ok, &summary(f)));

    ui.start("ligando o fullchico vivo no projeto (dev-sync)");
    match devsync::sync(dir) {
        Ok(lines) => {
            ui.stop(true, "fullchico ligado no projeto");
            lines.iter().for_each(|l| ui.line(!l.starts_with("aviso:"), l));
        }
        Err(e) => {
            ui.stop(false, &format!("dev-sync falhou: {e}"));
            ui.outro("setup parado: corrija e rode de novo");
            return 1;
        }
    }

    ui.start("gravando as regras do harness (install)");
    match install::fix(dir) {
        Ok(done) => {
            ui.stop(true, if done.is_empty() { "regras já estavam no lugar" } else { "regras gravadas" });
            done.iter().for_each(|d| ui.line(true, d));
        }
        Err(e) => {
            ui.stop(false, &format!("install falhou: {e}"));
            ui.outro("setup parado: corrija e rode de novo");
            return 1;
        }
    }

    // como o `fullchico install`: o cinto inteiro liga no projeto; item que falha não para, o doctor cobra
    ui.start("ligando as ferramentas no projeto");
    let (lines, ok) = super::plugin::on(dir, "all");
    ui.stop(ok, if ok { "ferramentas ligadas" } else { "alguma ferramenta não ligou" });
    lines.iter().for_each(|l| ui.line(ok || !l.contains("falh"), l));

    // o que o setup gravou (settings, MCP) entra num commit: o worktree dos implementadores nasce do commit
    match crate::base::git::commit_layer(dir, "setup") {
        Ok(Some(sha)) => ui.line(true, &format!("commit {} (preparação setup)", &sha[..sha.len().min(7)])),
        Ok(None) => {}
        Err(e) => ui.line(false, &format!("a configuração não foi commitada ({e}); commite antes da demanda")),
    }

    // projeto novo: a preparação que não exige decisão já fica feita; o primeiro passo do dono é o pedido
    if super::newproject::is_new(dir) {
        let file = ui.choose_instructions_file(dir);
        ui.start("preparando o projeto novo (setup do Matt)");
        match super::newproject::prepare(dir, &file) {
            Ok(done) => {
                ui.stop(true, "projeto novo preparado: o próximo passo é o seu pedido");
                done.iter().for_each(|d| ui.line(true, d));
            }
            Err(e) => {
                ui.stop(false, &format!("não preparei o projeto novo: {e}"));
                ui.outro("setup parado: corrija e rode de novo");
                return 1;
            }
        }
    }

    ui.start("doctor");
    let all = doctor::findings(dir);
    let red: Vec<&Finding> = all.iter().filter(|f| !f.ok && f.level == Level::Required).collect();
    ui.stop(red.is_empty(), &format!("{} obrigatório(s) vermelho(s)", red.len()));
    red.iter().for_each(|f| ui.line(false, &summary(f)));

    ui.outro("pronto: abra uma sessão nova do Claude Code no projeto e siga /fullchico:flow → /fullchico:scan → /fullchico:registry");
    exit_code(&all)
}
