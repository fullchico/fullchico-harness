//! `fullchico private-check <pasta> <arquivo de termos>`: confere o que vai a público contra caminho de pasta pessoal,
//! e-mail pessoal e a lista de termos privados. Sai 1 se achar algo (usado pelo `tools/export-public`).
use std::path::Path;

/// Nomes falsos que os testes do guardrail de exposição usam de propósito; qualquer outro nome de pasta pessoal é barrado.
const FAKE: [&str; 6] = ["x", "fulano", "maria", "joao", "profile", "nome"];
const MAIL_HOSTS: [&str; 5] = ["gmail", "hotmail", "outlook", "yahoo", "icloud"];

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Há `/Users/<nome>` ou `/home/<nome>` com um nome que não é dos falsos?
fn real_home(text: &str) -> bool {
    ["/Users/", "/home/"].iter().any(|prefix| {
        text.match_indices(prefix).any(|(i, _)| {
            let rest = &text[i + prefix.len()..];
            if !rest.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) {
                return false;
            }
            let name: String = rest.chars().take_while(|c| is_word(*c) || *c == '.' || *c == '-').collect();
            !FAKE.contains(&name.trim_end_matches('.').to_lowercase().as_str())
        })
    })
}

/// Há um e-mail num dos provedores pessoais (`MAIL_HOSTS`)?
fn personal_mail(text: &str) -> bool {
    let low = text.to_lowercase();
    low.match_indices('@').any(|(i, _)| {
        let before = low[..i].chars().next_back().is_some_and(|c| is_word(c) || ".+-".contains(c));
        let after = &low[i + 1..];
        before
            && MAIL_HOSTS.iter().any(|h| after.strip_prefix(h).and_then(|r| r.strip_prefix('.')).is_some_and(|r| r.chars().next().is_some_and(is_word)))
    })
}

/// Os arquivos da pasta, sem seguir link de pasta (como o `os.walk`); pasta ilegível vai para `unread`.
fn walk(dir: &Path, out: &mut Vec<std::path::PathBuf>, unread: &mut Vec<std::path::PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        unread.push(dir.to_path_buf());
        return;
    };
    for e in rd {
        let Ok(e) = e else {
            unread.push(dir.to_path_buf());
            continue;
        };
        if e.file_name() == ".git" {
            continue; // pasta do repositório, ou o arquivo `.git` de um worktree
        }
        match e.file_type() {
            Ok(t) if t.is_dir() => walk(&e.path(), out, unread),
            Ok(t) if t.is_symlink() && e.path().is_dir() => {} // link de pasta: não desce
            Ok(_) => out.push(e.path()),
            Err(_) => unread.push(e.path()),
        }
    }
}

/// Os achados (`<caminho>: <motivo>`), em ordem e sem repetição.
pub(crate) fn check(dest: &Path, terms: &[String]) -> Vec<String> {
    let (mut files, mut unread) = (vec![], vec![]);
    walk(dest, &mut files, &mut unread);
    let mut found = std::collections::BTreeSet::new();
    let rel_of = |f: &Path| f.strip_prefix(dest).unwrap_or(f).to_string_lossy().into_owned();
    for f in unread {
        found.insert(format!("{}: não consegui ler (nada sai sem ser conferido)", rel_of(&f)));
    }
    for f in files {
        let rel = rel_of(&f);
        let Ok(bytes) = std::fs::read(&f) else {
            found.insert(format!("{rel}: não consegui ler (nada sai sem ser conferido)"));
            continue;
        };
        let text = String::from_utf8_lossy(&bytes).into_owned();
        let low = format!("{rel}\n{text}").to_lowercase();
        if terms.iter().any(|t| low.contains(t.as_str())) {
            found.insert(format!("{rel}: termo privado"));
        }
        if real_home(&text) || personal_mail(&text) {
            found.insert(format!("{rel}: caminho ou e-mail pessoal"));
        }
    }
    found.into_iter().collect()
}

pub fn run(args: &[String]) -> i32 {
    let [dest, terms_file] = args else {
        eprintln!("uso: fullchico private-check <pasta> <arquivo de termos>");
        return 2;
    };
    let Ok(text) = std::fs::read_to_string(terms_file) else {
        eprintln!("private-check: não li {terms_file}");
        return 2;
    };
    if !Path::new(dest).is_dir() {
        eprintln!("private-check: {dest} não é uma pasta; nada foi conferido");
        return 2;
    }
    // comentário só com `#` no começo da linha crua (uma linha recuada com `#` é termo)
    let terms: Vec<String> = text.lines().filter(|l| !l.starts_with('#')).map(str::trim).filter(|t| !t.is_empty()).map(str::to_lowercase).collect();
    let found = check(Path::new(dest), &terms);
    for f in &found {
        eprintln!("  {f}");
    }
    if found.is_empty() {
        0
    } else {
        eprintln!("export-public: conteúdo pessoal no que iria a público.");
        1
    }
}
