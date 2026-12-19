use super::*;

#[test]
fn unknown_predicate_and_fact_keep_distinct_policies() {
    assert!(predicate("integer").is_ok());
    assert!(
        matches!(predicate("bogus"), Err(Error::InvalidArgument(message)) if message == "no predicate Q.bogus")
    );
    assert!(fact_named("integer").is_some());
    assert!(fact_named("bogus").is_none());
    assert_eq!(relation_info("eq").unwrap().0, Some(true));
}
