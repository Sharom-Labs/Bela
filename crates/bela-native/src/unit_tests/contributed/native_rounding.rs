use super::op_native_function_support::{rational, try_apply};
use crate::Value;

#[test]
fn test_native_fractional_part() {
    // x - floor(x): in [0, 1) for negative x too.
    for (n, d, want_n, want_d) in [(7, 4, 3, 4), (-5, 4, 3, 4), (-1, 1, 0, 1), (3, 1, 0, 1)] {
        assert_eq!(
            try_apply(
                "fractional_part",
                &[rational(n, d)],
                &[("rounding", Value::str("floor"))]
            )
            .unwrap(),
            rational(want_n, want_d)
        );
    }
}
