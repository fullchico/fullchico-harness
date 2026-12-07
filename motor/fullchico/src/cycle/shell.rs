//! Destinos de escrita de um comando de terminal, por análise de texto simples e conservadora (best-effort):
//! redireções, `tee`, `sed -i`/`perl -i`, `cp`/`mv`/`install`/`ln`, `touch` de código e `sh -c '...'`.
//! Só devolve o que conseguiu ler com certeza; variável, subshell ou forma que não entende fica de fora
//! (na dúvida não nega: a conferência do `PostToolUse` continua valendo).
use super::guard::resolve_path;
use std::path::{Path, PathBuf};

#[derive(Debug, PartialEq)]
enum Tok {
    Word(String),
    /// Fim de comando: `;`, `&&`, `||`, `|`, `&`, nova linha, parênteses.
    Sep,
    /// Redireção de saída: a próxima palavra é destino.
    Out,
    /// Redireção de entrada, heredoc ou duplicação de descritor: a próxima palavra é ignorada.
    In,
}

/// Remove o corpo dos heredocs (`<<EOF` ... `EOF`): o texto deles não é comando.
fn strip_heredocs(src: &str) -> String {
    let mut out = Vec::new();
    let mut end: Option<String> = None;
    for line in src.lines() {
        if let Some(e) = &end {
            if line.trim() == e {
                end = None;
            }
            continue;
        }
        out.push(line);
        if let Some(i) = line.find("<<").filter(|&i| !line[i..].starts_with("<<<")) {
            let rest = line[i + 2..].trim_start_matches('-').trim_start();
            let word: String = rest.trim_start_matches(['\'', '"']).chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
            if !word.is_empty() {
                end = Some(word);
            }
        }
    }
    out.join("\n")
}

fn tokenize(src: &str) -> Vec<Tok> {
    let chars: Vec<char> = src.chars().collect();
    let (mut toks, mut buf) = (Vec::new(), String::new());
    let (mut has, mut quoted) = (false, false);
    let mut i = 0;
    macro_rules! flush {
        () => {
            if has {
                toks.push(Tok::Word(std::mem::take(&mut buf)));
                has = false;
                quoted = false;
            }
        };
    }
    while i < chars.len() {
        let c = chars[i];
        match c {
            '\\' => {
                if let Some(&n) = chars.get(i + 1) {
                    buf.push(n);
                    has = true;
                    i += 1;
                }
            }
            '\'' => {
                has = true;
                quoted = true;
                i += 1;
                while i < chars.len() && chars[i] != '\'' {
                    buf.push(chars[i]);
                    i += 1;
                }
            }
            '"' => {
                has = true;
                quoted = true;
                i += 1;
                while i < chars.len() && chars[i] != '"' {
                    if chars[i] == '\\' && matches!(chars.get(i + 1), Some('"' | '\\' | '$' | '`')) {
                        i += 1;
                    }
                    buf.push(chars[i]);
                    i += 1;
                }
            }
            ' ' | '\t' => flush!(),
            '\n' | ';' | '|' | '(' | ')' => {
                flush!();
                toks.push(Tok::Sep);
            }
            '&' => {
                if chars.get(i + 1) == Some(&'>') && !has {
                    i += 1; // `&>` e `&>>`
                    continue;
                }
                flush!();
                toks.push(Tok::Sep);
            }
            '>' | '<' => {
                if has && !quoted && buf.chars().all(|d| d.is_ascii_digit()) {
                    buf.clear(); // `2>`, `1>`: o descritor não é argumento
                    has = false;
                }
                flush!();
                let mut out = c == '>';
                while chars.get(i + 1) == Some(&c) {
                    i += 1; // `>>`, `<<`, `<<<`
                }
                if out && matches!(chars.get(i + 1), Some('|')) {
                    i += 1;
                }
                if out && chars.get(i + 1) == Some(&'&') {
                    i += 1;
                    if chars.get(i + 1).is_some_and(|d| d.is_ascii_digit() || *d == '-') {
                        out = false; // `2>&1`: duplica descritor
                    }
                }
                toks.push(if out { Tok::Out } else { Tok::In });
            }
            _ => {
                buf.push(c);
                has = true;
            }
        }
        i += 1;
    }
    if has {
        toks.push(Tok::Word(buf));
    }
    toks
}

/// Os comandos: palavras e destinos de redireção de cada um.
fn commands(src: &str) -> Vec<(Vec<String>, Vec<String>)> {
    let toks = tokenize(&strip_heredocs(src));
    let (mut out, mut words, mut redirs) = (Vec::new(), Vec::new(), Vec::new());
    let mut it = toks.into_iter();
    while let Some(t) = it.next() {
        match t {
            Tok::Word(w) => words.push(w),
            Tok::Out => {
                if let Some(Tok::Word(w)) = it.next() {
                    redirs.push(w);
                }
            }
            Tok::In => {
                it.next();
            }
            Tok::Sep => {
                if !words.is_empty() || !redirs.is_empty() {
                    out.push((std::mem::take(&mut words), std::mem::take(&mut redirs)));
                }
            }
        }
    }
    if !words.is_empty() || !redirs.is_empty() {
        out.push((words, redirs));
    }
    out
}

