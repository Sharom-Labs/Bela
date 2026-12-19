use super::*;

#[test]
fn grouping_errors_are_token_errors() {
    crate::test_support::install_subsystems();
    for ops in [vec![")"], vec!["(", ")", ")"], vec!["("]] {
        assert!(
            matches!(validate_parentheses(ops), Err(super::super::Fail::Token(ref m)) if m == "Mismatched parentheses")
        );
    }
    validate_parentheses(["(", "(", ")", ")"]).unwrap();
}
