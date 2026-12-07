//! Separa um comando de terminal em comandos simples e palavras, ao modo do shell: aspas simples e duplas, escape com `\`,
//! comentário (`#` no começo de palavra, fora de aspas), `;` `|` `&` `\n` `(` `)` como separadores, corpo de heredoc pulado e a
//! substituição `$(…)`/`` `…` `` tratada como comando também. Não executa nada nem expande variável: só diz o que é palavra.

/// Uma palavra do comando, sem as aspas. `dynamic`: começa por uma expansão (`$F`, `${F}`, `$(…)`, `` `…` ``) fora de aspas simples,
/// então o que ela vira só se sabe ao rodar.
#[derive(Clone, Debug, PartialEq)]
pub struct Word {
    pub text: String,
    pub dynamic: bool,
}

const MAX_DEPTH: usize = 6;

/// Os comandos simples de `command`, na ordem, inclusive os de dentro de `$(…)` e crases (cada um é uma lista de palavras).
pub fn commands(command: &str) -> Vec<Vec<Word>> {
    let mut out = vec![];
    parse(command, 0, &mut out);
    out
}

fn is_name(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Lê de `chars[i..]` até o `)` que fecha um `$(` (já consumido), respeitando aspas e aninhamento; devolve o miolo e o índice depois do `)`.
fn until_close_paren(chars: &[char], mut i: usize) -> (String, usize) {
    let (mut depth, start) = (1usize, i);
    let mut quote: Option<char> = None;
    while i < chars.len() {
        let c = chars[i];
        match (quote, c) {
            (None, '\\') => i += 1,
            (Some('"'), '\\') => i += 1,
            (None, '\'' | '"') => quote = Some(c),
            (Some(q), c) if c == q => quote = None,
            (None, '(') => depth += 1,
            (None, ')') => {
                depth -= 1;
                if depth == 0 {
                    return (chars[start..i].iter().collect(), i + 1);
                }
            }
            _ => {}
        }
        i += 1;
    }
    (chars[start..].iter().collect(), chars.len())
}

#[allow(unused_assignments)]
fn parse(src: &str, depth: usize, out: &mut Vec<Vec<Word>>) {
    if depth > MAX_DEPTH {
        return;
    }
    let chars: Vec<char> = src.chars().collect();
    let mut i = 0;
    let (mut words, mut cur): (Vec<Word>, String) = (vec![], String::new());
    let (mut in_word, mut dynamic) = (false, false);
    let mut heredocs: Vec<(String, bool)> = vec![];
    macro_rules! end_word {
        () => {
            if in_word {
                words.push(Word { text: std::mem::take(&mut cur), dynamic });
            }
            in_word = false;
            dynamic = false;
        };
    }
    macro_rules! end_command {
        () => {
            end_word!();
            if !words.is_empty() {
                out.push(std::mem::take(&mut words));
            }
        };
    }
    macro_rules! start_word {
        ($dyn:expr) => {
            if !in_word {
                in_word = true;
                dynamic = $dyn;
            }
        };
    }
    while i < chars.len() {
        let c = chars[i];
        match c {
            ' ' | '\t' | '\r' => {
                end_word!();
                i += 1;
            }
            '\n' => {
                end_command!();
                i += 1;
                // o corpo de cada heredoc pendente vai até a linha só com o delimitador
                for (delim, strip) in std::mem::take(&mut heredocs) {
                    while i < chars.len() {
                        let end = chars[i..].iter().position(|&c| c == '\n').map_or(chars.len(), |p| i + p);
                        let line: String = chars[i..end].iter().collect();
                        i = (end + 1).min(chars.len());
                        let line = if strip { line.trim_start_matches('\t').to_string() } else { line };
                        if line == delim {
                            break;
                        }
                    }
                }
            }
            ';' | '|' | '&' | '(' | ')' => {
                end_command!();
                i += 1;
            }
            '#' if !in_word => {
                while i < chars.len() && chars[i] != '\n' {
                    i += 1;
                }
            }
            '\\' => {
                start_word!(false);
                match chars.get(i + 1) {
                    Some('\n') => {}
                    Some(&n) => cur.push(n),
                    None => {}
                }
                i += 2;
            }
            '\'' => {
                start_word!(false);
                i += 1;
                while i < chars.len() && chars[i] != '\'' {
                    cur.push(chars[i]);
                    i += 1;
                }
                i += 1;
            }
            '"' => {
                start_word!(false);
                i += 1;
                while i < chars.len() && chars[i] != '"' {
                    match chars[i] {
                        '\\' if i + 1 < chars.len() => {
                            if !matches!(chars[i + 1], '"' | '\\' | '$' | '`' | '\n') {
                                cur.push('\\');
                            }
                            if chars[i + 1] != '\n' {
                                cur.push(chars[i + 1]);
                            }
                            i += 2;
                        }
                        '$' if chars.get(i + 1) == Some(&'(') => {
                            let (inner, next) = until_close_paren(&chars, i + 2);
                            if cur.is_empty() {
                                dynamic = true;
                            }
                            cur.push_str(&format!("$({inner})"));
                            parse(&inner, depth + 1, out);
                            i = next;
                        }
                        '$' | '`' => {
                            if cur.is_empty() {
                                dynamic = true;
                            }
                            if chars[i] == '`' {
                                let end = chars[i + 1..].iter().position(|&c| c == '`').map_or(chars.len(), |p| i + 1 + p);
                                let inner: String = chars[i + 1..end].iter().collect();
                                cur.push_str(&format!("`{inner}`"));
                                parse(&inner, depth + 1, out);
                                i = (end + 1).min(chars.len());
                            } else {
                                cur.push('$');
                                i += 1;
                            }
                        }
                        ch => {
                            cur.push(ch);
                            i += 1;
                        }
                    }
                }
                i += 1;
            }
            '$' => {
                start_word!(true);
                match chars.get(i + 1) {
                    Some('(') => {
                        let (inner, next) = until_close_paren(&chars, i + 2);
                        cur.push_str(&format!("$({inner})"));
                        parse(&inner, depth + 1, out);
                        i = next;
                    }
                    Some('{') => {
                        let end = chars[i..].iter().position(|&c| c == '}').map_or(chars.len(), |p| i + p + 1);
                        cur.extend(&chars[i..end]);
                        i = end;
                    }
                    _ => {
                        cur.push('$');
                        i += 1;
                        while i < chars.len() && is_name(chars[i]) {
                            cur.push(chars[i]);
                            i += 1;
                        }
                    }
                }
            }
            '`' => {
                start_word!(true);
                let end = chars[i + 1..].iter().position(|&c| c == '`').map_or(chars.len(), |p| i + 1 + p);
                let inner: String = chars[i + 1..end].iter().collect();
                cur.push_str(&format!("`{inner}`"));
                parse(&inner, depth + 1, out);
                i = (end + 1).min(chars.len());
            }
            '<' if chars.get(i + 1) == Some(&'<') && chars.get(i + 2) != Some(&'<') => {
                end_word!();
                i += 2;
                let strip = chars.get(i) == Some(&'-');
                if strip {
                    i += 1;
                }
                while matches!(chars.get(i), Some(' ' | '\t')) {
                    i += 1;
                }
                let mut delim = String::new();
                while i < chars.len() && !chars[i].is_whitespace() && !";|&()<>".contains(chars[i]) {
                    if !matches!(chars[i], '\'' | '"' | '\\') {
                        delim.push(chars[i]);
                    }
                    i += 1;
                }
                heredocs.push((delim, strip));
            }
            _ => {
                start_word!(false);
                cur.push(c);
                i += 1;
            }
        }
    }
    end_command!();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(c: &str) -> Vec<Vec<String>> {
        commands(c).into_iter().map(|w| w.into_iter().map(|w| w.text).collect()).collect()
    }

    #[test]
    fn splits_quotes_comments_and_heredocs() {
        assert_eq!(texts("git commit -m \"apply x\""), vec![vec!["git", "commit", "-m", "apply x"]]);
        assert_eq!(texts("a b # c d\ne"), vec![vec!["a", "b"], vec!["e"]]);
        assert_eq!(texts("cat <<'E'\n'\nE\nfullchico apply"), vec![vec!["cat"], vec!["fullchico", "apply"]]);
        assert_eq!(texts("echo \"a # b\" && ls"), vec![vec!["echo", "a # b"], vec!["ls"]]);
        assert_eq!(texts("echo $(fullchico apply)").len(), 2);
        assert!(commands("$F apply")[0][0].dynamic && !commands("'$F' apply")[0][0].dynamic);
    }
}
