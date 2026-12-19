use super::*;
use crate::expr::Context;

fn int(c: &Context, n: i64) -> Expr {
    c.number(Number::int(n))
}

#[test]
fn elementary_special_values_are_exact_and_other_arguments_fail_closed() {
    crate::test_support::install_subsystems();
    for f in [Func::Exp, Func::Cos, Func::Cosh] {
        assert_eq!(
            exact_elementary_value(&f, &Number::zero()),
            Some(Number::one())
        );
    }
    for f in [Func::Sin, Func::Tan, Func::Sinh, Func::Tanh] {
        assert_eq!(
            exact_elementary_value(&f, &Number::zero()),
            Some(Number::zero())
        );
    }
    assert_eq!(
        exact_elementary_value(&Func::Log, &Number::one()),
        Some(Number::zero())
    );
    for f in [
        Func::Sin,
        Func::Cos,
        Func::Tan,
        Func::Sinh,
        Func::Cosh,
        Func::Tanh,
        Func::Exp,
    ] {
        assert_eq!(exact_elementary_value(&f, &Number::int(2)), None);
    }
    assert_eq!(exact_elementary_value(&Func::Log, &Number::zero()), None);
    assert_eq!(exact_elementary_value(&Func::Log, &Number::int(-1)), None);
}

#[test]
fn trigonometric_identities_and_logarithmic_poles_never_certify() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let sin = c.func_(Func::Sin, vec![x.clone()]);
    let cos = c.func_(Func::Cos, vec![x.clone()]);
    let square = |a: &Expr| c.intern(Node::Pow([a.clone(), c.number(Number::int(2))]));
    let identity = c.sub_(&c.add_(vec![square(&sin), square(&cos)]), &c.one());
    assert!(!c.exact_rational_nonzero_witness(&identity));
    assert!(
        !c.exact_rational_nonzero_witness(&c.intern(Node::Pow([sin, c.number(Number::int(-1))])))
    );
    let log = c.func_(Func::Log, vec![x.clone()]);
    assert!(c.exact_rational_nonzero_witness(&c.add_(vec![c.one(), log.clone()])));
    let pole = c.intern(Node::Pow([c.sub_(&x, &c.one()), c.number(Number::int(-1))]));
    assert!(!c.exact_rational_nonzero_witness(&c.add_(vec![log, pole])));
}

#[test]
fn unreduced_zero_coefficients_never_certify_nonidentity() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let zero = c.number(Number::rational_unreduced(Integer::ZERO, Integer::Small(2)));
    let root = c.intern(Node::Mul(vec![zero, x].into_boxed_slice()));
    assert!(!c.exact_rational_nonzero_witness(&root));
}

#[test]
fn certifies_exact_values_and_respects_assumptions() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let e = c.add_(vec![x, c.one()]);
    assert!(c.exact_rational_nonzero_witness(&e));
    let n = c.symbol_with("n", &[(Fact::Negative, true)]).unwrap();
    // The first valid negative point is a zero: keep trying, without
    // replacing a negative symbol by a positive number.
    let e = c.add_(vec![n, c.one()]);
    assert!(c.exact_rational_nonzero_witness(&e));
    let z = c.symbol_with("z", &[(Fact::Zero, true)]).unwrap();
    assert!(!c.exact_rational_nonzero_witness(&z));
    let imaginary = c.symbol_with("i", &[(Fact::Imaginary, true)]).unwrap();
    assert!(!c.exact_rational_nonzero_witness(&imaginary));
}

#[test]
fn symbolic_exponents_require_bounded_integer_point_values() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let n = c.symbol("n");
    let power = c.pow_(&int(&c, 3), &n);
    assert!(c.exact_rational_nonzero_witness(&power));
    let q = c.symbol_with("q", &[(Fact::Rational, true)]).unwrap();
    let half_q = c.mul_(vec![q, c.pow_(&int(&c, 2), &int(&c, -1))]);
    assert!(c.exact_rational_nonzero_witness(&c.pow_(&int(&c, 3), &half_q)));
    let noninteger = c
        .symbol_with(
            "noninteger",
            &[(Fact::Rational, true), (Fact::Integer, false)],
        )
        .unwrap();
    assert!(!c.exact_rational_nonzero_witness(&c.pow_(&int(&c, 3), &noninteger)));
    let p = c.symbol_with("p", &[(Fact::Positive, true)]).unwrap();
    let too_large = c.add_(vec![p, int(&c, 100)]);
    assert!(!c.exact_rational_nonzero_witness(&c.pow_(&int(&c, 3), &too_large)));
}

