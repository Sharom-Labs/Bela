//! Kernel unit tests whose kernel code reaches the polynomial tools through
//! `ext::polys` (`Mod`'s gcd, orthogonal polynomial generation, univariate
//! inequality solving, degree, cancellation in series). They moved here when
//! polys left the kernel: a kernel unit test cannot install the subsystem.
use bela_core::expr::Compound;
use bela_core::{Context, Expr, Func, Special};

fn context() -> Context {
    bela_polytools::install();
    Context::new()
}

fn s(e: &Expr) -> String {
    e.to_string()
}

/// From `bela-core/src/build/integers.rs`.
#[test]
fn modulo() {
    bela_engine::install_all();
    let c = context();
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    let m = |p: &Expr, q: &Expr| c.func(Func::Mod, &[p.clone(), q.clone()]).unwrap();
    assert_eq!(s(&m(&c.integer(5), &c.integer(-3))), "-1");
    assert_eq!(s(&m(&(&x * 4), &c.integer(6))), "2*(Mod(2*x, 3))");
    assert_eq!(s(&m(&(&x + &y + 2), &x)), "Mod(y + 2, x)");
    let pi = c.special(Special::Pi);
    assert_eq!(s(&m(&c.neg(&pi).unwrap(), &c.integer(3))), "6 - pi");
    assert!(bela_core::take_deferred_error().is_none());
    let error = c.func(Func::Mod, &[x.clone(), c.integer(0)]).unwrap_err();
    assert_eq!(
        error,
        bela_core::Error::ZeroDivision("Modulo by zero".into())
    );
    assert!(bela_core::take_deferred_error().is_none());
}

/// From `bela-core/src/build/orthopoly/mod.rs`: the `f64` evaluator agrees
/// with the exact polynomials.
#[test]
fn f64_values_match_polynomials() {
    bela_engine::install_all();
    let c = context();
    let x = c.symbol("x");
    let q = c.rational(1, 3).unwrap();
    let i = |v: i64| c.integer(v);
    let cases: Vec<(Func, Vec<f64>, Vec<Expr>)> = vec![
        (
            Func::Jacobi,
            vec![4.0, 1.0 / 3.0, 2.0],
            vec![i(4), q.clone(), i(2)],
        ),
        (
            Func::Gegenbauer,
            vec![5.0, 1.0 / 3.0],
            vec![i(5), q.clone()],
        ),
        (Func::ChebyshevT, vec![7.0], vec![i(7)]),
        (Func::ChebyshevT, vec![-3.0], vec![i(-3)]),
        (Func::ChebyshevU, vec![6.0], vec![i(6)]),
        (Func::ChebyshevU, vec![-4.0], vec![i(-4)]),
        (Func::Legendre, vec![5.0], vec![i(5)]),
        (Func::Legendre, vec![-4.0], vec![i(-4)]),
        (Func::AssocLegendre, vec![4.0, 2.0], vec![i(4), i(2)]),
        (Func::AssocLegendre, vec![4.0, -3.0], vec![i(4), i(-3)]),
        (Func::Hermite, vec![5.0], vec![i(5)]),
        (Func::HermiteProb, vec![5.0], vec![i(5)]),
        (Func::Laguerre, vec![4.0], vec![i(4)]),
        (Func::Laguerre, vec![-3.0], vec![i(-3)]),
        (Func::AssocLaguerre, vec![4.0, 2.0], vec![i(4), i(2)]),
    ];
    for (f, fargs, eargs) in cases {
        let mut ea = eargs.clone();
        ea.push(x.clone());
        let exact = c.func(f, &ea).unwrap();
        for v in [-0.7, 0.3, 0.9] {
            let want =
                bela_core::eval::evaluate(std::slice::from_ref(&exact), &|_| Some(v)).unwrap()[0];
            let mut a = fargs.clone();
            a.push(v);
            let got = bela_core::eval::apply(f, &a);
            assert!(
                (got - want).abs() <= 1e-12 * want.abs().max(1.0),
                "{f:?}{fargs:?} at {v}: {got} != {want}"
            );
        }
    }
}

/// From `bela-core/src/build/pwintervals.rs`.
#[test]
fn endpoints_use_the_original_condition() {
    bela_engine::install_all();
    let c = context();
    let x = c.symbol("x");
    let lower = c
        .relational(Compound::StrictGreaterThan, &x, &c.int(2))
        .unwrap();
    let upper = c
        .relational(Compound::StrictLessThan, &x, &c.int(5))
        .unwrap();
    let input = c.not(&c.and_or(true, vec![lower, upper]).unwrap()).unwrap();
    let actual = c.simplify_univariate(&input).unwrap();
    for v in [2, 5] {
        assert_eq!(c.subs(&actual, &x, &c.int(v)).unwrap(), c.boolean(true));
    }
    assert_eq!(c.subs(&actual, &x, &c.int(3)).unwrap(), c.boolean(false));
}

/// From `bela-core/src/build/series/nseries.rs`.
#[test]
fn degree_domain_validation_preserves_wide_sparse_monomials() {
    bela_engine::install_all();
    let c = context();
    let x = c.symbol("x");
    let degree = c.integer((num_bigint::BigInt::from(1u8) << 128usize) + 1);
    let polynomial = c.pow_(&x, &degree);
    assert_eq!(c.degree_in(&polynomial, &x).unwrap(), degree);
}

/// From `bela-core/src/build/series/special.rs`.
#[test]
fn held_atan_resolves_both_directions_before_rounding() {
    bela_engine::install_all();
    let c = context();
    let x = c.symbol("x");
    let argument = c.func_(Func::Atan, vec![c.div_(&c.one(), &x)]);
    for (function, positive, negative) in [(Func::Floor, 1, -2), (Func::Ceiling, 2, -1)] {
        let expression = c.func_(function, vec![argument.clone()]);
        for (direction, expected) in [(1, positive), (-1, negative)] {
            assert_eq!(
                c.eval_nseries_direct(&expression, &x, 3, None, &c.int(direction))
                    .unwrap(),
                c.int(expected),
            );
        }
    }
}
