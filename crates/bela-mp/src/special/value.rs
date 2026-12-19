//! The Python-level numbers that mpmath's special functions compute with:
//! `int`, `mpq`, `mpf` and `mpc`, with Python's mixed-type arithmetic
//! rules as mpmath implements them (`ctx_mp_python.py`, `rational.py`).
//!
//! The type of an intermediate decides the low bits of the result: a
//! hypergeometric parameter that is an `int` or `mpq` is summed exactly,
//! an `mpf` one in fixed point. So `1 - b` must stay an `int` when `b` is
//! an `int`, and become an `mpf` (rounded to `ctx.prec`) when `b` is one.
//! Every `mpf`/`mpc` operation rounds to the current `ctx.prec` with
//! `round_nearest`, and an `mpq` meeting an `mpf` is first converted with
//! `from_rational(p, q, prec)` (`round_fast`), as `ctx.convert` does.

use num_integer::Integer;
use num_traits::{One, Signed, ToPrimitive, Zero};

use super::ctx::{Er, R, RND, prec};
use crate::elefun::{mpf_euler, mpf_ln2, mpf_pi};
use crate::int::{Int, bitcount, shl, shr};
use crate::mpc::*;
use crate::mpf::*;

/// A Python-level number: `int`, `mpq` (reduced, positive denominator),
/// `mpf` or `mpc`.
#[derive(Clone, Debug)]
pub(crate) enum V {
    Z(Int),
    Q(Int, Int),
    R(Mpf),
    C(Mpc),
}

/// `TypeError`: an operation Python does not define (e.g. `mpq / int`).
pub(crate) const TYPE_ERROR: Er = Er::Mp(MpError::Value("TypeError"));

/// `rational.create_reduced(p, q)`.
pub(crate) fn mpq(p: Int, q: Int) -> V {
    let g = p.gcd(&q);
    let (mut p, mut q) = if g.is_zero() || g.is_one() {
        (p, q)
    } else {
        (p / &g, q / &g)
    };
    if q.is_negative() {
        p = -p;
        q = -q;
    }
    if p.is_zero() {
        q = Int::one();
    }
    V::Q(p, q)
}

/// The `mpf` value of `p/q` that `ctx.convert(mpq(p, q))` gives.
fn q_to_mpf(p: &Int, q: &Int) -> Mpf {
    from_rational(p, q, prec(), ROUND_FAST).expect("nonzero denominator")
}

pub(crate) fn zr(x: Mpf) -> Mpc {
    (x, Mpf::zero())
}

impl From<i64> for V {
    fn from(n: i64) -> V {
        V::Z(Int::from(n))
    }
}

impl From<Mpf> for V {
    fn from(x: Mpf) -> V {
        V::R(x)
    }
}

impl From<Mpc> for V {
    fn from(z: Mpc) -> V {
        V::C(z)
    }
}

impl V {
    pub(crate) fn int(n: i64) -> V {
        V::from(n)
    }
    /// `mpq(p, q)`.
    pub(crate) fn q(p: i64, q: i64) -> V {
        mpq(Int::from(p), Int::from(q))
    }
    /// A Python float literal (converted exactly, as mpmath does).
    pub(crate) fn f(x: f64) -> V {
        V::R(from_float(x, 0, ROUND_FAST))
    }
    /// A Python complex literal.
    pub(crate) fn cf(re: f64, im: f64) -> V {
        V::C((from_float(re, 0, ROUND_FAST), from_float(im, 0, ROUND_FAST)))
    }
    pub(crate) fn one() -> V {
        V::R(Mpf::one())
    }
    pub(crate) fn zero() -> V {
        V::R(Mpf::zero())
    }
    /// `ctx.j`.
    pub(crate) fn j() -> V {
        V::C((Mpf::zero(), Mpf::one()))
    }
    pub(crate) fn inf() -> V {
        V::R(Mpf::inf())
    }
    pub(crate) fn ninf() -> V {
        V::R(Mpf::ninf())
    }
    pub(crate) fn nan() -> V {
        V::R(Mpf::nan())
    }
    /// `ctx.pi` (a constant evaluated at the current precision).
    pub(crate) fn pi() -> V {
        V::R(mpf_pi(prec(), RND))
    }
    /// `ctx.euler`.
    pub(crate) fn euler() -> V {
        V::R(mpf_euler(prec(), RND))
    }
    /// `ctx.ln2`.
    pub(crate) fn ln2() -> V {
        V::R(mpf_ln2(prec(), RND))
    }
    /// `ctx.eps`: `2**(1-prec)`.
    pub(crate) fn eps() -> V {
        V::R(Mpf::new(0, Int::one(), 1 - prec(), 1))
    }

