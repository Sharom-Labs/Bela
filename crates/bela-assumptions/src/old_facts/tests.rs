use super::*;

/// The compiler reproduces the engine's pre-generated tables.
#[test]
fn compiled_rules_match_tables() {
    crate::test_support::install_subsystems();
    let compiled = FactRules::new(ASSUMPTION_RULES).unwrap();
    let (got, want) = (compiled.print_rules(), assumption_rules().print_rules());
    for (i, (g, w)) in got.iter().zip(&want).enumerate() {
        assert_eq!(g, w, "line {i}");
    }
    assert_eq!(got.len(), want.len());
}
