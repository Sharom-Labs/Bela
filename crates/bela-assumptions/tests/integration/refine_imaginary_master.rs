//! Engine-only certificates for master #30476.
use bela_assumptions::prelude::*;
use bela_core::predicate::Pred;
use bela_core::{Context, Func};

#[test]
fn imaginary_even_powers_and_unknown_domain_control() {
    let c = Context::new();
    let z = c.symbol("z");
    let abs = c.func(Func::Abs, std::slice::from_ref(&z)).unwrap();
    let imaginary = c.q(Pred::Imaginary, std::slice::from_ref(&z));
    for exponent in [-8, -6, -4, -2, 0, 2, 4, 6, 8, 10] {
        let power = c.pow(&abs, &c.integer(exponent)).unwrap();
        let sign = c.pow(&c.integer(-1), &c.integer(exponent / 2)).unwrap();
        let expected = c
            .mul([sign, c.pow(&z, &c.integer(exponent)).unwrap()])
            .unwrap();
        assert_eq!(c.refine(&power, &imaginary, &[]).unwrap(), expected);
    }
    let square = c.pow(&abs, &c.integer(2)).unwrap();
    assert_eq!(c.refine(&square, &c.boolean(true), &[]).unwrap(), square);
}
