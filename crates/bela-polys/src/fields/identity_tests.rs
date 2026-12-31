use super::*;
use crate::domain::Dom;
use crate::rings::{Gen, NamedGen};

#[test]
fn wide_coefficients_use_shared_domain_arithmetic() {
    use crate::domain::wide::{fraction_from_polynomials, pack_polynomial};
    use crate::rings::big::BigPoly;
    use num_bigint::BigInt;
    for ground in [Dom::ZZ, Dom::QQ, Dom::RR(53), Dom::CC(53)] {
        let ring = PolyRing::new(vec![Gen(Arc::new(NamedGen("x".into())))], ground.clone());
        let domain = Dom::Poly(ring.clone());
        let degree = (BigInt::from(1u8) << 128usize) + 1u8;
        let power = pack_polynomial(BigPoly::from_terms(
            &ring,
            [(vec![degree.clone()], ground.one())],
        ));
        let x = Coef::Poly(Arc::new(SPoly::generator(&ring, 0)));
        let product = domain.mul(&power, &x);
        assert_eq!(
            product,
            pack_polynomial(BigPoly::from_terms(
                &ring,
                [(vec![&degree + 1u8], ground.one()),]
            ))
        );
        assert_eq!(domain.exquo(&product, &x).unwrap(), power);
        assert_eq!(domain.sub(&domain.add(&power, &x), &x), power);
        let fraction = fraction_from_polynomials(product, x.clone()).unwrap();
        let expected = fraction_from_polynomials(power, domain.one()).unwrap();
        assert_eq!(fraction, expected);
        let field = Dom::Frac(ring);
        assert_eq!(field.try_mul(&fraction, &field.one()).unwrap(), fraction);
        assert_eq!(field.try_sub(&fraction, &fraction).unwrap(), field.zero());
    }
}

#[test]
fn integral_polynomials_over_one_match_full_cancellation() {
    for dom in [Dom::ZZ, Dom::QQ] {
        let ring = PolyRing::new(
            vec![
                Gen(Arc::new(NamedGen("x".into()))),
                Gen(Arc::new(NamedGen("y".into()))),
            ],
            dom.clone(),
        );
        for seed in 0..32 {
            let p = SPoly::from_terms(
                &ring,
                (0..seed % 9).map(|i| (vec![i, seed % 5], dom.from_int((seed + i) as i64 % 7 - 3))),
            );
            let one = SPoly::one(&ring);
            let expected = p.cancel(&one).unwrap();
            let actual = SFrac::new(p, one).unwrap();
            assert_eq!((actual.numer, actual.denom), expected);
        }
    }
}

#[test]
fn rational_coefficients_and_nonunit_denominators_keep_canonical_form() {
    use num_rational::BigRational;
    let ring = PolyRing::new(vec![Gen(Arc::new(NamedGen("x".into())))], Dom::QQ);
    let x = SPoly::generator(&ring, 0);
    for denominator in [1, 2, 3, 5, 17] {
        let coefficient = Coef::Rat(BigRational::new(2.into(), denominator.into()));
        let p = x.mul_ground(&coefficient).add(&SPoly::one(&ring));
        for q in [SPoly::one(&ring), SPoly::one(&ring).neg(), x.clone()] {
            let expected = p.cancel(&q).unwrap();
            let actual = SFrac::new(p.clone(), q).unwrap();
            assert_eq!((actual.numer, actual.denom), expected);
        }
    }
}

#[test]
fn identical_inexact_polynomials_still_convert_coefficients() {
    let k = Dom::RR(20);
    let ring = PolyRing::new(vec![Gen(Arc::new(NamedGen("x".into())))], k.clone());
    let tiny = bela_mp::Mpf {
        sign: 0,
        man: 1.into(),
        exp: (-(1_i64 << 50)).into(),
        bc: 1,
    };
    let p = SPoly::from_terms(
        &ring,
        [
            (vec![1], k.one()),
            (vec![0], Coef::Real(Box::new(tiny), 20)),
        ],
    );
    assert_eq!(SFrac::new(p.clone(), p), Err(PolyError::Memory));
}

#[test]
fn identities_keep_normalization_and_zero_division_checks() {
    for dom in [Dom::ZZ, Dom::QQ] {
        let ring = PolyRing::new(vec![Gen(Arc::new(NamedGen("x".into())))], dom.clone());
        let two = SPoly::ground(&ring, dom.convert_from(&Coef::int(2), &Dom::ZZ).unwrap());
        let raw = SFrac::raw(two.clone(), two.clone());
        let one = SFrac::one(&ring);
        assert_eq!(SFrac::new(two.clone(), two).unwrap(), one);
        assert_eq!(one.mul(&raw).unwrap(), one);
        assert_eq!(raw.mul(&one).unwrap(), one);
        assert_eq!(raw.div(&one).unwrap(), one);
        assert_eq!(raw.div(&raw).unwrap(), one);
        assert!(SFrac::zero(&ring).div(&SFrac::zero(&ring)).is_err());
        assert!(SFrac::new(SPoly::zero(&ring), SPoly::zero(&ring)).is_err());
    }
}

#[test]
fn fractions_past_the_work_limit_have_a_stand_in() {
    let ring = PolyRing::new(vec![Gen(Arc::new(NamedGen("x".into())))], Dom::QQ);
    let field = Dom::Frac(ring.clone());
    let (x, one) = (SPoly::generator(&ring, 0), SPoly::one(&ring));
    let over = |p: SPoly| Coef::Frac(Arc::new(SFrac::new(one.clone(), p).unwrap()));
    let (a, b) = (over(x.clone()), over(x.add(&one)));
    for operation in [Dom::add, Dom::sub, Dom::mul] {
        // Any value will do: it isn't used.
        let (_, used) = bela_par::work::limited(1, || operation(&field, &a, &b));
        assert!(used.is_none());
    }
}

#[test]
fn polynomials_over_fractions_convert_past_the_work_limit() {
    let ring = PolyRing::new(vec![Gen(Arc::new(NamedGen("x".into())))], Dom::QQ);
    let (field, poly) = (Dom::Frac(ring.clone()), Dom::Poly(ring.clone()));
    let x = SPoly::generator(&ring, 0);
    // x**2/x, whose conversion to a polynomial divides.
    let f = [Coef::Frac(Arc::new(SFrac::raw(x.mul(&x), x.clone())))];
    let convert = || {
        crate::densebasic::dup_convert(&f, &field, &poly);
        crate::densetools::dup_clear_denoms(&f, &field, None, true);
        let nested = crate::densebasic::Dmp::N(vec![crate::densebasic::Dmp::L(f.to_vec())]);
        crate::densetools::dmp_clear_denoms(&nested, 1, &field, None, true);
    };
    convert();
    // Any value will do past the limit: it isn't used.
    let (_, used) = bela_par::work::limited(1, || {
        bela_par::work::charge(2);
        convert();
    });
    assert!(used.is_none());
}
