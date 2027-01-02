//! #27974: exact recoupling first, one final precision rounding.
use bela_core::number::Number;
use bela_core::{Context, Expr, Result};
#[allow(unused_imports)]
use bela_physics::prelude::*;
use num_bigint::BigInt;
use num_integer::Integer;
use num_rational::BigRational as Q;
use num_traits::{One, Signed};

fn pow2(exp: i64) -> Q {
    if exp >= 0 {
        Q::from_integer(BigInt::one() << exp as usize)
    } else {
        Q::new(BigInt::one(), BigInt::one() << (-exp) as usize)
    }
}

// Integer division and ties-to-even, independent of the engine's evalf/mpf code.
fn nearest(q: &Q, bits: i64) -> Q {
    let a = q.abs();
    let mut exponent = a.numer().bits() as i64 - a.denom().bits() as i64;
    if pow2(exponent) > a {
        exponent -= 1;
    }
    let ulp = pow2(exponent - bits + 1);
    let scaled = a / &ulp;
    let (mut n, rem) = scaled.numer().div_rem(scaled.denom());
    let twice = rem * 2;
    if twice > *scaled.denom() || (twice == *scaled.denom() && n.is_odd()) {
        n += 1;
    }
    let rounded = Q::from_integer(n) * ulp;
    if q.is_negative() { -rounded } else { rounded }
}

fn dyadic(e: &Expr) -> (Q, i64) {
    let Some(Number::Float(f)) = e.as_number() else {
        panic!("expected a rounded Float, got {e:?}");
    };
    let m = f.mpf();
    let sign = if m.sign == 0 { 1 } else { -1 };
    (
        Q::from_integer(&m.man * sign) * pow2(m.exp.to_i64().unwrap()),
        f.prec(),
    )
}

fn half_args(c: &Context, doubled: [i64; 9]) -> Result<[Expr; 9]> {
    let values: Vec<_> = doubled
        .into_iter()
        .map(|j| c.div(&c.integer(j), &c.integer(2)))
        .collect::<Result<_>>()?;
    Ok(values.try_into().unwrap())
}

#[test]
fn both_original_doc_examples_round_to_nearest_at_every_precision() -> Result<()> {
    bela_evalf::install();
    let c = Context::new();
    // Independent factorial/Racah certificates: sums 0+1/18 and 1/9+1/18.
    for (doubled, denominator) in [
        ([2, 2, 2, 2, 2, 2, 2, 2, 0], 18),
        ([1, 1, 0, 1, 3, 2, 0, 2, 2], 6),
    ] {
        let args = half_args(&c, doubled)?;
        let exact = c.div(&c.one(), &c.integer(denominator))?;
        assert_eq!(c.wigner_9j(&args, None)?, exact);
        assert_eq!(c.wigner_9j(&args, Some(0))?, exact);
        let q = Q::new(1.into(), denominator.into());
        for digits in [1, 2, 4, 15, 32, 64, 100] {
            let (actual, bits) = dyadic(&c.wigner_9j(&args, Some(digits))?);
            if digits == 64 {
                assert_eq!(bits, 216);
            }
            assert_eq!(
                actual,
                nearest(&q, bits),
                "digits={digits}, 1/{denominator}"
            );
        }
    }
    Ok(())
}

#[test]
fn exact_cancellation_stays_exact_with_prec_and_controls_are_unchanged() -> Result<()> {
    let c = Context::new();
    let args = std::array::from_fn(|_| c.integer(5));
    for prec in [None, Some(0), Some(4), Some(64)] {
        assert_eq!(c.wigner_9j(&args, prec)?, c.zero());
    }
    let half = half_args(&c, [0, 0, 0, 0, 1, 1, 0, 1, 1])?;
    assert_eq!(c.wigner_9j(&half, None)?, c.div(&c.one(), &c.integer(2))?);
    let three = std::array::from_fn(|_| c.integer(3));
    let minus_fourteenth = c.div(&c.integer(-1), &c.integer(14))?;
    assert_eq!(c.racah(&three, None)?, minus_fourteenth);
    assert_eq!(c.wigner_6j(&three, None)?, minus_fourteenth);
    let five = std::array::from_fn(|_| c.integer(5));
    assert_eq!(c.wigner_6j(&five, None)?, c.div(&c.one(), &c.integer(52))?);
    Ok(())
}
