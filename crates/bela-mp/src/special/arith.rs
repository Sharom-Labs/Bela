//! Python's binary operators on [`V`]: `+ - * / **`, `==` and the
//! orderings, with mpmath's mixed-type rules (see the `value` module).

use std::cmp::Ordering;
use std::ops::{Add, Mul, Neg, Sub};

use num_integer::Integer;
use num_traits::{One, Signed, ToPrimitive, Zero};

use super::ctx::{Er, R, RND, prec};
use super::value::{TYPE_ERROR, V, mpq, zr};
use crate::elefun::mpf_pow;
use crate::int::Int;
use crate::mpc::*;
use crate::mpf::*;

impl V {
    /// `x / y`.
    pub(crate) fn div(&self, o: &V) -> R<V> {
        let p = prec();
        Ok(match (self, o) {
            (V::Z(a), V::Z(b)) => {
                if b.is_zero() {
                    return Err(Er::Mp(MpError::ZeroDivision));
                }
                V::R(from_rational(a, b, 53, RND)?)
            }
            (V::Q(..), V::Z(_) | V::Q(..)) | (V::Z(_), V::Q(..)) => return Err(TYPE_ERROR),
            (V::R(a), V::Z(b)) => V::R(mpf_div(a, &from_int(b.clone(), 0, ROUND_FAST), p, RND)?),
            (V::Z(a), V::R(b)) => V::R(mpf_rdiv_int(a, b, p, RND)?),
            (V::R(a), V::R(b)) => V::R(mpf_div(a, b, p, RND)?),
            (V::R(a), V::C(b)) => V::C(mpc_mpf_div(a, b, p, RND)?),
            (V::C(a), V::R(b)) => V::C(mpc_div_mpf(a, b, p, RND)?),
            (V::C(a), V::C(b)) => V::C(mpc_div(a, b, p, RND)?),
            (V::Q(..), _) | (V::Z(_), V::C(_)) => return self.cv().div(o),
            (_, V::Q(..)) | (V::C(_), V::Z(_)) => return self.div(&o.cv()),
        })
    }

    /// `x ** y`.
    pub(crate) fn pow(&self, o: &V) -> R<V> {
        let p = prec();
        Ok(match (self, o) {
            (V::Z(a), V::Z(b)) => {
                // Python handles unit bases without materializing a power or
                // narrowing a positive exponent. Negative integer powers use
                // binary64 operands, including its rounded exponent parity.
                if a.abs().is_one() {
                    if b.is_negative() {
                        let exponent = to_float(&from_int(b.clone(), 53, RND), RND);
                        if !exponent.is_finite() {
                            return Err(MpError::Overflow.into());
                        }
                        let negative = a.is_negative() && exponent % 2.0 != 0.0;
                        return Ok(V::R(from_int(if negative { -1 } else { 1 }, 53, RND)));
                    }
                    return Ok(V::Z(if a.is_negative() && b.is_odd() {
                        -Int::one()
                    } else {
                        Int::one()
                    }));
                }
                if !b.is_negative() {
                    V::Z(num_traits::pow(a.clone(), b.to_usize().ok_or(TYPE_ERROR)?))
                } else {
                    // A Python float.
                    let d = num_traits::pow(a.clone(), (-b).to_usize().ok_or(TYPE_ERROR)?);
                    V::R(from_rational(&Int::one(), &d, 53, RND)?)
                }
            }
            (V::Q(a, b), V::Z(t)) => {
                if t.is_zero() {
                    return Ok(V::Q(Int::one(), Int::one()));
                }
                let (a, b, t) = if t.is_negative() {
                    (b.clone(), a.clone(), -t)
                } else {
                    (a.clone(), b.clone(), t.clone())
                };
                let t = t.to_usize().ok_or(TYPE_ERROR)?;
                let (n, d) = (num_traits::pow(a, t), num_traits::pow(b, t));
                if d.is_negative() {
                    V::Q(-n, -d)
                } else {
                    V::Q(n, d)
                }
            }
            (V::Z(_) | V::Q(..), V::Q(..)) => return Err(TYPE_ERROR),
            (V::R(a), V::Z(n)) => V::R(mpf_pow_int(a, n, p, RND)?),
            (V::R(a), V::R(b)) => match mpf_pow(a, b, p, RND) {
                Ok(v) => V::R(v),
                Err(MpError::ComplexResult) => {
                    V::C(mpc_pow(&zr(a.clone()), &zr(b.clone()), p, RND)?)
                }
                Err(e) => return Err(e.into()),
            },
            (V::R(a), V::C(b)) => V::C(mpc_pow(&zr(a.clone()), b, p, RND)?),
            (V::C(a), V::Z(n)) => V::C(mpc_pow_int(a, n, p, RND)?),
            (V::C(a), V::R(b)) => V::C(mpc_pow_mpf(a, b, p, RND)?),
            (V::C(a), V::C(b)) => V::C(mpc_pow(a, b, p, RND)?),
            (V::Z(_) | V::Q(..), _) => return self.cv().pow(o),
            (_, V::Q(..)) => return self.pow(&o.cv()),
        })
    }

