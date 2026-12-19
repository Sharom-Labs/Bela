use super::*;
use crate::expr::Context;
#[allow(unused_imports)]
use crate::prelude::*;

fn binomial(c: &Context, n: i64, base: &Expr) -> Poly {
    let t = c.symbol("t");
    let expression = c.py_sub(&c.o_pow_i(&t, n).unwrap(), base).unwrap();
    c.poly_x(&expression, &t, false).unwrap()
}

#[test]
fn binomial_numeric_all_roots_and_zero_multiplicity() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    for n in [1, 2, 3, 4, 6] {
        for b in [-16, -8, -1, 0, 1, 8, 16] {
            let base = c.int(b);
            let roots = c.roots_binomial(&binomial(&c, n, &base)).unwrap();
            assert_eq!(roots.len(), n as usize);
            for (i, root) in roots.iter().enumerate() {
                let residual =
                    c.expand_2arg(&c.py_sub(&c.o_pow_i(root, n).unwrap(), &base).unwrap());
                let residual = c.expand_with(&residual, &Hints::default());
                assert!(residual.is_zero(), "n={n}, b={b}, residual={residual:?}");
                if b != 0 {
                    assert!(!roots[..i].contains(root));
                } else {
                    assert!(root.is_zero());
                }
            }
        }
    }
}

#[test]
fn binomial_signed_numeric_order_is_not_an_unordered_set() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let r = c.roots_binomial(&binomial(&c, 3, &c.int(-8))).unwrap();
    let imaginary = c.py_mul(&c.sq(&c.int(3)), &c.imaginary_unit()).unwrap();
    assert_eq!(
        r,
        vec![
            c.int(-2),
            c.py_sub(&c.one(), &imaginary).unwrap(),
            c.py_add(&c.one(), &imaginary).unwrap()
        ]
    );
    let r = c.roots_binomial(&binomial(&c, 4, &c.int(-4))).unwrap();
    assert_eq!(
        r,
        vec![
            c.py_sub(&c.int(-1), &c.imaginary_unit()).unwrap(),
            c.py_add(&c.int(-1), &c.imaginary_unit()).unwrap(),
            c.py_sub(&c.one(), &c.imaginary_unit()).unwrap(),
            c.py_add(&c.one(), &c.imaginary_unit()).unwrap()
        ]
    );
}

#[test]
fn binomial_malformed_degrees_do_not_panic_or_adopt_master_empty_output() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let t = c.symbol("t");
    let constant = c.poly_x(&c.int(5), &t, false).unwrap();
    assert_eq!(c.roots_binomial(&constant).unwrap(), vec![c.nan(), c.nan()]);
    let zero = c.poly_x(&c.zero(), &t, false).unwrap();
    assert!(
        matches!(c.roots_binomial(&zero), Err(crate::Error::Type(message)) if message=="Cannot convert -oo to int")
    );
}