    /// `ctx.convert(x)`: an `mpf` or `mpc`.
    pub(crate) fn cv(&self) -> V {
        match self {
            V::Z(n) => V::R(from_int(n.clone(), 0, ROUND_FAST)),
            V::Q(p, q) => V::R(q_to_mpf(p, q)),
            _ => self.clone(),
        }
    }

    /// The value as an mpf (`ctx.convert(x)._mpf_`); `None` if complex.
    pub(crate) fn mpf(&self) -> Option<Mpf> {
        match self.cv() {
            V::R(x) => Some(x),
            _ => None,
        }
    }

    /// The value as an mpc pair.
    pub(crate) fn mpc(&self) -> Mpc {
        match self.cv() {
            V::R(x) => zr(x),
            V::C(z) => z,
            _ => unreachable!(),
        }
    }

    pub(crate) fn is_complex(&self) -> bool {
        matches!(self, V::C(_))
    }

    /// `ctx._is_real_type(x)`.
    pub(crate) fn is_real_type(&self) -> bool {
        !self.is_complex()
    }

    /// `bool(x)`.
    pub(crate) fn truthy(&self) -> bool {
        match self {
            V::Z(n) => !n.is_zero(),
            V::Q(p, _) => !p.is_zero(),
            V::R(x) => !x.is_zero(),
            V::C(z) => !(z.0.is_zero() && z.1.is_zero()),
        }
    }

    /// `not x`.
    pub(crate) fn is_zero(&self) -> bool {
        !self.truthy()
    }

    /// `ctx._re(x)`.
    pub(crate) fn re_(&self) -> V {
        match self {
            V::C(z) => V::R(z.0.clone()),
            _ => self.clone(),
        }
    }

    /// `ctx._im(x)`.
    pub(crate) fn im_(&self) -> V {
        match self {
            V::Z(_) => V::int(0),
            V::C(z) => V::R(z.1.clone()),
            _ => V::zero(),
        }
    }

    /// `ctx.re(x)` (converts first).
    pub(crate) fn re(&self) -> V {
        self.cv().re_()
    }

    /// `ctx.im(x)`.
    pub(crate) fn im(&self) -> V {
        self.cv().im_()
    }

    /// `ctx.isnan(x)`.
    pub(crate) fn isnan(&self) -> bool {
        match self {
            V::R(x) => x.is_nan(),
            V::C(z) => z.0.is_nan() || z.1.is_nan(),
            _ => false,
        }
    }

    /// `ctx.isinf(x)`.
    pub(crate) fn isinf(&self) -> bool {
        let inf = |x: &Mpf| x.is_inf() || x.is_ninf();
        match self {
            V::R(x) => inf(x),
            V::C(z) => inf(&z.0) || inf(&z.1),
            _ => false,
        }
    }

    /// `ctx.isint(x)`.
    pub(crate) fn isint(&self) -> bool {
        let ri = |x: &Mpf| (!x.man.is_zero() && x.exp.clone() >= 0) || x.is_zero();
        match self {
            V::Z(_) => true,
            V::Q(p, q) => p.mod_floor(q).is_zero(),
            V::R(x) => ri(x),
            V::C(z) => ri(&z.0) && z.1.is_zero(),
        }
    }