    /// `x == y`.
    pub(crate) fn eq(&self, o: &V) -> bool {
        match (self, o) {
            (V::Z(a), V::Z(b)) => a == b,
            (V::Z(a), V::Q(p, q)) | (V::Q(p, q), V::Z(a)) => q.is_one() && p == a,
            (V::Q(a, b), V::Q(c, d)) => a == c && b == d,
            (V::R(a), V::R(b)) => mpf_eq(a, b),
            (V::R(a), V::C(b)) | (V::C(b), V::R(a)) => b.1.is_zero() && mpf_eq(&b.0, a),
            (V::C(a), V::C(b)) => mpf_eq(&a.0, &b.0) && mpf_eq(&a.1, &b.1),
            (V::Z(_) | V::Q(..), _) => self.cv().eq(o),
            (_, V::Z(_) | V::Q(..)) => self.eq(&o.cv()),
        }
    }

    pub(crate) fn eqi(&self, n: i64) -> bool {
        self.eq(&V::int(n))
    }

    /// A comparison `x OP y`; `None` when Python's answer is a truthy
    /// non-boolean (`mpq` against `mpf` returns `NotImplementedError`).
    fn cmp_(&self, o: &V) -> Option<Option<Ordering>> {
        let rat = |p: &Int, q: &Int, c: &Int, d: &Int| (p * d).cmp(&(q * c));
        Some(match (self, o) {
            (V::Z(a), V::Z(b)) => Some(a.cmp(b)),
            (V::Z(a), V::Q(c, d)) => Some(rat(a, &Int::one(), c, d)),
            (V::Q(p, q), V::Z(b)) => Some(rat(p, q, b, &Int::one())),
            (V::Q(p, q), V::Q(c, d)) => Some(rat(p, q, c, d)),
            (V::Q(..), V::R(_) | V::C(_)) => return None,
            (V::C(z), _) => return V::R(z.0.clone()).cmp_(o),
            (_, V::C(z)) => return self.cmp_(&V::R(z.0.clone())),
            _ => {
                let (a, b) = (self.mpf().unwrap(), o.mpf().unwrap());
                if a.is_nan() || b.is_nan() {
                    None
                } else {
                    Some(mpf_cmp(&a, &b).cmp(&0))
                }
            }
        })
    }

    pub(crate) fn lt(&self, o: &V) -> bool {
        self.cmp_(o).is_none_or(|c| c == Some(Ordering::Less))
    }
    pub(crate) fn le(&self, o: &V) -> bool {
        self.cmp_(o)
            .is_none_or(|c| matches!(c, Some(Ordering::Less | Ordering::Equal)))
    }
    pub(crate) fn gt(&self, o: &V) -> bool {
        self.cmp_(o).is_none_or(|c| c == Some(Ordering::Greater))
    }
    pub(crate) fn ge(&self, o: &V) -> bool {
        self.cmp_(o)
            .is_none_or(|c| matches!(c, Some(Ordering::Greater | Ordering::Equal)))
    }
    pub(crate) fn lti(&self, n: i64) -> bool {
        self.lt(&V::int(n))
    }
    pub(crate) fn lei(&self, n: i64) -> bool {
        self.le(&V::int(n))
    }
    pub(crate) fn gti(&self, n: i64) -> bool {
        self.gt(&V::int(n))
    }
    pub(crate) fn gei(&self, n: i64) -> bool {
        self.ge(&V::int(n))
    }
}

fn add_v(x: &V, y: &V) -> V {
    let p = prec();
    match (x, y) {
        (V::Z(a), V::Z(b)) => V::Z(a + b),
        (V::Z(t), V::Q(a, b)) | (V::Q(a, b), V::Z(t)) => V::Q(a + b * t, b.clone()),
        (V::Q(a, b), V::Q(c, d)) => mpq(a * d + b * c, b * d),
        (V::R(s), V::Z(t)) | (V::Z(t), V::R(s)) => {
            V::R(mpf_add(s, &from_int(t.clone(), 0, ROUND_FAST), p, RND))
        }
        (V::R(s), V::R(t)) => V::R(mpf_add(s, t, p, RND)),
        (V::R(s), V::C(t)) | (V::C(t), V::R(s)) => V::C(mpc_add_mpf(t, s, p, RND)),
        (V::C(s), V::C(t)) => V::C(mpc_add(s, t, p, RND)),
        (V::Q(..), _) => add_v(&x.cv(), y),
        (_, V::Q(..)) => add_v(x, &y.cv()),
        (V::C(_), V::Z(_)) => add_v(x, &y.cv()),
        (V::Z(_), V::C(_)) => add_v(&x.cv(), y),
    }
}

