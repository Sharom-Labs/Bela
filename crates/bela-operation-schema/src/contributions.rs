//! Admission checks for the shared (not standalone pilot) registration table.
use crate::{Evidence, Registration, RegistrationConditions, Shard};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

const BASELINE: &str = include_str!("../../../tests/operation_schema/legacy-registrations.tsv");
const RETIRED_PYTHON_WITNESSES: &str = include_str!("retired_python_witnesses.tsv");
const STUB: &str = "NEW_OP_SMOKE_ONLY";

fn test_file(root: &Path, path: PathBuf, declaration: &str, rust: bool) -> Result<(), String> {
    let text = std::fs::read_to_string(root.join(&path))
        .map_err(|err| format!("{}: missing operation test: {err}", path.display()))?;
    let mut rust_test_attribute = false;
    let found = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .any(|line| {
            if line.starts_with(declaration) && (!rust || rust_test_attribute) {
                return true;
            }
            rust_test_attribute = line == "#[test]";
            false
        });
    if text.contains(STUB) || !found {
        return Err(format!(
            "{}: replace the generated smoke test with a behavioral test ({declaration})",
            path.display()
        ));
    }
    Ok(())
}

fn check_contribution(
    root: &Path,
    row: &Registration,
    id: &str,
    retired_python: &BTreeSet<&str>,
) -> Result<(), String> {
    if !id.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
        || !id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
    {
        return Err(format!("{}: invalid contribution ID {id:?}", row.qualified));
    }
    if !matches!(row.side_conditions, RegistrationConditions::Classified(s) if !s.trim().is_empty())
    {
        return Err(format!(
            "{}: classify the operation's side conditions",
            row.qualified
        ));
    }
    // No shared-registration checker has provenance in the mutation audit.
    // Do not accept a claimed checker name, link, or flag as authorities.
    if matches!(row.evidence, Some(Evidence::Checked | Evidence::Proved)) {
        return Err(format!(
            "{}: checked/proved requires a mutation-audited checker; no shared-registration checker is admitted",
            row.qualified
        ));
    }
    // A family may keep its behavior checks together. Each row still needs
    // its own named behavioral test in each language; a grouped file does
    // not waive either check, and an existing dedicated test takes precedence.
    let test_path = |prefix: &str, suffix: &str| {
        let dedicated = PathBuf::from(format!("{prefix}{id}{suffix}"));
        let group = row.group;
        if !root.join(&dedicated).exists()
            && !group.is_empty()
            && group
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_')
        {
            let grouped = PathBuf::from(format!("{prefix}{group}{suffix}"));
            if root.join(&grouped).exists() {
                return grouped;
            }
        }
        dedicated
    };
    test_file(
        root,
        test_path("crates/bela-native/src/unit_tests/contributed/", ".rs"),
        &format!("fn test_{id}()"),
        true,
    )?;
    // There is no longer a native Python facade to exercise. The exact rows
    // whose historical Python witnesses used that facade retain their Rust
    // witnesses and admission checks. This is not a prefix or group exception.
    if retired_python.contains(format!("{id}\t{}\t{}", row.qualified, row.name).as_str()) {
        return Ok(());
    }
    test_file(
        root,
        test_path("tests/py/native_ops/test_", ".py"),
        &format!("def test_{id}()"),
        false,
    )
}

fn check_rows<'a>(
    root: &Path,
    rows: impl IntoIterator<Item = &'a Registration>,
    retired_python: &BTreeSet<&str>,
) -> Result<(), String> {
    let mut legacy = BTreeMap::new();
    for line in BASELINE.lines().filter(|line| !line.starts_with('#')) {
        *legacy.entry(line).or_insert(0usize) += 1;
    }
    let mut contributions = BTreeSet::new();
    for row in rows {
        if let Some(id) = row.contribution {
            if !contributions.insert(id) {
                return Err(format!(
                    "{}: duplicate contribution ID {id:?}",
                    row.qualified
                ));
            }
            check_contribution(root, row, id, retired_python)?;
        } else {
            let key = format!(
                "{}\t{}\t{}",
                row.qualified,
                row.name,
                row.receiver.unwrap_or("-")
            );
            match legacy.get_mut(key.as_str()) {
                Some(count) if *count > 0 => *count -= 1,
                _ => {
                    return Err(format!(
                        "{}: new registration lacks contribution metadata and tests; use `just new-schema-op`",
                        row.qualified
                    ));
                }
            }
        }
    }
    Ok(())
}

pub(crate) fn check(root: &Path) -> Result<(), String> {
    check_rows(
        root,
        Shard::ALL.into_iter().flat_map(Shard::rows),
        &RETIRED_PYTHON_WITNESSES
            .lines()
            .filter(|line| !line.starts_with('#'))
            .collect(),
    )
}

#[cfg(test)]
mod tests;
