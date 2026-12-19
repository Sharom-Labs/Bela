#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Context, expr::Special};

#[test]
fn nonfinite_polynomials_do_not_need_field_cancellation() {
    crate::test_support::install_subsystems();
    crate::install();
    let c = Context::new();
    let x = c.symbol("x");
    for special in [
        Special::Infinity,
        Special::NegativeInfinity,
        Special::ComplexInfinity,
    ] {
        let coefficient = c.special(special);
        let term = c.mul_(vec![coefficient.clone(), x.clone()]);
        for polynomial in [
            c.add_(vec![x.clone(), coefficient]),
            term.clone(),
            c.add_(vec![c.pow_(&x, &c.int(2)), term, c.one()]),
        ] {
            for full in [false, true] {
                assert_eq!(c.apart(&polynomial, Some(&x), full).unwrap(), polynomial);
            }
        }
    }
}
