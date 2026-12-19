//! A cheap all-real certificate for exact polynomials whose roots interlace
//! a cosine mesh. Only dyadic signs count; mesh construction in f64 merely
//! proposes split points. Fall back if even one interval is inconclusive.
use num_bigint::{BigInt, Sign};
use bela_mp::mpf::{self as mp, Mpf, Rnd};

const SHIFT: u32 = 52;
const SCALE: i64 = 1 << SHIFT;

pub(super) fn rounded_real_roots(coeffs: &[BigInt], prec: i64) -> Option<Vec<Mpf>> {
    let n = coeffs.len().checked_sub(1)?;
    if !(32..=128).contains(&n)
        || !(4..=26).contains(&prec)
        || coeffs[0].sign() == Sign::NoSign
        || coeffs.iter().any(|c| c.bits() > 1024)
    {
        return None;
    }
    // Evaluate q^n P(k/q) by an integer Horner scheme, q = 2^52.
    let scaled: Vec<_> = coeffs
        .iter()
        .enumerate()
        .map(|(i, c)| c << (i * SHIFT as usize))
        .collect();
    let sign = |k: i64| {
        scaled[1..]
            .iter()
            .fold(scaled[0].clone(), |v, a| v * k + a)
            .sign()
    };
    let mut lo = -SCALE;
    let mut sl = sign(lo);
    let mut brackets = Vec::with_capacity(n);
    for i in 1..=n {
        let theta = std::f64::consts::PI * i as f64 / n as f64;
        let hi = if i == n {
            SCALE
        } else {
            (-theta.cos() * SCALE as f64).round() as i64
        };
        let sh = sign(hi);
        if lo >= hi || sl == sh || [sl, sh].contains(&Sign::NoSign) {
            return None;
        }
        brackets.push((lo, hi, sl));
        (lo, sl) = (hi, sh);
    }
    // There are n disjoint sign changes for a degree-n polynomial. Each
    // encloses exactly one simple root, and these exhaust the degree.
    let round = |v| mp::mpf_shift(&mp::from_int(v, prec, Rnd::Nearest), -i64::from(SHIFT));
    let chop = 1_i64 << (i64::from(SHIFT) + 1 - prec);
    brackets
        .into_iter()
        .map(|(mut lo, mut hi, sl)| {
            loop {
                // Match the absolute cleanup threshold without making a decision
                // for an enclosure straddling either boundary.
                if lo > -chop && hi < chop {
                    break Some(Mpf::zero());
                }
                if hi <= -chop || lo >= chop {
                    let down = round(lo);
                    if down == round(hi) {
                        break Some(down);
                    }
                }
                if hi - lo <= 1 {
                    break None;
                }
                let mid = lo + (hi - lo) / 2;
                match sign(mid) {
                    Sign::NoSign => {
                        break Some(if mid.abs() < chop {
                            Mpf::zero()
                        } else {
                            round(mid)
                        });
                    }
                    sm if sm == sl => lo = mid,
                    _ => hi = mid,
                }
            }
        })
        .collect()
}
