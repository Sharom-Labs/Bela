use crate::Value;
use crate::bind::{bind_with, positional_defaults};

#[test]
fn primitive_record_defaults_agree_with_binding() {
    for op in [
        &crate::ops::intpoly::POLYTOPE_INTEGRATE,
        &crate::ops::intpoly::INTEGRATION_REDUCTION_DYNAMIC,
    ] {
        for n in 0..18 {
            let defaults = positional_defaults(op, n);
            assert_eq!(
                defaults.is_some(),
                bind_with::<&str>(op, n, |_| Ok(Value::None), []).is_ok()
            );
            if let Some(defaults) = defaults {
                assert_eq!(defaults.len() + n, op.params.len());
            }
        }
    }
}
