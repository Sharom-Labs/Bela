use super::*;
use crate::expr::Context;
type Range = super::Range<32>;
type Rectangle = super::Rectangle<32>;

fn int(c: &Context, n: i64) -> Expr {
    c.number(Number::int(n))
}
fn sqrt(c: &Context, a: &Expr) -> Expr {
    c.intern(Node::Pow([
        a.clone(),
        c.number(Number::rational(Integer::ONE, Integer::Small(2)).unwrap()),
    ]))
}
fn imag(c: &Context) -> Expr {
    c.intern(Node::Special(Special::ImaginaryUnit))
}

#[test]
fn directed_rounding_encloses_negative_rationals() {
    crate::test_support::install_subsystems();
    let n = Number::rational(Integer::Small(-1), Integer::Small(3)).unwrap();
    let r = Range::new(n.clone(), n.clone()).unwrap();
    assert!(r.lo.cmp_value(&n) != Ordering::Greater);
    assert!(r.hi.cmp_value(&n) != Ordering::Less);
    assert!(r.lo.cmp_value(&r.hi) == Ordering::Less);
}
#[test]
fn rational_sqrt_endpoints_bracket_the_exact_root() {
    crate::test_support::install_subsystems();
    for (n, d) in [(2, 3), (2, 1), (9, 4), (0, 1)] {
        let q = Number::rational(Integer::Small(n), Integer::Small(d)).unwrap();
        let r = Range::exact(q.clone()).unwrap().sqrt().unwrap();
        assert!(r.lo.mul(&r.lo).unwrap().cmp_value(&q) != Ordering::Greater);
        assert!(r.hi.mul(&r.hi).unwrap().cmp_value(&q) != Ordering::Less);
    }
}
#[test]
fn rectangular_arithmetic_contains_zero_identities() {
    crate::test_support::install_subsystems();
    let root = Rectangle::real(Number::int(2)).unwrap().sqrt().unwrap();
    let square = root.mul(&root).unwrap();
    let residual = square
        .add(&Rectangle::real(Number::int(-2)).unwrap())
        .unwrap();
    assert!(residual.contains_zero());
    let i = Rectangle {
        re: Range::zero(),
        im: Range::exact(Number::one()).unwrap(),
    };
    assert!(
        i.mul(&i)
            .unwrap()
            .add(&Rectangle::one())
            .unwrap()
            .contains_zero()
    );
}
#[test]
fn reciprocal_rejects_poles_and_encloses_complex_identities() {
    crate::test_support::install_subsystems();
    assert!(Rectangle::zero().inverse().is_none());
    let z = Rectangle {
        re: Range::exact(Number::int(2)).unwrap(),
        im: Range::exact(Number::int(3)).unwrap(),
    };
    let identity = z.mul(&z.inverse().unwrap()).unwrap();
    assert!(
        identity
            .add(&Rectangle::real(Number::int(-1)).unwrap())
            .unwrap()
            .contains_zero()
    );
}
#[test]
fn canonicalizes_unreduced_zero_before_sign_tests() {
    crate::test_support::install_subsystems();
    let n = Number::rational_unreduced(Integer::ZERO, Integer::Small(2));
    assert!(Rectangle::real(n).unwrap().contains_zero());
}
#[test]
fn certifies_complex_and_surd_points_only_one_sided() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    assert!(c.exact_interval_nonzero_witness(&c.add_(vec![
        x.clone(),
        sqrt(&c, &int(&c, 2)),
        imag(&c)
    ])));
    let s = sqrt(&c, &int(&c, 2));
    let identity = c.sub_(
        &c.mul_(vec![x.clone(), s.clone(), s]),
        &c.mul_(vec![int(&c, 2), x]),
    );
    assert!(!c.exact_interval_nonzero_witness(&identity));
}
#[test]
fn negative_square_roots_keep_the_principal_complex_branch() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let s = sqrt(&c, &int(&c, -4));
    let two_i = c.mul_(vec![int(&c, 2), imag(&c)]);
    assert!(!c.exact_interval_nonzero_witness(&c.mul_(vec![x.clone(), c.sub_(&s, &two_i)])));
    assert!(c.exact_interval_nonzero_witness(&c.add_(vec![x, s])));
}
#[test]
fn undefined_intermediates_and_zero_power_never_certify() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let z = c.symbol_with("z", &[(Fact::Zero, true)]).unwrap();
    for power in [-1, 0] {
        let pole = c.intern(Node::Pow([z.clone(), int(&c, power)]));
        assert!(!c.exact_interval_nonzero_witness(&c.add_(vec![x.clone(), imag(&c), pole])));
    }
}
#[test]
fn elementary_values_preserve_rectangular_identities_and_poles() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let sin = c.func_(Func::Sin, vec![x.clone()]);
    let cos = c.func_(Func::Cos, vec![x.clone()]);
    assert!(c.exact_interval_nonzero_witness(&c.add_(vec![imag(&c), sin.clone()])));
    assert!(c.exact_interval_nonzero_witness(&c.add_(vec![sqrt(&c, &int(&c, 2)), cos.clone()])));
    let square = |a: &Expr| c.intern(Node::Pow([a.clone(), int(&c, 2)]));
    let identity = c.sub_(&c.add_(vec![square(&sin), square(&cos)]), &c.one());
    assert!(!c.exact_interval_nonzero_witness(&c.mul_(vec![imag(&c), identity])));
    let pole = c.intern(Node::Pow([sin, int(&c, -1)]));
    assert!(!c.exact_interval_nonzero_witness(&c.add_(vec![imag(&c), pole])));
    let zero = c.symbol_with("zero", &[(Fact::Zero, true)]).unwrap();
    let log = c.func_(Func::Log, vec![zero]);
    assert!(!c.exact_interval_nonzero_witness(&c.add_(vec![imag(&c), x, log])));
}

