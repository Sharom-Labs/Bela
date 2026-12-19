use crate::expr::{Context, Func};
#[allow(unused_imports)]
use crate::prelude::*;

#[test]
fn held_complex_infinity_substitutions_do_not_request_a_limit() {
    let c = Context::new();
    let x = c.symbol("x");
    let m = c.symbol("m");
    let argument = c.div_(&m, &x);
    let substituted = c.mul_(vec![c.zoo(), m]);
    for function in [Func::Floor, Func::Ceiling] {
        let expression = c.func_(function, vec![argument.clone()]);
        let expected = c.func_(function, vec![substituted.clone()]);
        assert_eq!(
            c.asymptotic_eval_nseries_direct(&expression, &x, 3, None, &c.zero())
                .unwrap(),
            expected,
        );
    }
}
