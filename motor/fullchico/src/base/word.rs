//! Casamento por palavra inteira: infra comum, sem dependência de ninguém.

/// As palavras do texto em minúsculas (qualquer coisa que não seja letra ou dígito separa).
pub(crate) fn words(text: &str) -> Vec<String> {
    text.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(String::from).collect()
}

/// O texto tem `word` como palavra inteira (`dev` não casa "development").
pub(crate) fn has_word(text: &str, word: &str) -> bool {
    words(text).iter().any(|w| w == word)
}
