use crate::{OPERATIONS, validate};
use std::fmt::Write;
use std::path::Path;

const GUARDS: &str = "tests/operation_schema/candidate_guards.jsonl";

/// Generate or check the checked-in guard proposal history. It is append-only;
/// a changed historical row is never quietly rewritten by the generator.
pub fn surfaces(root: &Path, write: bool) -> Result<String, String> {
    validate(OPERATIONS)?;
    crate::core_typed::validate()?;
    if !write {
        crate::contributions::check(root)?;
    }
    let mut guards = String::new();
    for d in OPERATIONS {
        // Keep the historical candidate rows verbatim. Their old adapter and
        // documentation paths identify the original witnesses, not current APIs.
        writeln!(
            guards,
            "{}",
            serde_json::json!({
                "id": d.id, "revision": 1, "legacy_registration": (!d.legacy.is_empty()).then_some(d.legacy),
                "state": "candidate", "owner_lane": d.owner,
                "c_symbol": format!("bela_schema_v1_{}", d.name),
                "c_probe": format!("tests/operation_schema/c/client.c#test_{}", d.name),
                "python_probe": format!("docs/native/operations/{}.md#executable-example", d.name),
            })
        )
        .unwrap();
    }
    let manifest_path = root.join(GUARDS);
    let previous = match std::fs::read_to_string(&manifest_path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(format!("{GUARDS}: {e}")),
    };
    if !guards.starts_with(&previous) || (!previous.is_empty() && !previous.ends_with('\n')) {
        return Err(format!(
            "{GUARDS}: candidate rows must not be edited, reordered or removed"
        ));
    }
    if previous != guards {
        if !write {
            return Err(format!("stale generated artifact: {GUARDS}"));
        }
        std::fs::create_dir_all(manifest_path.parent().expect("guard directory"))
            .map_err(|e| format!("{GUARDS}: {e}"))?;
        std::fs::write(manifest_path, guards).map_err(|e| format!("{GUARDS}: {e}"))?;
    }
    Ok("operation schema guard proposals are current\n".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guard_generation_cannot_rewrite_an_existing_row() {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("bela-schema-{}-{stamp}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let path = root.join(GUARDS);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "{\"state\":\"candidate\",\"id\":\"a.prior\"}\n").unwrap();
        let prior = std::fs::read(&path).unwrap();
        assert!(
            surfaces(&root, true)
                .unwrap_err()
                .contains("must not be edited")
        );
        assert_eq!(std::fs::read(&path).unwrap(), prior);
        std::fs::remove_dir_all(root).unwrap();
    }
}
