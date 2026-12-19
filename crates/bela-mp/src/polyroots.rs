//! `mpmath.polyroots` (`mpmath/calculus/polynomials.py`): all roots of a
//! polynomial by the Durand-Kerner iteration, with mpmath's precision
//! handling, starting points, cleanup and ordering.

use crate::mpc::{self as mc, Mpc};
use crate::mpf::{self as mp, Mpf, Rnd};

const RND: Rnd = Rnd::Nearest;

/// A coefficient: real (`mpf`) or complex (`mpc`), as mpmath keeps them.
#[derive(Clone, Debug, PartialEq)]
pub enum Num {
    Real(Mpf),
    Complex(Mpc),
}

impl Num {
    fn as_mpc(&self) -> Mpc {
        match self {
            Num::Real(x) => (x.clone(), Mpf::zero()),
            Num::Complex(z) => z.clone(),
        }
    }

    /// `ctx._re(x)` and `ctx._im(x)`.
    pub fn re(&self) -> Mpf {
        match self {
            Num::Real(x) => x.clone(),
            Num::Complex(z) => z.0.clone(),
        }
    }

    pub fn im(&self) -> Mpf {
        match self {
            Num::Real(_) => Mpf::zero(),
            Num::Complex(z) => z.1.clone(),
        }
    }

    fn is_zero(&self) -> bool {
        match self {
            Num::Real(x) => x == &Mpf::zero(),
            Num::Complex((re, im)) => re == &Mpf::zero() && im == &Mpf::zero(),
        }
    }

    fn abs(&self, prec: i64) -> Mpf {
        match self {
            Num::Real(x) => mp::mpf_abs(x, prec, RND),
            Num::Complex(z) => mc::mpc_abs(z, prec, RND).expect("finite"),
        }
    }

    fn pos(&self, prec: i64) -> Num {
        match self {
            Num::Real(x) => Num::Real(mp::mpf_pos(x, prec, RND)),
            Num::Complex(z) => Num::Complex(mc::mpc_pos(z, prec, RND)),
        }
    }
}

/// `NoConvergence` from `polyroots`.
#[derive(Debug)]
pub struct NoConvergence(pub String);

/// `x*y` for mpmath numbers (`mpf*mpc` is `mpc_mul_mpf`).
fn mul(x: &Num, y: &Num, prec: i64) -> Num {
    match (x, y) {
        (Num::Real(a), Num::Real(b)) => Num::Real(mp::mpf_mul(a, b, prec, RND)),
        (Num::Complex(z), Num::Real(b)) | (Num::Real(b), Num::Complex(z)) => {
            Num::Complex(mc::mpc_mul_mpf(z, b, prec, RND))
        }
        (Num::Complex(z), Num::Complex(w)) => Num::Complex(mc::mpc_mul(z, w, prec, RND)),
    }
}

/// `x + y` (`mpf + mpc` is `mpc_add_mpf`).
fn add(x: &Num, y: &Num, prec: i64) -> Num {
    match (x, y) {
        (Num::Real(a), Num::Real(b)) => Num::Real(mp::mpf_add(a, b, prec, RND)),
        (Num::Complex(z), Num::Real(b)) | (Num::Real(b), Num::Complex(z)) => {
            Num::Complex(mc::mpc_add_mpf(z, b, prec, RND))
        }
        (Num::Complex(z), Num::Complex(w)) => Num::Complex(mc::mpc_add(z, w, prec, RND)),
    }
}

/// `x / y`.
fn div(x: &Num, y: &Num, prec: i64) -> Option<Num> {
    match (x, y) {
        (Num::Real(a), Num::Real(b)) => mp::mpf_div(a, b, prec, RND).ok().map(Num::Real),
        (Num::Complex(z), Num::Real(b)) => mc::mpc_div_mpf(z, b, prec, RND).ok().map(Num::Complex),
        (Num::Real(a), Num::Complex(w)) => mc::mpc_div(&(a.clone(), Mpf::zero()), w, prec, RND)
            .ok()
            .map(Num::Complex),
        (Num::Complex(z), Num::Complex(w)) => mc::mpc_div(z, w, prec, RND).ok().map(Num::Complex),
    }
}

/// `ctx.polyval(coeffs, x)`: Horner's rule.
fn polyval(coeffs: &[Num], x: &Num, prec: i64) -> Num {
    let mut p = coeffs[0].clone();
    for c in &coeffs[1..] {
        p = add(c, &mul(x, &p, prec), prec);
    }
    p
}

/// CPython's `complex.__mul__` (`_Py_c_prod`).
fn c_prod(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0)
}

/// CPython's `(0.4+0.9j)**n`: repeated squaring for `n <= 100`
/// (`c_powu`), else `_Py_c_pow`.
fn start_point(n: usize) -> (f64, f64) {
    let x = (0.4f64, 0.9f64);
    if n <= 100 {
        let (mut r, mut p) = ((1.0f64, 0.0f64), x);
        let mut mask = 1usize;
        while mask <= n {
            if n & mask != 0 {
                r = c_prod(r, p);
            }
            mask <<= 1;
            p = c_prod(p, p);
        }
        return r;
    }
    let vabs = x.0.hypot(x.1);
    let len = vabs.powf(n as f64);
    let at = x.1.atan2(x.0);
    let phase = at * n as f64;
    (len * phase.cos(), len * phase.sin())
}

/// `mpmath.polyroots(coeffs, maxsteps, cleanup, extraprec)` at working
/// precision `prec` (the context's `prec`); the leading coefficient first.
pub fn polyroots(
    coeffs: &[Num],
    prec: i64,
    maxsteps: usize,
    cleanup: bool,
    extraprec: i64,
) -> Result<Vec<Num>, NoConvergence> {
    polyroots_impl(coeffs, prec, maxsteps, cleanup, extraprec, false)
}