const CODE_EXT: &[&str] = &[
    "ts", "tsx", "js", "jsx", "mjs", "cjs", "rs", "py", "go", "java", "kt", "rb", "php", "cs", "c", "cc", "cpp", "h", "hpp", "swift",
    "css", "scss", "html", "vue", "svelte", "sh", "sql", "json",
];

fn is_option(a: &str) -> bool {
    a.starts_with('-') && a.len() > 1
}

fn args(words: &[String]) -> Vec<&String> {
    words.iter().skip(1).collect()
}

/// Arquivos de `sed -i` / `perl -i`: os argumentos que não são opção, sem o script (a menos que venha em `-e`/`-f`).
fn in_place_files(words: &[String], script_opts: &[&str]) -> Vec<String> {
    let a = args(words);
    let in_place = a.iter().any(|x| x.starts_with("--in-place") || (is_option(x) && !x.starts_with("--") && x[1..].contains('i')));
    if !in_place {
        return vec![];
    }
    let (mut plain, mut has_script, mut skip) = (Vec::new(), false, false);
    for x in a {
        if std::mem::take(&mut skip) {
            continue;
        }
        if is_option(x) {
            if !x.starts_with("--") && x.chars().last().is_some_and(|l| script_opts.contains(&l.to_string().as_str())) {
                has_script = true;
                skip = true;
            }
        } else if !x.is_empty() {
            plain.push(x.clone());
        }
    }
    if !has_script && !plain.is_empty() {
        plain.remove(0);
    }
    plain
}

/// Destinos de uma simples invocação (`words`), ou o texto de um `sh -c` para analisar de novo.
fn written_by(words: &[String]) -> (Vec<String>, Option<String>) {
    let mut w = words;
    while let Some(first) = w.first() {
        let assign = first.split_once('=').is_some_and(|(k, _)| !k.is_empty() && k.chars().all(|c| c.is_alphanumeric() || c == '_'));
        if assign || matches!(first.as_str(), "sudo" | "env" | "command" | "exec" | "nohup" | "time") {
            w = &w[1..];
        } else {
            break;
        }
    }
    let Some(name) = w.first().map(|n| n.rsplit('/').next().unwrap_or(n).to_string()) else { return (vec![], None) };
    let a = args(w);
    let plain: Vec<String> = a.iter().filter(|x| !is_option(x)).map(|x| x.to_string()).collect();
    match name.as_str() {
        "tee" => (plain, None),
        "sed" => (in_place_files(w, &["e", "f"]), None),
        "perl" => (in_place_files(w, &["e", "E"]), None),
        "cp" | "mv" | "install" | "ln" if !a.iter().any(|x| x.as_str() == "-t" || x.starts_with("--target-directory")) && plain.len() >= 2 => {
            (plain.last().cloned().into_iter().collect(), None)
        }
        "touch" => (plain.into_iter().filter(|p| Path::new(p).extension().and_then(|e| e.to_str()).is_some_and(|e| CODE_EXT.contains(&e))).collect(), None),
        "sh" | "bash" | "zsh" | "dash" => {
            let at = a.iter().position(|x| x.starts_with('-') && !x.starts_with("--") && x.ends_with('c'));
            (vec![], at.and_then(|i| a.get(i + 1)).map(|s| s.to_string()))
        }
        _ => (vec![], None),
    }
}

/// `cd X` com destino literal: o novo diretório; `None` quando não dá para saber.
fn after_cd(cur: Option<&Path>, words: &[String]) -> Option<Option<PathBuf>> {
    if words.first().map(String::as_str) != Some("cd") {
        return None;
    }
    let target = words.get(1).filter(|t| !t.contains(['$', '`', '~']) && t.as_str() != "-" && !is_option(t));
    Some(match (cur, target) {
        (Some(c), Some(t)) => Some(resolve_path(c, t)),
        _ => None,
    })
}

fn collect(src: &str, cwd: Option<PathBuf>, depth: u8, out: &mut Vec<PathBuf>) {
    let mut cur = cwd;
    for (words, redirs) in commands(src) {
        if let Some(next) = after_cd(cur.as_deref(), &words) {
            cur = next;
            continue;
        }
        let (files, inner) = written_by(&words);
        for f in files.into_iter().chain(redirs) {
            // variável, substituição ou `~`: não se sabe o destino
            if f.is_empty() || f.contains(['$', '`']) || f.starts_with('~') {
                continue;
            }
            match &cur {
                Some(c) => out.push(resolve_path(c, &f)),
                None if f.starts_with('/') => out.push(resolve_path(Path::new("/"), &f)),
                None => {}
            }
        }
        if let (Some(script), true) = (inner, depth < 3) {
            collect(&script, cur.clone(), depth + 1, out);
        }
    }
}

/// Os caminhos absolutos que o comando grava (os que a análise conseguiu ler).
pub fn written_paths(command: &str, cwd: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    collect(command, Some(cwd.to_path_buf()), 0, &mut out);
    out
}
