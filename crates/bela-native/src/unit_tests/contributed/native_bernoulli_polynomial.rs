use super::op_native_function_support::{call, context, parse};

#[test]
fn test_native_bernoulli_polynomial() {
    let c = context();
    // B_2(x) = x² - x + 1/6 from the generating function.
    assert_eq!(
        call(
            "bernoulli_polynomial",
            &[parse("3/2")],
            &[("degree", c.integer(2))]
        )
        .unwrap(),
        parse("11/12"),
    );
}
