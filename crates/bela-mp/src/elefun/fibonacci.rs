//! Real Fibonacci continuation, mpmath libelefun.mpf_fibonacci.
use super::{mpf_cos_pi, mpf_phi, mpf_pow};
use crate::int::{Int, bitcount, ifib};
use crate::mpf::*;
use num_traits::{Signed, ToPrimitive};

pub fn mpf_fibonacci(x: &Mpf, prec: i64, rnd: Rnd) -> MpResult<Mpf> {
    if x.man == Int::from(0) {
        return Ok(if x.is_ninf() { Mpf::nan() } else { x.clone() });
    }
    let size = (&x.exp + x.bc).abs();
    if x.exp >= 0 && (size < 10 || size <= bitcount(&Int::from(prec))) {
        let n = to_int(x, None)?;
        let mut value = ifib(n.abs().to_u64().ok_or(MpError::Overflow)?);
        if n.is_negative() && (&n % 2) == Int::from(0) {
            value = -value;
        }
        return Ok(from_int(value, prec, rnd));
    }
    // Cancellation near zero and amplification at large x both need size
    // extra bits. sqrt(5) is formed from phi at this same working precision.
    let wp = precision(&(size + prec + 20))?;
    let a = mpf_phi(wp, ROUND_FAST);
    let b = mpf_add(&mpf_shift(&a, 1), &Mpf::none(), wp, ROUND_FAST);
    let u = mpf_pow(&a, x, wp, ROUND_FAST)?;
    let v = mpf_cos_pi(x, wp, ROUND_FAST);
    let v = mpf_div(&v, &u, wp, ROUND_FAST)?;
    let u = mpf_sub(&u, &v, wp, ROUND_FAST);
    mpf_div(&u, &b, prec, rnd)
}