    /// `ctx.isnpint(x)`: a nonpositive integer.
    pub(crate) fn isnpint(&self) -> bool {
        if self.is_zero() {
            return true;
        }
        match self {
            V::Z(n) => !n.is_positive(),
            V::Q(p, q) => q.is_one() && !p.is_positive(),
            V::R(x) => x.sign == 1 && x.exp.clone() >= 0,
            V::C(z) => z.1.is_zero() && V::R(z.0.clone()).isnpint(),
        }
    }

    /// `int(x)` for a real value (truncation).
    pub(crate) fn to_int(&self) -> R<Int> {
        match self {
            V::Z(n) => Ok(n.clone()),
            V::Q(p, q) => Ok(p.div_floor(q)),
            V::R(x) => Ok(crate::mpf::to_int(x, None)?),
            V::C(_) => Err(TYPE_ERROR),
        }
    }

    pub(crate) fn to_i64(&self) -> R<i64> {
        self.to_int()?
            .to_i64()
            .ok_or(Er::Mp(MpError::Value("integer too large")))
    }

    /// `ctx.mag(x)`; `None` is `-inf` (zero). Infinities and nan give
    /// `i64::MAX` (they never occur where mpmath relies on the value).
    /// Whether `ctx.mag(x)` is nan (then every comparison with it is
    /// false): a real nan, or a complex number whose real part is nan
    /// (`1 + max(mag(re), mag(im))` keeps its first nan argument) or
    /// is zero beside a nan imaginary part.
    pub(crate) fn mag_is_nan(&self) -> bool {
        match self {
            V::R(x) => x.is_nan(),
            V::C((r, i)) => r.is_nan() || (r.is_zero() && i.is_nan()),
            _ => false,
        }
    }

    pub(crate) fn mag(&self) -> Option<crate::exponent::Exponent> {
        fn m(x: &Mpf) -> Option<crate::exponent::Exponent> {
            if !x.man.is_zero() {
                Some(x.exp.clone() + x.bc)
            } else if x.is_zero() {
                None
            } else {
                Some(crate::exponent::Exponent::from(i64::MAX))
            }
        }
        match self {
            V::Z(n) => (!n.is_zero()).then(|| crate::exponent::Exponent::from(bitcount(n))),
            V::Q(p, q) => (!p.is_zero())
                .then(|| crate::exponent::Exponent::from(1 + bitcount(p) - bitcount(q))),
            V::R(x) => m(x),
            V::C((r, i)) => {
                if r.is_zero() {
                    m(i)
                } else if i.is_zero() {
                    m(r)
                } else {
                    let (a, b) = (m(r).unwrap(), m(i).unwrap());
                    // Python's `max(a, nan)` is `a`.
                    Some(1 + if i.is_nan() { a } else { a.max(b) })
                }
            }
        }
    }

    /// The finite magnitude, including complex values whose trailing nan
    /// component Python's `max` ignores. Zero has magnitude -infinity.
    fn finite_mag(&self) -> Option<crate::exponent::Exponent> {
        if self.isinf() || self.mag_is_nan() {
            None
        } else {
            self.mag()
        }
    }

    /// `mag(self) - mag(other)`: subtract unbounded exponents before
    /// converting to a bounded precision decision. Converting each operand
    /// first loses cancellation bits when the common magnitude is enormous.
    pub(crate) fn magf_difference(&self, other: &V) -> f64 {
        match (self.finite_mag(), other.finite_mag()) {
            (Some(a), Some(b)) => (a - b).to_f64(),
            _ => self.magf() - other.magf(),
        }
    }

    /// `mag(self) <= mag(other) + shift`, with exact finite exponents and
    /// Python's infinity/nan comparisons (in particular -inf <= -inf).
    pub(crate) fn mag_le_shifted(&self, other: &V, shift: i64) -> bool {
        match (self.finite_mag(), other.finite_mag()) {
            (Some(a), Some(b)) => a <= b + shift,
            _ => self.magf() <= other.magf() + shift as f64,
        }
    }

