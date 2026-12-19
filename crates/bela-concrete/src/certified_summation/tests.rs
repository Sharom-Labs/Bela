use num_traits::Zero;
use bela_core::Func;
use bela_polys::domain::Coef;

use super::*;
use crate::test_support::install_subsystems;

#[test]
fn standard_telescopers_and_mutations() {
    install_subsystems();
    let cx = Context::new();
    let n = cx.symbol("n");
    let k = cx.symbol("k");
    let bin = |a: &Expr, b: &Expr| {
        cx.func_unevaluated(Func::Binomial, &[a.clone(), b.clone()])
            .unwrap()
    };
    let b = bin(&n, &k);
    let sign = cx.pow_(&cx.int(-1), &k);
    let plus = cx.add_(vec![n.clone(), k.clone()]);
    let cases = [
        (cx.pow_(&b, &cx.int(2)), vec![1, 2, 6, 20, 70, 252, 924]),
        (
            cx.mul_(vec![b.clone(), bin(&cx.int(7), &cx.sub_(&cx.int(3), &k))]),
            vec![35, 56, 84, 120, 165, 220, 286],
        ),
        (
            cx.mul_(vec![sign, cx.pow_(&b, &cx.int(3))]),
            vec![1, 0, -6, 0, 90, 0, -1680],
        ),
        (
            cx.mul_(vec![b.clone(), bin(&plus, &k)]),
            vec![1, 3, 13, 63, 321, 1683, 8989],
        ),
    ];
    let mut rejected = 0;
    for (term, values) in cases {
        let cert = zeilberger(&cx, &term, &n, &k).unwrap_or_else(|why| panic!("{term:?}: {why:?}"));
        assert_eq!(check_zeilberger(&cx, &term, &n, &k, &cert), Ok(()));
        let vars = [&n, &k];
        let r = Ring::new(&vars);
        let coeffs = cert
            .coefficients
            .iter()
            .map(|p| r.parse(p).unwrap())
            .collect::<Vec<_>>();
        for (j, window) in values.windows(coeffs.len()).enumerate() {
            let res = coeffs
                .iter()
                .zip(window)
                .map(|(p, &v)| {
                    let q = p
                        .evaluate_in(0, &Coef::Rat(algebra::int(j as i64)))
                        .constant();
                    scalar(&q) * algebra::int(v)
                })
                .sum::<algebra::Q>();
            assert!(res.is_zero(), "{cert:?}");
        }
        for mode in 0..6 {
            let mut bad = cert.clone();
            let expected = match mode {
                0 => {
                    bad.coefficients[0] = cx.add_(vec![bad.coefficients[0].clone(), cx.one()]);
                    "telescoping identity"
                }
                1 => {
                    bad.witness = cx.add_(vec![bad.witness, cx.one()]);
                    "rational/regular certificate mismatch"
                }
                2 => {
                    bad.ratio.numerator = cx.add_(vec![bad.ratio.numerator, cx.one()]);
                    "rational/regular certificate mismatch"
                }
                3 => {
                    bad.initial[0] = cx.add_(vec![bad.initial[0].clone(), cx.one()]);
                    "initial value"
                }
                4 => {
                    bad.initial.pop();
                    "initial value count"
                }
                _ => {
                    bad.ratio.denominator = cx.zero();
                    "zero certificate denominator"
                }
            };
            assert_eq!(
                check_zeilberger(&cx, &term, &n, &k, &bad),
                Err(Failure::Invalid(expected))
            );
            rejected += 1;
        }
    }
    assert_eq!(rejected, 24);
    println!("Zeilberger mutation audit: rejected {rejected}/24");
}

#[test]
fn gosper_audit() {
    install_subsystems();
    let cx = Context::new();
    let k = cx.symbol("k");
    let fact = cx
        .func_unevaluated(Func::Factorial, std::slice::from_ref(&k))
        .unwrap();
    let cases = [
        cx.mul_(vec![k.clone(), fact]),
        cx.pow_(&k, &cx.int(2)),
        cx.pow_(&cx.int(2), &k),
    ];
    let mut rejected = 0;
    for term in cases {
        let cert = gosper(&cx, &term, &k).unwrap_or_else(|why| panic!("{term:?}: {why:?}"));
        assert_eq!(check_gosper(&cx, &term, &k, &cert), Ok(()));
        for bad in [
            Ratio {
                numerator: cx.mul_(vec![cert.numerator.clone(), cx.int(2)]),
                denominator: cert.denominator.clone(),
            },
            Ratio {
                numerator: cert.numerator.clone(),
                denominator: cx.zero(),
            },
        ] {
            assert!(matches!(
                check_gosper(&cx, &term, &k, &bad),
                Err(Failure::Invalid(_))
            ));
            rejected += 1;
        }
    }
    assert_eq!(rejected, 6);
    println!("Gosper mutation audit: rejected {rejected}/6");
}

#[test]
fn declines_unhandled_domains() {
    install_subsystems();
    let cx = Context::new();
    let n = cx.symbol("n");
    let k = cx.symbol("k");
    let infinite = cx.pow_(&cx.int(2), &k);
    assert!(matches!(
        zeilberger(&cx, &infinite, &n, &k),
        Err(Failure::Domain)
    ));
    let bad_upper = cx
        .func_unevaluated(Func::Binomial, &[cx.sub_(&n, &cx.one()), k.clone()])
        .unwrap();
    assert!(matches!(
        zeilberger(&cx, &bad_upper, &n, &k),
        Err(Failure::Domain)
    ));
    assert!(matches!(
        gosper(&cx, &cx.pow_(&k, &cx.int(24)), &k),
        Err(Failure::Budget)
    ));
}
