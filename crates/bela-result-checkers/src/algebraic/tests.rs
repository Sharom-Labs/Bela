use super::*;
use crate::{Verdict, check_root_multiplicities, check_scalar_solveset};
use bela_core::Context;

#[test]
fn algebraic_coefficients_and_repeated_roots() {
    let c = Context::new();
    let x = c.symbol("x");
    let half = crate::solutions::as_expr(&c, Q::new(1.into(), 2.into()));
    let r = c.raw_pow(&c.int(2), &half);
    let left = c.sub(&x, &r).unwrap();
    let right = c.add([x.clone(), c.one()]).unwrap();
    let p = c.mul([c.raw_pow(&left, &c.int(2)), right]).unwrap();
    assert!(matches!(
        check_root_multiplicities(&p, &x, &[(r.clone(), 2), (c.int(-1), 1)]),
        Verdict::Complete {
            certificate: Cert::PolynomialDegree {
                degree: 3,
                multiplicity: 3
            },
            ..
        }
    ));
    assert!(!matches!(
        check_root_multiplicities(&p, &x, &[(r.clone(), 1), (c.int(-1), 2)]),
        Verdict::Complete { .. }
    ));
    assert!(
        matches!(check_scalar_solveset(&p, &x, &[r, c.int(-1)], true), Verdict::Complete { certificate: Cert::RealSturm { degree: 3, distinct_roots: 2, intervals }, .. } if intervals.len() == 2)
    );
}
