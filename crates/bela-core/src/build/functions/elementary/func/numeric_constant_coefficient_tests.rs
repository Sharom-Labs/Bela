use super::*;

fn general_coefficient(c: &Context, e: &Expr, special: Special) -> Option<Expr> {
    let constant = c.special(special);
    let coefficient = c.extract_multiplicatively(e, &constant)?;
    let contains =
        crate::traverse::post_order(std::slice::from_ref(&coefficient)).contains(&constant);
    (!coefficient.is_zero() && !contains).then_some(coefficient)
}

#[test]
fn structural_coefficients_match_general_extraction() {
    let c = Context::new();
    let coefficients = [
        c.int(-3),
        c.zero(),
        c.one(),
        c.int(7),
        c.rational(1, 2).unwrap(),
        c.rational(-7, 3).unwrap(),
        c.float(1.25),
        c.integer((num_bigint::BigInt::from(1) << 257) + 3),
        c.symbol("x"),
    ];
    for special in [
        Special::Pi,
        Special::ImaginaryUnit,
        Special::E,
        Special::Infinity,
        Special::NaN,
    ] {
        for target in [Special::Pi, Special::ImaginaryUnit, Special::E] {
            let constant = c.special(target);
            assert_eq!(
                c.as_coefficient(&constant, special),
                general_coefficient(&c, &constant, special)
            );
            for coefficient in &coefficients {
                let expressions = [
                    coefficient.clone(),
                    c.mul_(vec![coefficient.clone(), constant.clone()]),
                    c.raw_mul(vec![coefficient.clone(), constant.clone()]),
                    c.raw_mul(vec![constant.clone(), coefficient.clone()]),
                ];
                for e in expressions {
                    assert_eq!(
                        c.as_coefficient(&e, special),
                        general_coefficient(&c, &e, special),
                        "extracting {special:?} from {e}"
                    );
                }
            }
        }
    }
}

#[test]
fn exact_pi_coefficients_reduce_modulo_two() {
    let c = Context::new();
    let pi = c.special(Special::Pi);
    for denominator in 1..12i64 {
        for numerator in -23..24i64 {
            let coefficient = c.rational(numerator, denominator).unwrap();
            let angle = c.mul_(vec![coefficient, pi.clone()]);
            let expected = c
                .rational(numerator.rem_euclid(2 * denominator), denominator)
                .unwrap();
            assert_eq!(c.pi_coeff(&angle), Some(expected));
        }
    }
    let large = c.integer((num_bigint::BigInt::from(1) << 257) + 3);
    let angle = c.mul_(vec![large, pi]);
    assert_eq!(c.pi_coeff(&angle), Some(c.one()));
}
