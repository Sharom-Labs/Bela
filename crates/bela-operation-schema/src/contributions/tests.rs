use super::*;

#[test]
fn repository_registrations_are_admitted() {
    check(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap();
}

#[test]
fn rejects_missing_tests_pending_conditions_and_unaudited_evidence() {
    let root = std::env::temp_dir().join(format!("bela-op-admission-{}", std::process::id()));
    let rust = root.join("crates/bela-native/src/unit_tests/contributed/example.rs");
    let python = root.join("tests/py/native_ops/test_example.py");
    std::fs::create_dir_all(rust.parent().unwrap()).unwrap();
    std::fs::create_dir_all(python.parent().unwrap()).unwrap();
    let mut row = Registration {
        group: "example",
        slot: 0,
        name: "example",
        qualified: "sympy.somewhere.example",
        receiver: None,
        contribution: None,
        side_conditions: RegistrationConditions::Unclassified,
        evidence: Some(Evidence::Unsupported),
    };
    fn failure(root: &Path, row: &Registration, message: &str) {
        let error = check_rows(root, [row], &BTreeSet::new()).unwrap_err();
        assert!(error.contains(message), "{error}");
    }
    failure(&root, &row, "lacks contribution metadata");
    row.contribution = Some("example");
    row.evidence = None;
    row.side_conditions = RegistrationConditions::Pending;
    failure(&root, &row, "classify the operation");
    row.side_conditions = RegistrationConditions::Classified("  ");
    failure(&root, &row, "classify the operation");
    row.side_conditions = RegistrationConditions::Classified("Exact integers only");
    for level in [Evidence::Checked, Evidence::Proved] {
        row.evidence = Some(level);
        failure(&root, &row, "mutation-audited checker");
    }
    row.evidence = None;
    failure(&root, &row, "missing operation test");
    std::fs::write(&rust, "#[test]\nfn test_example() { assert_eq!(1, 1); }\n").unwrap();
    failure(&root, &row, "missing operation test");
    std::fs::write(&python, "# NEW_OP_SMOKE_ONLY\ndef test_example(): pass\n").unwrap();
    failure(&root, &row, "replace the generated smoke test");
    std::fs::write(&python, "def test_example():\n    assert 1 == 1\n").unwrap();
    check_rows(&root, [&row], &BTreeSet::new()).unwrap();
    failure_on_duplicate(&root, &row);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn retiring_a_python_witness_keeps_the_rust_and_other_python_requirements() {
    let root = std::env::temp_dir().join(format!("bela-op-retirement-{}", std::process::id()));
    let rust = root.join("crates/bela-native/src/unit_tests/contributed/example.rs");
    std::fs::create_dir_all(rust.parent().unwrap()).unwrap();
    let mut row = Registration {
        group: "example",
        slot: 0,
        name: "example",
        qualified: "sympy.somewhere.example",
        receiver: None,
        contribution: Some("example"),
        side_conditions: RegistrationConditions::Classified("Exact integers only"),
        evidence: Some(Evidence::Unsupported),
    };
    let retired = BTreeSet::from(["example\tsympy.somewhere.example\texample"]);
    assert!(
        check_rows(&root, [&row], &retired)
            .unwrap_err()
            .contains(".rs:")
    );
    std::fs::write(&rust, "#[test]\nfn test_example() { assert_eq!(1, 1); }\n").unwrap();
    check_rows(&root, [&row], &retired).unwrap();
    row.qualified = "sympy.somewhere.second";
    assert!(
        check_rows(&root, [&row], &retired)
            .unwrap_err()
            .contains(".py:")
    );
    std::fs::remove_dir_all(root).unwrap();
}

fn failure_on_duplicate(root: &Path, row: &Registration) {
    assert!(
        check_rows(root, [row, row], &BTreeSet::new())
            .unwrap_err()
            .contains("duplicate contribution ID")
    );
}
