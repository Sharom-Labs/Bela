use super::*;
use crate::assume::Fact;
use crate::number::Integer;

#[test]
fn exact_numeric_comparison_leaves_floats_and_specials_on_the_general_path() {
    let c = Context::new();
    let half = c.number(Number::rational(1.into(), 2.into()).unwrap());
    let third = c.number(Number::rational(1.into(), 3.into()).unwrap());
    assert_eq!(
        exact_number_cmp(&half, &third),
        Some(std::cmp::Ordering::Greater)
    );
    let big = c.integer(Integer::from_big(num_bigint::BigInt::from(1) << 4096));
    assert_eq!(
        exact_number_cmp(&big, &big),
        Some(std::cmp::Ordering::Equal)
    );
    let float = c.number(Number::float(0.5).unwrap());
    assert_eq!(exact_number_cmp(&float, &half), None);
    assert_eq!(exact_number_cmp(&half, &float), None);
    assert_eq!(exact_number_cmp(&float, &float), None);
    assert_eq!(exact_number_cmp(&c.nan(), &c.nan()), None);
    assert_eq!(c.is_eq(&c.nan(), &c.nan()), Some(false));
}

#[test]
fn only_symbol_domains_containing_all_reals_skip_difference_analysis() {
    let c = Context::new();
    let two = c.integer(2);
    for given in [
        vec![],
        vec![(Fact::Real, true)],
        vec![(Fact::Complex, true)],
        vec![(Fact::Finite, true)],
        vec![(Fact::Imaginary, false)],
        vec![(Fact::ExtendedReal, true)],
        vec![(Fact::Hermitian, true)],
    ] {
        let s = c.symbol_with("domain", &given).unwrap();
        assert!(symbol_equality_is_undetermined(&s, &two));
        assert_eq!(c.is_eq(&s, &two), None);
        assert_eq!(c.is_eq(&two, &s), None);
    }
    for restriction in [
        (Fact::Integer, true),
        (Fact::Rational, false),
        (Fact::Positive, true),
        (Fact::Negative, true),
        (Fact::Zero, true),
        (Fact::Nonzero, true),
        (Fact::Real, false),
        (Fact::Infinite, true),
        (Fact::Finite, false),
        (Fact::Commutative, false),
    ] {
        let s = c.symbol_with("restricted", &[restriction]).unwrap();
        assert!(!symbol_equality_is_undetermined(&s, &two));
    }
    let real = c.symbol_with("real", &[(Fact::Real, true)]).unwrap();
    assert!(!symbol_equality_is_undetermined(
        &real,
        &c.number(Number::float(0.5).unwrap())
    ));
}

#[test]
fn equality_cancellation_requires_finite_shared_terms() {
    let c = Context::new();
    let x = c.symbol("x");
    let shifted = c.add2_(&x, &c.one());
    assert_eq!(c.eq_cancelled_terms(&x, &shifted), vec![x.clone()]);
    assert_eq!(c.is_eq(&x, &shifted), None);
    assert_eq!(c.is_eq(&shifted, &x), None);
    let x = c.symbol_with("finite", &[(Fact::Finite, true)]).unwrap();
    let shifted = c.add2_(&x, &c.one());
    assert_eq!(c.is_eq(&x, &shifted), Some(false));
    let twice = c.mul_(vec![c.int(2), x.clone()]);
    assert!(
        c.eq_cancelled_terms(&x, &c.add2_(&twice, &c.one()))
            .is_empty()
    );
    assert!(
        c.eq_cancelled_terms(&c.one(), &c.add2_(&x, &c.one()))
            .is_empty()
    );
}

#[test]
fn compatible_infinite_signs_do_not_establish_equality() {
    let c = Context::new();
    for (infinity, fact, opposite) in [
        (
            c.special(Special::Infinity),
            Fact::ExtendedPositive,
            Fact::ExtendedNonpositive,
        ),
        (
            c.special(Special::NegativeInfinity),
            Fact::ExtendedNonpositive,
            Fact::ExtendedPositive,
        ),
    ] {
        let x = c
            .symbol_with("unknown_finiteness", &[(fact, true)])
            .unwrap();
        assert_eq!(c.is_eq(&infinity, &x), None);
        assert_eq!(c.is_eq(&x, &infinity), None);
        let y = c.symbol_with("opposite_sign", &[(opposite, true)]).unwrap();
        assert_eq!(c.is_eq(&infinity, &y), Some(false));
        assert_eq!(c.is_eq(&y, &infinity), Some(false));
    }
}

#[test]
fn complex_infinity_equality_requires_a_known_domain() {
    let c = Context::new();
    let zoo = c.special(Special::ComplexInfinity);
    let z = c.symbol("z");
    let twice = c.mul_(vec![c.int(2), z]);
    assert_eq!(c.is_eq(&zoo, &twice), None);
    assert_eq!(c.is_eq(&twice, &zoo), None);
    assert_eq!(c.is_eq(&zoo, &zoo), Some(true));
    assert_eq!(c.is_eq(&zoo, &c.nan()), Some(false));
    assert_eq!(c.is_eq(&zoo, &c.special(Special::Infinity)), Some(false));
    let finite = c.symbol_with("finite", &[(Fact::Finite, true)]).unwrap();
    assert_eq!(c.is_eq(&zoo, &finite), Some(false));
}

#[test]
fn equality_infinity_split_ends_with_a_pending_error() {
    let c = Context::new();
    let x = c
        .symbol_with("pending_eq_x", &[(Fact::Real, true)])
        .unwrap();
    let rhs = c.add_(vec![x, c.one()]);
    let trips = crate::recursion::trips();
    let error = crate::Error::NotImplemented("prior polynomial failure".into());
    crate::build::defer_error(error.clone());
    // Pending errors prevent new fact deductions. The real terms are then
    // this very same comparison, which is left undecided without recursing.
    assert_eq!(c.is_eq(&c.neg_oo(), &rhs), None);
    assert_eq!(crate::recursion::trips(), trips);
    assert_eq!(
        crate::build::take_deferred_error().unwrap().to_string(),
        error.to_string()
    );
    assert_eq!(c.is_eq(&c.zero(), &c.zero()), Some(true));
    assert!(crate::build::take_deferred_error().is_none());
}
