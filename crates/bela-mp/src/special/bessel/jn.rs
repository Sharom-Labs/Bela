//! `mpf_besseljn` and `mpc_besseljn` (`mpmath/libmp/libhyper.py`): the
//! fixed-point power series of `J_n(x)` for an integer order, behind
//! mpmath's fast path `ctx._besselj(n, z)`.

use num_integer::Integer;
use num_traits::{One, Signed, Zero};

use crate::int::{Int, bitcount, ifac, shl, shr};
use crate::mpc::{Mpc, complex_int_pow};
use crate::mpf::{Mpf, Rnd, from_man_exp, to_fixed};

/// `x**n // ifac(n) >> ((n-1)*wp + n)`: the first term of the series.
fn first_term(xn: &Int, n: i64, wp: i64) -> Int {
    shr(&xn.div_floor(&ifac(n as u64)), (n - 1) * wp + n)
}

/// `mpf_besseljn(n, x, prec, rounding)`.
pub(crate) fn mpf_besseljn(n: i64, x: &Mpf, prec: i64, rnd: Rnd) -> Mpf {
    let prec = prec + 50;
    let negate = n < 0 && n & 1 == 1;
    let mag = x.exp.clone() + x.bc;
    let n = n.abs();
    let mut wp = prec + 20 + n * bitcount(&Int::from(n));
    if mag < 0 {
        wp = match crate::mpf::precision(&(wp - n * mag)) {
            Ok(p) => p,
            Err(e) => return crate::mpf::finish(Err(e)),
        };
    }
    let x = to_fixed(x, wp);
    let x2 = shr(&(&x * &x), wp);
    let mut s = if n == 0 {
        shl(&Int::one(), wp)
    } else {
        first_term(&num_traits::pow(x.clone(), n as usize), n, wp)
    };
    let mut t = s.clone();
    let mut k: i64 = 1;
    while !t.is_zero() {
        let d = Int::from(-4 * k) * Int::from(k + n);
        t = shr(&(&t * &x2).div_floor(&d), wp);
        s += &t;
        k += 1;
    }
    if negate {
        s = -s;
    }
    from_man_exp(s, -wp, prec, rnd)
}

/// `mpc_besseljn(n, z, prec, rounding)`.
pub(crate) fn mpc_besseljn(n: i64, z: &Mpc, prec: i64, rnd: Rnd) -> Mpc {
    let negate = n < 0 && n & 1 == 1;
    let n = n.abs();
    let origprec = prec;
    let (zre, zim) = z;
    let mag = (zre.exp.clone() + zre.bc).max(zim.exp.clone() + zim.bc);
    let mut prec = prec + 20 + n * bitcount(&Int::from(n)) + mag.abs();
    if mag < 0 {
        prec -= n * mag;
    }
    let prec = match crate::mpf::precision(&prec) {
        Ok(p) => p,
        Err(e) => {
            let v = crate::mpf::finish(Err(e));
            return (v.clone(), v);
        }
    };
    let zre = to_fixed(zre, prec);
    let zim = to_fixed(zim, prec);
    let z2re = shr(&(&zre * &zre - &zim * &zim), prec);
    let z2im = shr(&(&zre * &zim), prec - 1);
    let (mut sre, mut sim) = if n == 0 {
        (shl(&Int::one(), prec), Int::zero())
    } else {
        let (re, im) = complex_int_pow(&zre, &zim, n);
        (first_term(&re, n, prec), first_term(&im, n, prec))
    };
    let (mut tre, mut tim) = (sre.clone(), sim.clone());
    let three = Int::from(3);
    let mut k: i64 = 1;
    while tre.abs() + tim.abs() > three {
        let p = Int::from(-4 * k) * Int::from(k + n);
        let nre = &tre * &z2re - &tim * &z2im;
        let nim = &tim * &z2re + &tre * &z2im;
        tre = shr(&nre.div_floor(&p), prec);
        tim = shr(&nim.div_floor(&p), prec);
        sre += &tre;
        sim += &tim;
        k += 1;
    }
    if negate {
        sre = -sre;
        sim = -sim;
    }
    (
        from_man_exp(sre, -prec, origprec, rnd),
        from_man_exp(sim, -prec, origprec, rnd),
    )
}
