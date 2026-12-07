//! O último estado aprovado: o aceite do dono (`<git-common-dir>/fullchico/registry.json`) e a chave `loop` do mapa
//! (`.claude/fullchico-map.json`, os gates do projeto) só mudam por um comando que o dono aprova no prompt de permissão
//! (`guard::owner_scope`) e por `fullchico setup/install`. Aqui fica o que foi aprovado por último (hashes e o conteúdo para
//! restaurar) em `<git-common-dir>/fullchico/approved.json`. Todo gancho confere o disco contra ele: o que mudou fora do prompt
//! do dono é desfeito e avisado. Sem estado aprovado ainda (projeto novo), o primeiro registro visto vira a base.
//!
//! O que o Git traz não é deriva: se o `loop` do disco é o do mapa versionado no `HEAD` e o `HEAD` andou desde o aprovado
//! (checkout, pull, merge, rebase), ele vira o aprovado e o dono recebe um aviso para conferir; nada é desfeito.
//!
//! Limite dito: nenhum arquivo local é à prova de um agente com terminal; a garantia real é o prompt de permissão do dono.
//! Isto detecta e desfaz a escrita fora dele (inclusive a atrasada, em segundo plano, e a de comando que sai com erro). Dois
//! limites conhecidos: o primeiro estado visto vira a base (um projeto adotado já adulterado), e um comando que escreve um
//! `loop` no mapa e o commita no mesmo comando é igual, de fora, a um `git checkout`: só o aviso ao dono o denuncia.
use crate::base::git;
use crate::base::json::{canonical_hash, write_atomic, write_text_atomic};
use crate::config;
use crate::layers::contract;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

const FILE: &str = "approved.json";

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Approved {
    /// sha256 do aceite (`None` = não existia) e o texto dele, para restaurar.
    pub registry_hash: Option<String>,
    pub registry: Option<String>,
    /// Hash canônico da chave `loop` do mapa (`None` = o mapa não tinha `loop`) e o valor dela, para restaurar.
    pub loop_hash: Option<String>,
    #[serde(rename = "loop")]
    pub loop_value: Option<Value>,
    /// O último mapa legível com o `loop` aprovado: volta se o mapa for apagado ou corrompido.
    #[serde(default)]
    pub map: Option<String>,
    /// O `HEAD` da última conferência: a base para saber se o Git andou desde o `loop` aprovado.
    #[serde(default)]
    pub head: Option<String>,
    /// Tamanho, mtime, ctime e inode do mapa na última conferência: se batem, o mapa nem é lido (o ctime não se falsifica).
    #[serde(default)]
    pub map_stamp: Option<String>,
}

/// O estado de antes de um comando de terminal (a fotografia do `PreToolUse`): o aprovado e o que o disco tinha.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Photo {
    pub approved: Option<Approved>,
    /// sha256 do aceite no disco (`None` = não existia).
    pub registry_hash: Option<String>,
    /// Hash do `loop` do mapa no disco (`None` = sem `loop` ou mapa ilegível).
    pub loop_hash: Option<String>,
}

/// O que um gancho tem a dizer ao dono: o que foi desfeito (bloqueia) e o que só se avisa (o Git mudou o `loop`).
#[derive(Default, Debug)]
pub struct Notice {
    pub undone: Option<String>,
    pub info: Option<String>,
}

enum Loaded {
    Missing,
    Corrupt,
    Ok(Approved),
}

/// O mapa no disco: ausente, ilegível (ou fora de objeto) ou lido (texto e valor do `loop`, se tem).
enum MapState {
    Absent,
    Unreadable,
    Read { text: String, loop_value: Option<Value> },
}

