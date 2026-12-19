//! Real Jacobi elliptic functions by descending the arithmetic-geometric
//! mean (DLMF 22.20(ii)). The angle is unwrapped: asin(sn(x|m)) loses whole
//! turns and is not the continuous amplitude.
use crate::elefun as ef;
use crate::wide_mpf as mp;
use crate::{MpResult, Mpf, Rnd};

const R: Rnd = Rnd::Nearest;

/// Return (sn, cn, dn, am) for finite real x and m <= 1. For other
/// branches, or a computation outside the guard budget, decline.
pub fn jacobi_elliptic(x: &Mpf, m: &Mpf, p: i64) -> MpResult<Option<[Mpf; 4]>> {
    let one = Mpf::one();
    if x.is_special() || m.is_special() || mp::mpf_cmp(m, &one) > 0 {
        return Ok(None);
    }
    if *m == one {
        let (cosh, sinh) = ef::mpf_cosh_sinh(x, p, R);
        let cn = mp::mpf_div(&one, &cosh, p, R)?;
        let sn = ef::mpf_tanh(x, p, R);
        let am = ef::mpf_atan2(&sinh, &one, p, R)?;
        return Ok(Some([sn, cn.clone(), cn, am]));
    }
    let complement = mp::mpf_sub(&one, m, p, R)?;
    let mut a = one;
    let mut b = mp::mpf_sqrt(&complement, p, R)?;
    let mut ratios = Vec::new();
    // Quadratic convergence once the means approach one another, with a
    // bounded iteration count even for extreme parameters.
    while a != b {
        if ratios.len() == 128 {
            return Ok(None);
        }
        let next_a = mp::mpf_shift(&mp::mpf_add(&a, &b, p, R)?, -1);
        let c = mp::mpf_shift(&mp::mpf_sub(&a, &b, p, R)?, -1);
        let ratio = mp::mpf_div(&c, &next_a, p, R)?;
        // A one-ulp difference between the means need not round to zero.
        if ratio.is_zero() || &ratio.exp + ratio.bc <= -p {
            a = next_a;
            break;
        }
        ratios.push(ratio);
        b = mp::mpf_sqrt(&mp::mpf_mul(&a, &b, p, R), p, R)?;
        a = next_a;
    }
    let mut phi = mp::mpf_shift(&mp::mpf_mul(&a, x, p, R), ratios.len() as i64);
    for ratio in ratios.iter().rev() {
        let s = ef::mpf_sin(&phi, p, R);
        let delta = ef::mpf_asin(&mp::mpf_mul(ratio, &s, p, R), p, R)?;
        phi = mp::mpf_shift(&mp::mpf_add(&phi, &delta, p, R)?, -1);
    }
    let (cn, sn) = ef::mpf_cos_sin_pair(&phi, p, R);
    // cos(phi)^2 + (1 - m) sin(phi)^2 avoids cancellation near m = 1.
    let scaled_sine = mp::mpf_mul(&mp::mpf_sqrt(&complement, p, R)?, &sn, p, R);
    let dn = mp::mpf_hypot(&cn, &scaled_sine, p, R)?;
    Ok(Some([sn, cn, dn, phi]))
}