#[test]
fn symbolic_power_identities_and_undefined_zero_powers_do_not_certify() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let n = c.symbol("n");
    let power = c.intern(Node::Pow([int(&c, 3), n.clone()]));
    let reciprocal = c.pow_(&int(&c, 3), &int(&c, -1));
    let same = c.intern(Node::Pow([reciprocal, c.neg_(&n)]));
    assert!(!c.exact_rational_nonzero_witness(&c.sub_(&power, &same)));
    let zero = c.symbol_with("z", &[(Fact::Zero, true)]).unwrap();
    let undefined = c.intern(Node::Pow([zero.clone(), zero]));
    assert!(!c.exact_rational_nonzero_witness(&undefined));
}

#[test]
fn exponential_points_are_exact_zero_only() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    assert!(c.exact_rational_nonzero_witness(&c.func_(Func::Exp, vec![x])));
    let p = c.symbol_with("p", &[(Fact::Positive, true)]).unwrap();
    assert!(!c.exact_rational_nonzero_witness(&c.func_(Func::Exp, vec![p])));
    let zero = c.symbol_with("z", &[(Fact::Zero, true)]).unwrap();
    let pole = c.intern(Node::Pow([zero, int(&c, -1)]));
    let invalid = c.intern(Node::Func(Func::Exp, vec![pole].into_boxed_slice()));
    assert!(!c.exact_rational_nonzero_witness(&invalid));
}

#[test]
fn bounded_big_coefficients_are_exact_not_machine_integer_only() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let coefficient = (num_bigint::BigInt::from(1u8) << 64usize) + 1;
    let coefficient = c.number(Number::Integer(Integer::from_big(coefficient)));
    assert!(c.exact_rational_nonzero_witness(&c.mul_(vec![x.clone(), coefficient])));
    let oversized = num_bigint::BigInt::from(1u8) << (MAX_BITS + 1);
    let oversized = c.number(Number::Integer(Integer::from_big(oversized)));
    assert!(!c.exact_rational_nonzero_witness(&c.mul_(vec![x, oversized])));
}

#[test]
fn rational_rounding_is_exact_and_zero_samples_prove_nothing() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let half = c.mul_(vec![x.clone(), c.pow_(&int(&c, 2), &int(&c, -1))]);
    for f in [Func::Floor, Func::Ceiling] {
        assert!(c.exact_rational_nonzero_witness(&c.func_(f, vec![half.clone()])));
    }
    let ceil = c.func_(Func::Ceiling, vec![x.clone()]);
    let floor = c.func_(Func::Floor, vec![x]);
    assert!(!c.exact_rational_nonzero_witness(&c.sub_(&ceil, &floor)));
}

#[test]
fn rejects_every_intermediate_pole_not_just_final_nonfinite_values() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let z = c.symbol_with("z", &[(Fact::Zero, true)]).unwrap();
    // Hold both reciprocal nodes so construction does not cancel them.
    // At the only permitted point, 1/(1/z) must NOT restore a finite
    // certificate after the inner operation was undefined.
    let inverse = c.intern(Node::Pow([z, int(&c, -1)]));
    let restored = c.intern(Node::Pow([inverse.clone(), int(&c, -1)]));
    let e = c.add_(vec![restored, c.one()]);
    assert!(crate::traverse::post_order(std::slice::from_ref(&e)).contains(&inverse));
    assert!(!c.exact_rational_nonzero_witness(&e));
}

#[test]
fn exact_arithmetic_is_bounded_before_allocating_large_results() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let mut tower = c.add_(vec![c.pow_(&x, &int(&c, 2)), int(&c, 2)]);
    // Do not flatten the exponent in construction: each local exponent
    // passes the grammar, but every valid integer point exceeds the
    // arithmetic budget before the final square can be allocated.
    for _ in 0..12 {
        tower = c.intern(Node::Pow([tower, int(&c, 2)]));
    }
    assert!(!c.exact_rational_nonzero_witness(&tower));
}

#[test]
fn unsupported_and_expensive_grammars_keep_the_old_path() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let n = c.symbol_with("A", &[(Fact::Commutative, false)]).unwrap();
    assert!(!c.exact_rational_nonzero_witness(&n));
    assert!(!c.exact_rational_nonzero_witness(&c.func_(Func::Sin, vec![x.clone()])));
    assert!(!c.exact_rational_nonzero_witness(&c.add_(vec![x.clone(), c.float(1.5)])));
    assert!(!c.exact_rational_nonzero_witness(&c.pow_(&x, &int(&c, 1_000_000))));
    assert!(!c.exact_rational_nonzero_witness(&c.one()));
    assert!(!c.exact_rational_nonzero_witness(&c.nan()));
}
