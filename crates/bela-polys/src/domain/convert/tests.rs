use super::*;
use crate::rings::Gen;
use proptest::prelude::*;

fn ring(names: &[&str], k: &Dom) -> Arc<PolyRing> {
    PolyRing::new(names.iter().map(|s| Gen::named(s)).collect(), k.clone())
}

fn q(n: i64, d: i64) -> BigRational {
    BigRational::new(n.into(), d.into())
}

fn ground(p: &SPoly) -> Coef {
    assert!(p.is_ground());
    Dom::QQ_I.convert_from(&p.constant(), &Dom::ZZ_I).unwrap()
}

/// A fraction field over `ZZ_I` holds every Gaussian rational number, as a
/// reduced fraction of Gaussian integers.
fn check(names: &[&str], re: BigRational, im: BigRational) {
    let (field, value) = (Dom::Frac(ring(names, &Dom::ZZ_I)), gq(re, im));
    let found = field.convert_from(&value, &Dom::QQ_I).unwrap();
    let Coef::Frac(f) = &found else {
        panic!("not a fraction")
    };
    let (n, d) = (f.numer.constant(), f.denom.constant());
    let back = Dom::QQ_I.quo(&ground(&f.numer), &ground(&f.denom));
    assert_eq!(back.unwrap(), value);
    if !value.is_zero() {
        assert!(Dom::ZZ_I.is_one(&Dom::ZZ_I.gcd(&n, &d)));
    }
    // The same element as by division in the field.
    let whole = |c: &Coef| field.convert_from(c, &Dom::ZZ_I).unwrap();
    assert_eq!(field.quo(&whole(&n), &whole(&d)).unwrap(), found);
}

#[test]
fn gaussian_numbers_are_in_a_fraction_field() {
    for names in [&["x"][..], &["x", "y", "z"]] {
        for (re, im) in [
            (q(0, 1), q(0, 1)),
            (q(1, 2), q(0, 1)),
            (q(-3, 4), q(0, 1)),
            (q(0, 1), q(1, 4)),
            (q(0, 1), q(-5, 6)),
            (q(1, 2), q(1, 2)),
            (q(2, 1), q(-3, 1)),
        ] {
            check(names, re, im);
        }
        let field = Dom::Frac(ring(names, &Dom::ZZ_I));
        assert_eq!(
            field.convert_from(&Coef::Rat(q(-3, 4)), &Dom::QQ).unwrap(),
            field
                .convert_from(&gq(q(-3, 4), q(0, 1)), &Dom::QQ_I)
                .unwrap(),
        );
    }
}

/// What `ZZ` takes from the rational numbers, `ZZ_I` takes from the Gaussian
/// ones, and what it refuses is refused.
#[test]
fn both_rings_of_integers_take_the_same() {
    let outcomes = |z: &Dom, k: &Dom| {
        let (half, two) = (k.convert_from(&Coef::Rat(q(1, 2)), &Dom::QQ), k.from_int(2));
        let half = half.unwrap();
        let mut out = vec![];
        for names in [&["x"][..], &["x", "y"]] {
            let (rz, rk) = (ring(names, z), ring(names, k));
            let polynomial = SPoly::generator(&rk, 0).mul_ground(&half);
            let from = [
                (k.clone(), half.clone()),
                (k.clone(), two.clone()),
                (
                    Dom::Poly(rk.clone()),
                    Coef::Poly(Arc::new(polynomial.clone())),
                ),
                (
                    Dom::Frac(rk.clone()),
                    Coef::Frac(Arc::new(SFrac::from_poly(polynomial).unwrap())),
                ),
            ];
            for to in [z.clone(), Dom::Poly(rz.clone()), Dom::Frac(rz.clone())] {
                for (k0, a) in &from {
                    out.push(to.convert_from(a, k0).is_ok());
                }
            }
        }
        out
    };
    assert_eq!(
        outcomes(&Dom::ZZ_I, &Dom::QQ_I),
        outcomes(&Dom::ZZ, &Dom::QQ)
    );
}

proptest! {
    #[test]
    fn a_gaussian_number_keeps_its_value(
        a in -60i64..60, b in 1i64..40, c in -60i64..60, d in 1i64..40
    ) {
        check(&["x", "y"], q(a, b), q(c, d));
    }
}