/// Durand-Kerner with a product denominator: one complex division per root
/// update rather than one per root pair. This has different intermediate
/// rounding from mpmath's sequential divisions. Use with guard precision
/// for polynomial root finding, not for the bit-compatible mpmath API.
pub fn polyroots_product(
    coeffs: &[Num],
    prec: i64,
    maxsteps: usize,
    cleanup: bool,
    extraprec: i64,
) -> Result<Vec<Num>, NoConvergence> {
    polyroots_impl(coeffs, prec, maxsteps, cleanup, extraprec, true)
}

fn polyroots_impl(
    coeffs: &[Num],
    prec: i64,
    maxsteps: usize,
    cleanup: bool,
    extraprec: i64,
    product_denominator: bool,
) -> Result<Vec<Num>, NoConvergence> {
    if coeffs.len() <= 1 {
        return Ok(vec![]);
    }
    let orig = prec;
    // `+ctx.eps` with `eps = 2**(1 - prec)`.
    let tol = mp::mpf_shift(&mp::from_int(1, orig, RND), 1 - orig);
    let wp = prec + extraprec;
    let deg = coeffs.len() - 1;
    let lead = coeffs[0].pos(wp);
    let is_one = lead.re() == mp::from_int(1, wp, RND) && lead.im() == Mpf::zero();
    let coeffs: Vec<Num> = if is_one {
        coeffs.iter().map(|c| c.pos(wp)).collect()
    } else {
        coeffs
            .iter()
            .map(|c| div(c, &lead, wp).expect("nonzero leading coefficient"))
            .collect()
    };
    let mut roots: Vec<Num> = (0..deg)
        .map(|n| {
            let (re, im) = start_point(n);
            Num::Complex((mp::from_float(re, wp, RND), mp::from_float(im, wp, RND)))
        })
        .collect();
    let mut err: Vec<Mpf> = vec![mp::from_int(1, wp, RND); deg];
    let max_err = |err: &[Mpf]| -> Mpf {
        let mut m = err[0].clone();
        for e in &err[1..] {
            if mp::mpf_lt(&m, e) {
                m = e.clone();
            }
        }
        mp::mpf_abs(&m, wp, RND)
    };
    for _ in 0..maxsteps {
        if mp::mpf_lt(&max_err(&err), &tol) {
            break;
        }
        for i in 0..deg {
            let p = roots[i].clone();
            let mut x = polyval(&coeffs, &p, wp);
            if product_denominator {
                let mut denominator = Num::Real(mp::from_int(1, wp, RND));
                for (j, rj) in roots.iter().enumerate() {
                    if i != j {
                        let d = sub(&p, rj, wp);
                        // The sequential algorithm skips zero divisors. Keep
                        // that behavior for coincident starting/iterated roots.
                        if !d.is_zero() {
                            denominator = mul(&denominator, &d, wp);
                        }
                    }
                }
                x = div(&x, &denominator, wp)
                    .ok_or_else(|| NoConvergence("singular root update".into()))?;
            } else {
                for (j, rj) in roots.iter().enumerate() {
                    if i != j {
                        let d = sub(&p, rj, wp);
                        if let Some(q) = div(&x, &d, wp) {
                            x = q;
                        }
                    }
                }
            }
            roots[i] = sub(&p, &x, wp);
            err[i] = x.abs(wp);
        }
    }
    if !mp::mpf_lt(&max_err(&err), &tol) {
        return Err(NoConvergence(format!(
            "Didn't converge in maxsteps={maxsteps} steps."
        )));
    }
    if cleanup {
        for r in roots.iter_mut() {
            if mp::mpf_lt(&r.abs(wp), &tol) {
                *r = Num::Real(Mpf::zero());
            } else if mp::mpf_lt(&mp::mpf_abs(&r.im(), wp, RND), &tol) {
                *r = Num::Real(r.re());
            } else if mp::mpf_lt(&mp::mpf_abs(&r.re(), wp, RND), &tol) {
                *r = Num::Complex((Mpf::zero(), r.im()));
            }
        }
    }
    // `roots.sort(key=lambda x: (abs(ctx._im(x)), ctx._re(x)))`, stable.
    roots.sort_by(|a, b| {
        let (ai, bi) = (mp::mpf_abs(&a.im(), wp, RND), mp::mpf_abs(&b.im(), wp, RND));
        mp::mpf_cmp(&ai, &bi)
            .cmp(&0)
            .then_with(|| mp::mpf_cmp(&a.re(), &b.re()).cmp(&0))
    });
    Ok(roots.iter().map(|r| r.pos(orig)).collect())
}

/// `x - y` (`mpc - mpf` is `mpc_sub_mpf`).
fn sub(x: &Num, y: &Num, prec: i64) -> Num {
    match (x, y) {
        (Num::Real(a), Num::Real(b)) => Num::Real(mp::mpf_sub(a, b, prec, RND)),
        (Num::Complex(z), Num::Real(b)) => Num::Complex(mc::mpc_sub_mpf(z, b, prec, RND)),
        (Num::Real(a), Num::Complex(w)) => {
            Num::Complex(mc::mpc_sub(&(a.clone(), Mpf::zero()), w, prec, RND))
        }
        (Num::Complex(z), Num::Complex(w)) => Num::Complex(mc::mpc_sub(z, w, prec, RND)),
    }
}

/// The parts as an `Mpc`, for callers.
pub fn as_mpc(x: &Num) -> Mpc {
    x.as_mpc()
}
