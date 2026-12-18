//! Toda skill do plugin é só do dono: sem `disable-model-invocation: true` o Claude a carregaria sozinho e o contexto não ficaria limpo.
use std::fs;
use std::path::Path;

#[test]
fn every_skill_is_invoked_only_by_the_owner() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins/fullchico/skills");
    let mut names = vec![];
    for e in fs::read_dir(&dir).unwrap().filter_map(|e| e.ok()) {
        let file = e.path().join("SKILL.md");
        if !file.is_file() {
            continue;
        }
        let text = fs::read_to_string(&file).unwrap();
        let front = text.strip_prefix("---\n").and_then(|t| t.split("\n---").next()).unwrap_or_default();
        assert!(front.lines().any(|l| l.trim() == "disable-model-invocation: true"), "{} sem disable-model-invocation: true", e.file_name().to_string_lossy());
        names.push(e.file_name().to_string_lossy().to_string());
    }
    assert!(["f", "fullchico", "init", "doctor"].iter().all(|n| names.contains(&n.to_string())), "{names:?}");
}
