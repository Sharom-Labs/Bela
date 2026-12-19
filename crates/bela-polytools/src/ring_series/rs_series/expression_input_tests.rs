use super::*;
#[test]
fn ring_source_error_precedes_original_traversal() {
    let result = prepare_series_source(
        &SeriesSource::<()>::Null,
        |_| panic!("null must not be projected as Expr"),
        || panic!("premature variable projection"),
        || panic!("premature original args traversal"),
        |e| e.to_string(),
    );
    assert!(
        matches!(result, Err(e) if e == "AttributeError: 'NoneType' object has no attribute 'is_commutative'")
    );
}
#[test]
fn malformed_expression_precedes_original_traversal() {
    let result = prepare_series_source(
        &SeriesSource::Scalar(()),
        |_| Err("malformed expression"),
        || panic!("premature variable projection"),
        || panic!("premature original args traversal"),
        |_| "ring error",
    );
    assert!(matches!(result, Err("malformed expression")));
}