#[test]
fn bounded_float_constants_have_exact_dyadic_enclosures() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let tenth = Number::float(0.1).unwrap();
    let enclosed = Range::exact(tenth.clone()).unwrap();
    assert_eq!(enclosed.lo.exact_value(), tenth.exact_value());
    assert_eq!(enclosed.lo, enclosed.hi);
    assert_ne!(
        enclosed.lo,
        Number::rational(Integer::ONE, Integer::Small(10)).unwrap()
    );
    let half = c.number(Number::float(0.5).unwrap());
    assert!(c.exact_interval_nonzero_witness(&c.add_(vec![x.clone(), half.clone()])));
    let identity = c.sub_(&c.mul_(vec![half, x.clone(), int(&c, 2)]), &x);
    assert!(!c.exact_interval_nonzero_witness(&identity));
    for value in [1e300, 1e-300] {
        let n = Number::float(value).unwrap();
        assert!(exact_fraction(&n).is_none());
        assert!(Range::exact(n.clone()).is_none());
        assert!(!c.exact_interval_nonzero_witness(&c.add_(vec![x.clone(), c.number(n)])));
    }
    // Fail before conversion even if the exponent itself is unbounded.
    let Number::Float(f) = Number::float(1.0).unwrap() else {
        unreachable!()
    };
    let mut huge = f.mpf().clone();
    huge.exp = i64::MAX.into();
    let huge = crate::number::float_new(huge, 53).unwrap();
    assert!(exact_fraction(&huge).is_none());
    assert!(Range::exact(huge).is_none());
}

#[test]
fn dyadic_cancellation_residual_is_certified_but_identity_is_not() {
    crate::test_support::install_subsystems();
    fn at_one<const PREC: u32>() -> super::Range<PREC> {
        let x = super::Range::<PREC>::exact(Number::one()).unwrap();
        let epsilon = super::Range::exact(Number::float(2f64.powi(-20)).unwrap()).unwrap();
        x.add(&epsilon)
            .unwrap()
            .square()
            .unwrap()
            .sub(&x.square().unwrap())
            .unwrap()
            .sub(
                &epsilon
                    .mul(&x)
                    .unwrap()
                    .add(&epsilon.mul(&x).unwrap())
                    .unwrap(),
            )
            .unwrap()
    }
    assert!(at_one::<32>().contains_zero());
    assert!(!at_one::<64>().contains_zero());

    let c = Context::new();
    let x = c.symbol("x");
    let epsilon = c.number(Number::float(2f64.powi(-20)).unwrap());
    let shifted = c.add_(vec![x.clone(), epsilon.clone()]);
    let square = |a: &Expr| c.intern(Node::Pow([a.clone(), int(&c, 2)]));
    let residual = c.sub_(
        &square(&shifted),
        &c.add_(vec![square(&x), c.mul_(vec![int(&c, 2), epsilon, x])]),
    );
    // (x + 2^-20)^2 - x^2 - 2^-19*x = 2^-40. With 32-bit
    // outward endpoints every trial overlaps zero after the square.
    assert!(c.exact_interval_nonzero_witness(&residual));
    let correction = c.number(Number::float(2f64.powi(-40)).unwrap());
    assert!(!c.exact_interval_nonzero_witness(&c.sub_(&residual, &correction)));
}

#[test]
fn coarse_certificate_survives_fine_endpoint_bit_cap() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let large = Number::rational(Integer::Small(2).pow(470), Integer::Small(3)).unwrap();
    let coarse = super::Range::<32>::new(large.clone(), large.clone()).unwrap();
    assert!(!coarse.contains_zero());
    assert!(super::Range::<64>::new(large.clone(), large.clone()).is_none());
    // Keep the sum unexpanded: the exact input fits, but a 64-bit rounded
    // endpoint's numerator exceeds the unchanged 512-bit resource bound.
    let sum = c.intern(Node::Add(
        vec![c.symbol("x"), c.number(large)].into_boxed_slice(),
    ));
    let root = c.intern(Node::Mul(
        vec![c.number(Number::float(0.5).unwrap()), sum].into_boxed_slice(),
    ));
    assert!(c.exact_interval_nonzero_witness(&root));
}

#[test]
fn unsupported_grammar_numeric_only_and_assumptions_fall_back() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    assert!(!c.exact_interval_nonzero_witness(&imag(&c)));
    assert!(!c.exact_interval_nonzero_witness(
        &c.add_(vec![imag(&c), c.func_(Func::Gamma, vec![x.clone()])])
    ));
    assert!(c.exact_interval_nonzero_witness(&c.add_(vec![
        imag(&c),
        x.clone(),
        c.number(Number::float(0.1).unwrap())
    ])));
    let noninteger = c
        .symbol_with(
            "noninteger",
            &[(Fact::Rational, true), (Fact::Integer, false)],
        )
        .unwrap();
    assert!(!c.exact_interval_nonzero_witness(&c.add_(vec![imag(&c), noninteger])));
    let huge = c.number(Number::Integer(Integer::Small(2).pow(600)));
    assert!(!c.exact_interval_nonzero_witness(&c.add_(vec![imag(&c), x, huge])));
}
