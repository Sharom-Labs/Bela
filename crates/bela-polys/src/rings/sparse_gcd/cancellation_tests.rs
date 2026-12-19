use super::*;
use crate::rings::Gen;

// Former bounded loop: every leading cancellation multiplies and adds.
fn reference(source: &SPoly, divisor: &SPoly) -> PResult<Option<SPoly>> {
    if divisor.is_zero() {
        return Ok(None);
    }
    let term_limit = 4 * source.terms.len() + 64;
    let limit = term_limit.min(65536);
    let mut work = 16usize
        .saturating_mul(source.terms.len().saturating_add(divisor.terms.len()))
        .saturating_add(256);
    let mut pending = source.clone();
    let mut quotient = SPoly::zero(&source.ring);
    let (dm, dc) = divisor.lt();
    let k = source.k();
    for _ in 0..limit {
        let Some((m, c)) = pending.leading_term() else {
            return Ok(Some(quotient));
        };
        if pending.terms.len() > term_limit || !bounded(c) {
            return Ok(None);
        }
        let Some((delta, value)) = source.term_div((m, c), (&dm, &dc))? else {
            return Ok(None);
        };
        let Some(remaining) = work.checked_sub(divisor.terms.len()) else {
            return Ok(None);
        };
        work = remaining;
        quotient.iadd_term(delta.clone(), value.clone());
        let negative = k.neg(&value);
        for (m, c) in divisor.terms.iter() {
            let Some(shifted) = m
                .iter()
                .zip(&delta)
                .map(|(a, b)| a.checked_add(*b))
                .collect::<Option<Vec<_>>>()
            else {
                return Ok(None);
            };
            pending.iadd_term(shifted, k.mul(c, &negative));
        }
    }
    Ok(pending.is_zero().then_some(quotient))
}

#[test]
fn proved_leading_cancellation_matches_the_former_bounded_loop() {
    for k in [Dom::ZZ, Dom::QQ] {
        for order in [
            MonomialOrder::Lex,
            MonomialOrder::Grlex,
            MonomialOrder::Grevlex,
        ] {
            let ring =
                PolyRing::with_order(vec![Gen::named("x"), Gen::named("y")], k.clone(), order);
            let x = SPoly::generator(&ring, 0);
            let y = SPoly::generator(&ring, 1);
            let one = SPoly::one(&ring);
            let divisors = [x.add(&y), x.sub(&y).add(&one), x.mul(&y).sub(&one)];
            for divisor in divisors {
                for n in -3..=3 {
                    let quotient = x.pow(3).add(&y.mul_ground(&k.from_int(n))).add(&one);
                    let exact = divisor.mul(&quotient);
                    for source in [exact.clone(), exact.add(&one), SPoly::zero(&ring)] {
                        assert_eq!(
                            source.exact_div_bounded(&divisor).unwrap(),
                            reference(&source, &divisor).unwrap()
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn noncanonical_integer_coefficients_in_a_field_keep_the_old_fallback() {
    let ring = PolyRing::new(vec![Gen::named("x")], Dom::QQ);
    let source = SPoly::from_terms(&ring, [(vec![1], Coef::int(3))]);
    let divisor = SPoly::from_terms(&ring, [(vec![1], Coef::int(2))]);
    assert_eq!(
        source.exact_div_bounded(&divisor).unwrap(),
        reference(&source, &divisor).unwrap()
    );
}