fn sub_v(x: &V, y: &V) -> V {
    let p = prec();
    match (x, y) {
        (V::Z(a), V::Z(b)) => V::Z(a - b),
        (V::Z(t), V::Q(a, b)) => V::Q(b * t - a, b.clone()),
        (V::Q(a, b), V::Z(t)) => V::Q(a - b * t, b.clone()),
        (V::Q(a, b), V::Q(c, d)) => mpq(a * d - b * c, b * d),
        (V::R(s), V::Z(t)) => V::R(mpf_sub(s, &from_int(t.clone(), 0, ROUND_FAST), p, RND)),
        (V::Z(t), V::R(s)) => V::R(mpf_sub(&from_int(t.clone(), 0, ROUND_FAST), s, p, RND)),
        (V::R(s), V::R(t)) => V::R(mpf_sub(s, t, p, RND)),
        (V::R(s), V::C(t)) => V::C(mpc_sub(&zr(s.clone()), t, p, RND)),
        (V::C(s), V::R(t)) => V::C(mpc_sub_mpf(s, t, p, RND)),
        (V::C(s), V::C(t)) => V::C(mpc_sub(s, t, p, RND)),
        (V::Q(..) | V::Z(_), _) => sub_v(&x.cv(), y),
        (_, V::Q(..) | V::Z(_)) => sub_v(x, &y.cv()),
    }
}

fn mul_v(x: &V, y: &V) -> V {
    let p = prec();
    match (x, y) {
        (V::Z(a), V::Z(b)) => V::Z(a * b),
        (V::Z(t), V::Q(a, b)) | (V::Q(a, b), V::Z(t)) => mpq(a * t, b.clone()),
        (V::Q(a, b), V::Q(c, d)) => mpq(a * c, b * d),
        (V::R(s), V::Z(n)) | (V::Z(n), V::R(s)) => V::R(mpf_mul_int(s, n, p, RND)),
        (V::R(s), V::R(t)) => V::R(mpf_mul(s, t, p, RND)),
        (V::R(s), V::C(t)) | (V::C(t), V::R(s)) => V::C(mpc_mul_mpf(t, s, p, RND)),
        (V::C(s), V::Z(n)) | (V::Z(n), V::C(s)) => V::C(mpc_mul_int(s, n, p, RND)),
        (V::C(s), V::C(t)) => V::C(mpc_mul(s, t, p, RND)),
        (V::Q(..), _) => mul_v(&x.cv(), y),
        (_, V::Q(..)) => mul_v(x, &y.cv()),
    }
}

fn neg_v(x: &V) -> V {
    match x {
        V::Z(a) => V::Z(-a),
        V::Q(a, b) => V::Q(-a, b.clone()),
        V::R(s) => V::R(mpf_neg(s, prec(), RND)),
        V::C(s) => V::C(mpc_neg(s, prec(), RND)),
    }
}

macro_rules! binop {
    ($tr:ident, $m:ident, $f:ident) => {
        impl $tr<&V> for &V {
            type Output = V;
            fn $m(self, o: &V) -> V {
                $f(self, o)
            }
        }
        impl $tr<V> for &V {
            type Output = V;
            fn $m(self, o: V) -> V {
                $f(self, &o)
            }
        }
        impl $tr<&V> for V {
            type Output = V;
            fn $m(self, o: &V) -> V {
                $f(&self, o)
            }
        }
        impl $tr<V> for V {
            type Output = V;
            fn $m(self, o: V) -> V {
                $f(&self, &o)
            }
        }
        impl $tr<i64> for &V {
            type Output = V;
            fn $m(self, o: i64) -> V {
                $f(self, &V::from(o))
            }
        }
        impl $tr<i64> for V {
            type Output = V;
            fn $m(self, o: i64) -> V {
                $f(&self, &V::from(o))
            }
        }
        impl $tr<&V> for i64 {
            type Output = V;
            fn $m(self, o: &V) -> V {
                $f(&V::from(self), o)
            }
        }
        impl $tr<V> for i64 {
            type Output = V;
            fn $m(self, o: V) -> V {
                $f(&V::from(self), &o)
            }
        }
    };
}

binop!(Add, add, add_v);
binop!(Sub, sub, sub_v);
binop!(Mul, mul, mul_v);

impl Neg for &V {
    type Output = V;
    fn neg(self) -> V {
        neg_v(self)
    }
}

impl Neg for V {
    type Output = V;
    fn neg(self) -> V {
        neg_v(&self)
    }
}
