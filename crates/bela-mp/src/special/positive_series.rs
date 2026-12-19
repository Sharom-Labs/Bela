//! One-pass enclosure and relative conditioning bound for a positive 2F1
//! with small exact rational arguments.
use num_traits::One;

use crate::int::{Int, bitcount};
use crate::mpf::{Mpf, Rnd, from_man_exp};

/// Both rounding of the sum and an upper bound on its sensitivity.
#[derive(Clone)]
pub struct ConditionedSeries {
    pub value: Mpf,
    /// Upper bound on log2 of the condition under relative perturbations.
    pub loss_bits: i64,
}

/// Round a positive `2F1` series only when the two independent fixed-point
/// endpoints give the same result. `args` holds the two upper parameters,
/// the lower parameter, and `z`, as exact numerator/denominator pairs.
/// Outside the supported box, or on overflow or a rounding tie, decline.
pub fn positive_2f1(args: [(u64, u64); 4], prec: i64) -> Option<ConditionedSeries> {
    if !(2..=512).contains(&prec) {
        return None;
    }
    let [(an, ad), (bn, bd), (cn, cd), (zn, zd)] = args;
    if [an, ad, bn, bd, cn, cd, zn, zd]
        .into_iter()
        .any(|v| v == 0 || v > 1 << 20)
        || [(an, ad), (bn, bd), (cn, cd)]
            .into_iter()
            .any(|(n, d)| 4 * n < d || n > 4 * d)
        || 8 * zn < zd
        || 2 * zn > zd
    {
        return None;
    }
    cached(Key::Hyper(args, prec), || hyper_sum(args, prec))
}

fn hyper_sum(args: [(u64, u64); 4], prec: i64) -> Option<ConditionedSeries> {
    let [(mut an, ad), (mut bn, bd), (mut cn, cd), (zn, zd)] = args;
    let up = zn * cd;
    let down = ad * bd * zd;
    let wp = (prec + 28) as usize;
    let unit = Int::one() << wp;
    let mut lo = unit.clone();
    let mut hi = unit.clone();
    let mut sumlo = unit.clone();
    let mut sumhi = unit;
    let mut weighted_hi = Int::from(0u8);
    for n in 1u64..=2048 {
        // Here the ratio is itself exact. Only the term, stored at scale
        // 2**wp, is rounded outward. Word bounds are checked before use.
        let num = (an * bn).checked_mul(up)?;
        let den = (cn * n).checked_mul(down)?;
        lo = (lo * num) / den;
        hi = ((hi * num) + (den - 1)) / den;
        sumlo += &lo;
        sumhi += &hi;
        weighted_hi += &hi * n; // z F'(z)

        // For k >= 20 the ratio is bounded by
        // (k+4)^2/(2*(k+1/4)*(k+1)) < 3/4. Consequently the ordinary
        // and weighted tails are bounded by 3 t_n and (3n+12)t_n.
        if n >= 20 && bitcount(&hi) <= 14 {
            let upper = sumhi + &hi * 3u8;
            weighted_hi += &hi * (3 * n + 12);
            // Relative condition is at most 4*zF'(z)/F(z), since each
            // relative derivative along a, b, or c contributes at most
            // k t_k to the magnitude of the kth term's sensitivity.
            let loss_bits = (bitcount(&weighted_hi) - bitcount(&sumlo) + 3).max(0);
            let lo = from_man_exp(sumlo, -(wp as i64), prec, Rnd::Nearest);
            let hi = from_man_exp(upper, -(wp as i64), prec, Rnd::Nearest);
            return (lo == hi).then_some(ConditionedSeries {
                value: lo,
                loss_bits,
            });
        }
        an += ad;
        bn += bd;
        cn += cd;
    }
    None
}

/// The single-residue Meijer G with no upper parameters and one lower
/// parameter `b`: `G^(1,0)_(0,1)(z | b) = z^b exp(-z)`. The direct series
/// for exp(z) is positive, and positive z^b has an integer-root enclosure.
pub fn positive_meijer_0f0(b: (u64, u64), z: (u64, u64), prec: i64) -> Option<ConditionedSeries> {
    let (bn, bd) = b;
    let (zn, zd) = z;
    if !(2..=512).contains(&prec)
        || bn == 0
        || bn > 16
        || bd == 0
        || bd > 16
        || zn == 0
        || zn > 1 << 20
        || zd == 0
        || zd > 1 << 20
        || 4 * bn < bd
        || bn > 4 * bd
        || 8 * zn < zd
        || 2 * zn > zd
    {
        return None;
    }
    cached(Key::Meijer(b, z, prec), || meijer_sum(b, z, prec))
}

fn meijer_sum((bn, bd): (u64, u64), (zn, zd): (u64, u64), prec: i64) -> Option<ConditionedSeries> {
    use num_integer::Integer as _;
    let wp = (prec + 28) as usize;
    let shift = wp * bd as usize;
    // Bound the exact integer-root work and the size of its argument.
    if shift + 21 * bn as usize > 900 {
        return None;
    }
    let scaled = (Int::from(zn).pow(bn as u32) << shift) / Int::from(zd).pow(bn as u32);
    let power_lo = scaled.nth_root(bd as u32);
    let power_hi = &power_lo + 1u8;
    let unit = Int::one() << wp;
    let mut elo = unit.clone();
    let mut ehi = unit.clone();
    let mut tlo = unit.clone();
    let mut thi = unit;
    for n in 1..=2048 {
        let den = zd * n;
        tlo = tlo * zn / den;
        thi = (thi * zn + (den - 1)) / den;
        elo += &tlo;
        ehi += &thi;
        if bitcount(&thi) <= 14 {
            ehi += thi; // subsequent term ratios are at most 1/2
            let value_lo = (power_lo << wp) / ehi;
            let value_hi = (power_hi << wp).div_ceil(&elo);
            let lo = from_man_exp(value_lo, -(wp as i64), prec, Rnd::Nearest);
            let hi = from_man_exp(value_hi, -(wp as i64), prec, Rnd::Nearest);
            // Relative conditioning is |b log(z)| + |b-z| < 17 here.
            return (lo == hi).then_some(ConditionedSeries {
                value: lo,
                loss_bits: 5,
            });
        }
    }
    None
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Key {
    Hyper([(u64, u64); 4], i64),
    Meijer((u64, u64), (u64, u64), i64),
}

fn cached(
    key: Key,
    compute: impl FnOnce() -> Option<ConditionedSeries>,
) -> Option<ConditionedSeries> {
    use std::collections::HashMap;
    use std::sync::{LazyLock, Mutex};
    static SUMS: LazyLock<Mutex<HashMap<Key, ConditionedSeries>>> =
        LazyLock::new(|| Mutex::new(HashMap::new()));
    if let Some(value) = SUMS.lock().expect("series cache").get(&key).cloned() {
        return Some(value);
    }
    let value = compute()?;
    let mut sums = SUMS.lock().expect("series cache");
    if sums.len() >= 64 {
        sums.clear();
    }
    sums.insert(key, value.clone());
    Some(value)
}