    /// `ctx.mag(x)` as an `f64`: `-inf` for zero, `+inf` for an
    /// infinity, nan for nan.
    pub(crate) fn magf(&self) -> f64 {
        fn m(x: &Mpf) -> f64 {
            if !x.man.is_zero() {
                (x.exp.clone() + x.bc).to_f64()
            } else if x.is_zero() {
                f64::NEG_INFINITY
            } else if x.is_nan() {
                f64::NAN
            } else {
                f64::INFINITY
            }
        }
        match self {
            V::R(x) => m(x),
            V::C((r, i)) => {
                if r.is_zero() {
                    m(i)
                } else if i.is_zero() {
                    m(r)
                } else {
                    let (a, b) = (m(r), m(i));
                    // Python's max() keeps the first argument on nan.
                    1.0 + if b > a { b } else { a }
                }
            }
            _ => self.mag().map_or(f64::NEG_INFINITY, |m| m.to_f64()),
        }
    }

    /// `ctx.nint_distance(x)`: the nearest integer and `log2|x - n|`
    /// (`None` is `-inf`).
    pub(crate) fn nint_distance(&self) -> R<(Int, Option<crate::exponent::Exponent>)> {
        let (re, im_dist) = match self {
            V::Z(n) => return Ok((n.clone(), None)),
            V::Q(p, q) => {
                let (mut n, r) = p.div_mod_floor(q);
                if &(Int::from(2) * &r) >= q {
                    n += 1;
                } else if r.is_zero() {
                    return Ok((n, None));
                }
                let d = bitcount(&(p - &n * q)) - bitcount(q);
                return Ok((n, Some(d.into())));
            }
            V::R(x) => (x.clone(), None),
            V::C((re, im)) => {
                let d = if !im.man.is_zero() {
                    Some(im.exp.clone() + im.bc)
                } else if im.is_zero() {
                    None
                } else {
                    return Err(Er::Mp(MpError::Value("requires a finite number")));
                };
                (re.clone(), d)
            }
        };
        let (sign, mut man, exp, bc) = (re.sign, re.man.clone(), re.exp.clone(), re.bc);
        let mag = &exp + bc;
        let (mut n, re_dist);
        if mag < 0 {
            n = Int::zero();
            re_dist = Some(mag);
        } else if !man.is_zero() {
            if exp >= 0 {
                n = shl(&man, exp);
                re_dist = None;
            } else if exp == -1 {
                n = shr(&man, 1) + 1;
                re_dist = Some(crate::exponent::Exponent::ZERO);
            } else {
                let d = -&exp - 1;
                let mut t = shr(&man, d.clone());
                if t.is_odd() {
                    t += 1;
                    man = shl(&t, d) - man;
                } else {
                    man -= shl(&t, d);
                }
                n = shr(&t, 1);
                re_dist = Some(exp + bitcount(&man));
            }
            if sign == 1 {
                n = -n;
            }
        } else if re.is_zero() {
            re_dist = None;
            n = Int::zero();
        } else {
            return Err(Er::Mp(MpError::Value("requires a finite number")));
        }
        Ok((n, re_dist.max(im_dist)))
    }

    /// `+x`: round to the current precision.
    pub(crate) fn pos(&self) -> V {
        match self {
            V::R(x) => V::R(mpf_pos(x, prec(), RND)),
            V::C(z) => V::C(mpc_pos(z, prec(), RND)),
            _ => self.clone(),
        }
    }

    /// `abs(x)`.
    pub(crate) fn abs(&self) -> V {
        match self {
            V::Z(n) => V::Z(n.abs()),
            V::Q(p, q) => V::Q(p.abs(), q.clone()),
            V::R(x) => V::R(mpf_abs(x, prec(), RND)),
            V::C(z) => V::R(mpc_abs(z, prec(), RND).expect("finite")),
        }
    }
}

#[cfg(test)]
#[path = "value/magnitude_tests.rs"]
mod magnitude_tests;
