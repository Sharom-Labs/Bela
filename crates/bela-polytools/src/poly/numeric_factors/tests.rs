use super::*;
use crate::expr::Context;

#[test]
fn binary_coefficients_preserve_close_distinct_roots() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    for (precision, exponent) in [(53, 20u32), (53, 50), (120, 80)] {
        let denominator = BigInt::from(2).pow(exponent);
        let dom = Dom::RR(precision);
        let coefficients = [
            BigRational::from_integer(BigInt::from(1)),
            BigRational::from_integer(BigInt::from(-2)),
            BigRational::new(&denominator - 1, denominator),
        ];
        let p = Poly {
            rep: Dmp::L(
                coefficients
                    .into_iter()
                    .map(|q| dom.convert_from(&Coef::Rat(q), &Dom::QQ).unwrap())
                    .collect(),
            ),
            gens: vec![c.symbol("x")],
            dom,
        };
        let factors = c.poly_numeric_real_factors(&p).unwrap();
        assert_eq!(factors.len(), 2);
        for (factor, multiplicity) in factors {
            assert_eq!(multiplicity, 1);
            assert_eq!(factor.rep.leaf().len(), 2);
            assert_eq!(factor.dom, p.dom);
        }
    }
}

#[test]
fn genuine_repeated_roots_keep_their_multiplicity() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let dom = Dom::RR(53);
    let p = Poly {
        rep: Dmp::L(
            [1, -2, 1]
                .into_iter()
                .map(|n| {
                    dom.convert_from(&Coef::Int(BigInt::from(n)), &Dom::ZZ)
                        .unwrap()
                })
                .collect(),
        ),
        gens: vec![c.symbol("x")],
        dom,
    };
    let factors = c.poly_numeric_real_factors(&p).unwrap();
    assert_eq!(factors.len(), 1);
    assert_eq!(factors[0].1, 2);
    assert_eq!(factors[0].0.rep.leaf().len(), 2);
}
