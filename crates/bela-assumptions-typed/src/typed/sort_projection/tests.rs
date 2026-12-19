use super::*;
use num_rational::BigRational as Q;
use bela_core::expr::Context;

fn ordered(c: &Context, facts: &[(Fact, bool)]) -> OrderedRefinement {
    let symbol = c.symbol_with("x", facts).unwrap();
    let SymbolProjection::Ordered(refinement) = project_symbol(&symbol).unwrap() else {
        panic!("known ordered symbol was not projected");
    };
    refinement
}

#[test]
fn finite_ordered_sort_meets_the_known_sign_facts() {
    let c = Context::new();
    let natural = ordered(&c, &[(Fact::Integer, true), (Fact::Positive, true)]);
    assert_eq!(natural.sort(), OrderedSort::Nat);
    assert!(!natural.contains_rational(&Q::from_integer(0.into())));
    assert!(natural.contains_rational(&Q::from_integer(1.into())));
    assert!(!natural.contains_rational(&Q::new(1.into(), 2.into())));
    let integer = ordered(&c, &[(Fact::Integer, true), (Fact::Nonzero, true)]);
    assert_eq!(integer.sort(), OrderedSort::Int);
    assert!(integer.contains_rational(&Q::from_integer((-1).into())));
    assert!(!integer.contains_rational(&Q::from_integer(0.into())));
    let rational = ordered(&c, &[(Fact::Rational, true), (Fact::Negative, true)]);
    assert_eq!(rational.sort(), OrderedSort::Rat);
    assert!(rational.contains_rational(&Q::new((-1).into(), 2.into())));
    assert!(!rational.contains_rational(&Q::new(1.into(), 2.into())));
    assert_eq!(ordered(&c, &[(Fact::Real, true)]).sort(), OrderedSort::Real);
}

#[test]
fn projection_does_not_default_unknown_or_extended_symbols_to_finite_reals() {
    let c = Context::new();
    let project = |facts: &[(Fact, bool)]| {
        let symbol = c.symbol_with("x", facts).unwrap();
        project_symbol(&symbol).unwrap()
    };
    assert_eq!(project(&[]), SymbolProjection::Unknown);
    assert_eq!(
        project(&[(Fact::ExtendedPositive, true)]),
        SymbolProjection::ExtendedReal
    );
    assert_eq!(
        project(&[(Fact::Imaginary, true)]),
        SymbolProjection::Complex
    );
    assert_eq!(
        project(&[(Fact::Hermitian, true)]),
        SymbolProjection::NotScalar
    );
    assert_eq!(
        project(&[(Fact::Real, true), (Fact::Polar, true)]),
        SymbolProjection::NotScalar
    );
    assert_eq!(
        project(&[(Fact::Commutative, false)]),
        SymbolProjection::NotScalar
    );
}
