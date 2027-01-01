//! `mpmath.polyroots` (`mpmath/calculus/polynomials.py`): all roots of a
//! polynomial by the Durand-Kerner iteration, with mpmath's precision
//! handling, starting points, cleanup and ordering.

use num_bigint::BigInt;
use num_integer::Integer;
use num_traits::ToPrimitive;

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

/// One in [`log2`].
const UNIT: i64 = 1 << 20;

/// The binary logarithm of a finite `x > 0` in units of `1/UNIT`, for
/// estimates. An integer, as an exponent can have any size.
fn log2(x: &Mpf) -> BigInt {
    let high = mp::mpf_pos(x, 53, RND);
    let shift = high.exp.to_big() + high.bc;
    let fraction = mp::to_float(&mp::mpf_shift(&high, -shift.clone()), RND);
    shift * UNIT + (fraction.log2() * UNIT as f64) as i64
}

/// The roots with an error relative to each root, not to 1 as in
/// [`polyroots`]: for roots of very different or very small sizes. The
/// iteration starts at the sizes that the Newton polygon of the coefficients
/// gives (as in Bini's algorithm). The first and last coefficient must not be
/// zero.
pub fn polyroots_relative(
    coeffs: &[Num],
    prec: i64,
    maxsteps: usize,
    extraprec: i64,
) -> Result<Vec<Num>, NoConvergence> {
    let fail = || NoConvergence(format!("Didn't converge in maxsteps={maxsteps} steps."));
    if coeffs.len() <= 1 {
        return Ok(vec![]);
    }
    let wp = prec + extraprec;
    let lead = &coeffs[0];
    let monic = coeffs
        .iter()
        .map(|c| div(c, lead, wp))
        .collect::<Option<Vec<_>>>()
        .ok_or_else(fail)?;
    // The upper hull of the points (i, log2 |c_i|).
    let mut hull: Vec<(usize, BigInt)> = vec![];
    for (i, c) in monic.iter().enumerate() {
        if c.is_zero() {
            continue;
        }
        let y = log2(&c.abs(wp));
        while let [.., a, b] = &hull[..]
            && (&b.1 - &a.1) * (i - a.0) <= (&y - &a.1) * (b.0 - a.0)
        {
            hull.pop();
        }
        hull.push((i, y));
    }
    let mut roots: Vec<Num> = vec![];
    for edge in hull.windows(2) {
        let count = edge[1].0 - edge[0].0;
        let (whole, rest) = (&edge[1].1 - &edge[0].1).div_mod_floor(&(BigInt::from(count) * UNIT));
        let rest = rest.to_f64().unwrap_or(0.0) / (count as f64 * UNIT as f64);
        for k in 0..count {
            let angle = std::f64::consts::TAU * k as f64 / count as f64 + 0.7 + edge[0].0 as f64;
            let part = |v: f64| {
                let v = mp::from_float(v * rest.exp2(), wp, RND);
                mp::mpf_shift(&v, whole.clone())
            };
            roots.push(Num::Complex((part(angle.cos()), part(angle.sin()))));
        }
    }
    let small = |part: &Mpf, root: &Num| {
        let bound = mp::mpf_shift(&root.abs(wp), 1 - prec);
        mp::mpf_lt(&mp::mpf_abs(part, wp, RND), &bound)
    };
    let mut converged = false;
    for _ in 0..maxsteps {
        bela_par::work::leave_if_stopped();
        converged = true;
        for i in 0..roots.len() {
            let p = roots[i].clone();
            let mut step = polyval(&monic, &p, wp);
            for (j, other) in roots.iter().enumerate() {
                if i != j
                    && let Some(q) = div(&step, &sub(&p, other, wp), wp)
                {
                    step = q;
                }
            }
            roots[i] = sub(&p, &step, wp);
            converged &= step.is_zero() || small(&step.abs(wp), &roots[i]);
        }
        if converged {
            break;
        }
    }
    if !converged {
        return Err(fail());
    }
    Ok(roots
        .into_iter()
        .map(|r| {
            let r = if small(&r.im(), &r) {
                Num::Real(r.re())
            } else if small(&r.re(), &r) {
                Num::Complex((Mpf::zero(), r.im()))
            } else {
                r
            };
            r.pos(prec)
        })
        .collect())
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

/// Whether the approximations `roots` of all roots of the polynomial are
/// good to `prec` bits, relative to the larger of 1 and the root: one more
/// step of the iteration, at the precision `wp`, barely moves any of them.
/// The stop test of the iteration can't tell this, as its rounding errors
/// are large for close roots.
pub fn settled(coeffs: &[Num], roots: &[Num], prec: i64, wp: i64) -> bool {
    let one = mp::from_int(1, wp, RND);
    roots.iter().enumerate().all(|(i, root)| {
        bela_par::work::leave_if_stopped();
        let value = polyval(coeffs, root, wp);
        // Equal approximations of close roots have no quotient: skip them, as
        // the iteration does.
        let distances = roots
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != i)
            .map(|(_, other)| sub(root, other, wp))
            .filter(|d| !d.is_zero());
        let product = distances.fold(coeffs[0].clone(), |p, d| mul(&p, &d, wp));
        let Some(step) = div(&value, &product, wp) else {
            return false;
        };
        let size = root.abs(wp);
        let scale = if mp::mpf_lt(&size, &one) { &one } else { &size };
        !mp::mpf_lt(&mp::mpf_shift(scale, 3 - prec), &step.abs(wp))
    })
}

/// The smallest absolute value among `roots`.
pub fn smallest(roots: &[Num], prec: i64) -> Option<Mpf> {
    let sizes = roots.iter().map(|r| r.abs(prec));
    sizes.reduce(|a, b| if mp::mpf_lt(&b, &a) { b } else { a })
}

/// The parts as an `Mpc`, for callers.
pub fn as_mpc(x: &Num) -> Mpc {
    x.as_mpc()
}