fn sha(text: &str) -> String {
    Sha256::digest(text.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

fn file_of(root: &Path) -> Option<PathBuf> {
    contract::path(root, FILE)
}

fn registry_path(root: &Path) -> Option<PathBuf> {
    contract::path(root, contract::ACCEPT_FILE)
}

fn registry_text(root: &Path) -> Option<String> {
    registry_path(root).and_then(|p| std::fs::read(p).ok()).map(|b| String::from_utf8_lossy(&b).into_owned())
}

fn map_state(root: &Path) -> MapState {
    let text = match std::fs::read_to_string(config::path(root)) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return MapState::Absent,
        Err(_) => return MapState::Unreadable,
    };
    match serde_json::from_str::<Value>(&text) {
        Ok(Value::Object(m)) => MapState::Read { loop_value: m.get("loop").cloned(), text },
        _ => MapState::Unreadable,
    }
}

/// Tamanho, mtime, ctime e inode do mapa (`None` = não existe).
fn map_stamp(root: &Path) -> Option<String> {
    use std::os::unix::fs::MetadataExt;
    let m = std::fs::metadata(config::path(root)).ok()?;
    Some(format!("{}:{}.{}:{}.{}:{}", m.len(), m.mtime(), m.mtime_nsec(), m.ctime(), m.ctime_nsec(), m.ino()))
}

fn load(path: &Path) -> Loaded {
    match std::fs::read_to_string(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Loaded::Missing,
        Err(_) => Loaded::Corrupt,
        Ok(t) => serde_json::from_str(&t).map_or(Loaded::Corrupt, Loaded::Ok),
    }
}

/// Grava o estado aprovado de forma atômica (temporário + `rename`): ganchos paralelos nunca veem o arquivo pela metade.
fn save(path: &Path, a: &Approved) {
    if let Ok(doc) = serde_json::to_value(a) {
        let _ = write_atomic(path, &doc);
    }
}

/// O estado aprovado gravado, se está inteiro.
pub fn current(root: &Path) -> Option<Approved> {
    match load(&file_of(root)?) {
        Loaded::Ok(a) => Some(a),
        _ => None,
    }
}

/// A raiz onde o estado aprovado vale: a do worktree principal (os worktrees dos implementadores têm cópias do mapa).
pub fn root_of(payload: &Value) -> Option<PathBuf> {
    let cwd = PathBuf::from(payload.get("cwd")?.as_str()?);
    let root = crate::base::marks::state_root(&cwd)?;
    Some(crate::base::git::main_worktree(&root).unwrap_or(root))
}

/// O `HEAD` de agora, lido dos arquivos do Git (sem processo) ou, se não der, pelo `git`.
fn head_now(root: &Path) -> Option<String> {
    git::common_dir(root).and_then(|c| git::common_head(&c)).or_else(|| git::head(root))
}

/// A fotografia do `PreToolUse` de um comando de terminal: o aprovado e o que o disco tem antes dele.
pub fn photo(root: &Path) -> Photo {
    let approved = current(root);
    let registry_hash = registry_text(root).as_deref().map(sha);
    let stamp = map_stamp(root);
    let loop_hash = match (&approved, &stamp) {
        (Some(a), Some(s)) if a.map_stamp.as_ref() == Some(s) => a.loop_hash.clone(),
        _ => match map_state(root) {
            MapState::Read { loop_value, .. } => loop_value.as_ref().map(canonical_hash),
            _ => None,
        },
    };
    Photo { approved, registry_hash, loop_hash }
}

/// O que é adotado como aprovado agora: o aceite e/ou o `loop`. Sem estado aprovado ainda, tudo vira a base. Com ele, só o
/// que `scope` cobre, e só o que mudou desde a fotografia do `PreToolUse` (`photo`): a deriva antiga do disco não se abençoa.
fn adopt(root: &Path, scope: super::guard::Scope, photo: Option<&Photo>) {
    let Some(path) = file_of(root) else { return };
    let prior = current(root);
    let first = prior.is_none();
    let mut ap = prior.clone().unwrap_or_default();
    let registry = registry_text(root);
    let registry_now = registry.as_deref().map(sha);
    if first || (scope.registry && photo.is_none_or(|p| registry_now != p.registry_hash)) {
        ap.registry_hash = registry_now;
        ap.registry = registry;
    }
    if let MapState::Read { text, loop_value } = map_state(root) {
        let loop_hash = loop_value.as_ref().map(canonical_hash);
        if first || (scope.gates && photo.is_none_or(|p| loop_hash != p.loop_hash)) {
            ap.loop_hash = loop_hash;
            ap.loop_value = loop_value;
            ap.map = Some(text);
            ap.map_stamp = map_stamp(root);
        }
    }
    if first || ap.head.is_none() {
        ap.head = head_now(root);
    }
    if prior.as_ref() != Some(&ap) {
        save(&path, &ap);
    }
}

/// O disco de agora vira o estado aprovado, inteiro (a base de um projeto novo).
pub fn bless(root: &Path) {
    adopt(root, super::guard::Scope { registry: true, gates: true }, None);
}

/// A instalação só adota o PRIMEIRO registro (projeto novo, sem aceite aprovado): nunca abençoa a mudança de um já aprovado.
fn adopt_first_registry(root: &Path) {
    let (Some(path), Some(mut a)) = (file_of(root), current(root)) else { return };
    if let (None, Some(text)) = (&a.registry, registry_text(root)) {
        a.registry_hash = Some(sha(&text));
        a.registry = Some(text);
        save(&path, &a);
    }
}

/// Os campos que dão autoridade (o que se restaura) são os mesmos?
fn same_authority(a: &Approved, b: &Approved) -> bool {
    (&a.registry_hash, &a.registry, &a.loop_hash, &a.loop_value) == (&b.registry_hash, &b.registry, &b.loop_hash, &b.loop_value)
}

/// O que conferir e desfazer depois de um comando de terminal (sucesso ou falha). Comando que o dono aprovou no prompt
/// (`owner_scope`) muda só o que ele cobre; instalação adota só o primeiro registro; o resto é conferido. `photo` é o estado de
/// antes do comando: se o comando mexeu no próprio `approved.json` (ou o apagou), o aprovado volta dele.
pub fn after_command(root: &Path, command: &str, photo: Option<&Photo>) -> Notice {
    let mut changed: Vec<(&str, bool)> = vec![];
    if let (Some(path), Some(before)) = (file_of(root), photo.and_then(|p| p.approved.as_ref())) {
        let now = current(root);
        if now.as_ref().is_none_or(|n| !same_authority(n, before)) {
            let mut a = now.unwrap_or_else(|| before.clone());
            (a.registry_hash, a.registry, a.loop_hash, a.loop_value) = (before.registry_hash.clone(), before.registry.clone(), before.loop_hash.clone(), before.loop_value.clone());
            save(&path, &a);
            changed.push(("o estado aprovado (fullchico/approved.json)", true));
        }
    }
    if let Some(scope) = super::guard::owner_scope(command) {
        adopt(root, scope, photo);
    } else if super::guard::is_install(command) {
        adopt_first_registry(root);
    }
    enforce_with(root, photo, changed)
}

const LIMIT: &str = "O aceite do registro e os gates (`loop` do mapa) só mudam por `fullchico registry --save`, `fullchico loop add|remove` ou `fullchico apply` que o dono aprova no prompt de permissão; nenhum arquivo local é à prova de um agente com terminal, a garantia é esse prompt.";

/// Confere o disco contra o último aprovado e desfaz a diferença. Sem estado aprovado, o disco de agora vira a base.
pub fn enforce(root: &Path) -> Notice {
    enforce_with(root, None, vec![])
}

fn enforce_with(root: &Path, photo: Option<&Photo>, mut changed: Vec<(&str, bool)>) -> Notice {
    let mut notice = Notice::default();
    let Some(path) = file_of(root) else { return notice };
    let mut ap = match (load(&path), photo.and_then(|p| p.approved.as_ref())) {
        (Loaded::Ok(a), _) => a,
        (_, Some(f)) => {
            save(&path, f);
            f.clone()
        }
        (_, None) => {
            bless(root);
            return notice;
        }
    };
    let mut dirty = false;
    // o aceite
    let on_disk = registry_text(root);
    if on_disk.as_deref().map(sha) != ap.registry_hash {
        let restored = registry_path(root).is_some_and(|p| match &ap.registry {
            Some(text) => write_text_atomic(&p, text).is_ok(),
            None => std::fs::remove_file(p).is_ok(),
        });
        changed.push(("o aceite do registro (fullchico/registry.json)", restored));
    }
    // os gates: o mapa só é lido se o carimbo dele mudou desde a última conferência
    let stamp = map_stamp(root);
    if stamp.is_none() || stamp != ap.map_stamp {
        match map_state(root) {
            MapState::Read { text, loop_value } => {
                let loop_hash = loop_value.as_ref().map(canonical_hash);
                if loop_hash != ap.loop_hash {
                    if let Some(commit) = loop_from_git(root, &ap, &loop_hash) {
                        notice.info = Some(format!("Ciclo Matt — o `loop` do mapa (.claude/fullchico-map.json) mudou pelo Git (commit {commit}): é o do mapa versionado no HEAD, então o adotei como os gates aprovados e não desfiz nada. Confira se é o que você espera (`git log -p -- .claude/fullchico-map.json`)."));
                        (ap.loop_hash, ap.loop_value, ap.map, ap.map_stamp) = (loop_hash, loop_value, Some(text), stamp);
                    } else {
                        let new_text = restore_loop(&text, &ap);
                        let restored = new_text.as_deref().is_some_and(|t| write_text_atomic(&config::path(root), t).is_ok());
                        changed.push(("o `loop` do mapa (.claude/fullchico-map.json)", restored));
                        if restored {
                            (ap.map, ap.map_stamp) = (new_text, map_stamp(root));
                        }
                    }
                    dirty = true;
                } else if ap.map.as_deref() != Some(text.as_str()) || ap.map_stamp != stamp {
                    (ap.map, ap.map_stamp) = (Some(text), stamp); // o resto do mapa muda livre: guarda o último mapa bom
                    dirty = true;
                }
            }
            state @ (MapState::Absent | MapState::Unreadable) => {
                let broken = matches!(state, MapState::Unreadable) || ap.loop_hash.is_some();
                if broken && ap.map.is_some() {
                    let restored = ap.map.as_deref().is_some_and(|t| write_text_atomic(&config::path(root), t).is_ok());
                    changed.push(("o mapa (.claude/fullchico-map.json), onde ficam os gates", restored));
                    if restored {
                        ap.map_stamp = map_stamp(root);
                        dirty = true;
                    }
                }
            }
        }
    }
    // o HEAD acompanha: a próxima mudança do `loop` só vale como do Git se o HEAD andar depois desta conferência
    if let Some(head) = head_now(root).filter(|h| ap.head.as_ref() != Some(h)) {
        ap.head = Some(head);
        dirty = true;
    }
    if dirty {
        save(&path, &ap);
    }
    if !changed.is_empty() {
        let what: Vec<&str> = changed.iter().map(|(w, _)| *w).collect();
        let undo = if changed.iter().all(|(_, ok)| *ok) { "Desfiz a escrita" } else { "Não consegui desfazer toda a escrita (restaure à mão)" };
        notice.undone = Some(format!("Ciclo Matt — {} foi alterado fora do prompt do dono. {undo}. {LIMIT}", what.join(" e ")));
    }
    notice
}

/// O `loop` do disco é o do mapa versionado no `HEAD` e o `HEAD` andou desde o aprovado? Devolve o commit (curto).
fn loop_from_git(root: &Path, ap: &Approved, disk_loop: &Option<String>) -> Option<String> {
    let old = ap.head.as_deref()?;
    let now = head_now(root)?;
    if now == old {
        return None;
    }
    let versioned: Value = serde_json::from_str(&git::show(root, "HEAD", config::FILE)?).ok()?;
    (&versioned.as_object()?.get("loop").map(canonical_hash) == disk_loop).then(|| now.chars().take(7).collect())
}

/// O texto do mapa de agora com o `loop` aprovado de volta. Só o `loop` mudou: os bytes aprovados voltam como estavam. Mudou mais
/// alguma coisa: só o texto do `loop` é trocado pelo aprovado (com a formatação dele) e o resto fica como está.
fn restore_loop(text: &str, ap: &Approved) -> Option<String> {
    let current: Value = serde_json::from_str(text).ok()?;
    if let Some(approved_text) = ap.map.as_deref() {
        let approved_doc: Option<Value> = serde_json::from_str(approved_text).ok();
        let approved_ok = approved_doc.as_ref().is_some_and(|d| d.get("loop").map(canonical_hash) == ap.loop_hash);
        let rest = |v: &Value| v.as_object().map(|m| m.iter().filter(|(k, _)| *k != "loop").map(|(k, v)| (k.clone(), v.clone())).collect::<std::collections::BTreeMap<_, _>>());
        if approved_ok && approved_doc.as_ref().map(rest) == Some(rest(&current)) {
            return Some(approved_text.to_string());
        }
        if let (true, Some(a), Some(b)) = (approved_ok, loop_span(text), loop_span(approved_text)) {
            let spliced = format!("{}{}{}", &text[..a.0], &approved_text[b.0..b.1], &text[a.1..]);
            if serde_json::from_str::<Value>(&spliced).ok().and_then(|d| d.get("loop").map(canonical_hash)) == ap.loop_hash {
                return Some(spliced);
            }
        }
    }
    // sem texto aprovado aproveitável: reescreve a chave pelo valor (reformata o mapa)
    let mut doc = current;
    match &ap.loop_value {
        Some(v) => doc["loop"] = v.clone(),
        None => {
            doc.as_object_mut().map(|m| m.remove("loop"));
        }
    }
    serde_json::to_string_pretty(&doc).ok().map(|t| t + "\n")
}

/// O fim da string JSON que começa em `i` (aspas incluídas), em bytes.
fn string_end(b: &[u8], mut i: usize) -> usize {
    i += 1;
    while i < b.len() && b[i] != b'"' {
        i += if b[i] == b'\\' { 2 } else { 1 };
    }
    (i + 1).min(b.len())
}

/// O fim do valor JSON que começa em `i` (objeto, lista, string ou literal), em bytes.
fn value_end(b: &[u8], i: usize) -> usize {
    match b.get(i) {
        Some(b'"') => string_end(b, i),
        Some(b'{' | b'[') => {
            let (mut depth, mut j) = (0usize, i);
            while j < b.len() {
                match b[j] {
                    b'"' => j = string_end(b, j) - 1,
                    b'{' | b'[' => depth += 1,
                    b'}' | b']' => {
                        depth -= 1;
                        if depth == 0 {
                            return j + 1;
                        }
                    }
                    _ => {}
                }
                j += 1;
            }
            b.len()
        }
        _ => b[i..].iter().position(|c| matches!(c, b',' | b'}' | b']') || c.is_ascii_whitespace()).map_or(b.len(), |p| i + p),
    }
}

/// Onde, no texto de um mapa, está o valor da chave `loop` de nível superior (início e fim, em bytes).
fn loop_span(text: &str) -> Option<(usize, usize)> {
    let b = text.as_bytes();
    let skip_ws = |mut i: usize| {
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }
        i
    };
    let (mut i, mut depth) = (0, 0usize);
    while i < b.len() {
        match b[i] {
            b'{' | b'[' => {
                depth += 1;
                i += 1;
            }
            b'}' | b']' => {
                depth = depth.saturating_sub(1);
                i += 1;
            }
            b'"' => {
                let end = string_end(b, i);
                let colon = skip_ws(end);
                if depth == 1 && b.get(colon) == Some(&b':') && text.get(i + 1..end - 1) == Some("loop") {
                    let start = skip_ws(colon + 1);
                    return Some((start, value_end(b, start)));
                }
                i = end;
            }
            _ => i += 1,
        }
    }
    None
}
