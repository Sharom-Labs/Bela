//! Quaternion arithmetic: `add`, `_generic_mul`, `__neg__`, `__sub__`,
//! `_eval_conjugate`, `norm`, `normalize`, `inverse` and `pow`.
#[allow(unused_imports)]
use crate::prelude::*;

use super::{Operand, Quaternion, value_error};
use crate::Result;
use crate::assume::{Fact, ask};
use crate::expr::{Expr, Func};

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait QuaternionArithContext {
    /// `q.add(other)` (also `other + q`).
    fn quaternion_add(&self, q1: &Quaternion, other: &Operand) -> Result<Quaternion>;
    /// `q - other`: `q.add(other*-1)`.
    fn quaternion_sub(&self, q1: &Quaternion, other: &Operand) -> Result<Quaternion>;
    /// `-q`.
    fn quaternion_neg(&self, q: &Quaternion) -> Result<Quaternion>;
    /// `Quaternion._generic_mul(q1, q2)`.
    fn quaternion_mul(&self, q1: &Operand, q2: &Operand) -> Result<Operand>;
    /// `q._eval_conjugate()`.
    fn quaternion_conjugate(&self, q: &Quaternion) -> Result<Quaternion>;
    /// `q.norm()`.
    fn quaternion_norm(&self, q: &Quaternion) -> Result<Expr>;
    /// `q.normalize()`: `q * (1/q.norm())`.
    fn quaternion_normalize(&self, q: &Quaternion) -> Result<Quaternion>;
    /// `q.inverse()`: `conjugate(q) * (1/q.norm()**2)`.
    fn quaternion_inverse(&self, q: &Quaternion) -> Result<Quaternion>;
    /// `q.pow(p)` for an integer `p`.
    fn quaternion_pow(&self, q: &Quaternion, p: i64) -> Result<Quaternion>;
}

impl QuaternionArithContext for crate::Context {
    fn quaternion_add(&self, q1: &Quaternion, other: &Operand) -> Result<Quaternion> {
        match other {
            Operand::Scalar(q2) => {
                if q1.real_field && ask(q2, Fact::Complex) == Some(true) {
                    let re = self.q_f(Func::Re, std::slice::from_ref(q2));
                    let im = self.q_f(Func::Im, std::slice::from_ref(q2));
                    self.quat(
                        self.q_add(&re, &q1.a),
                        self.q_add(&im, &q1.b),
                        q1.c.clone(),
                        q1.d.clone(),
                    )
                } else if ask(q2, Fact::Commutative) == Some(true) {
                    self.quat(
                        self.q_add(&q1.a, q2),
                        q1.b.clone(),
                        q1.c.clone(),
                        q1.d.clone(),
                    )
                } else {
                    Err(value_error(
                        "Only commutative expressions can be added with a Quaternion.",
                    ))
                }
            }
            Operand::Quat(q2) => self.quat(
                self.q_add(&q1.a, &q2.a),
                self.q_add(&q1.b, &q2.b),
                self.q_add(&q1.c, &q2.c),
                self.q_add(&q1.d, &q2.d),
            ),
        }
    }
    fn quaternion_sub(&self, q1: &Quaternion, other: &Operand) -> Result<Quaternion> {
        let minus_one = self.int(-1);
        let neg = match other {
            Operand::Scalar(e) => Operand::Scalar(self.q_mul(e, &minus_one)),
            q => self.quaternion_mul(q, &Operand::Scalar(minus_one))?,
        };
        self.quaternion_add(q1, &neg)
    }
    fn quaternion_neg(&self, q: &Quaternion) -> Result<Quaternion> {
        self.quat(
            self.neg_(&q.a),
            self.neg_(&q.b),
            self.neg_(&q.c),
            self.neg_(&q.d),
        )
    }
    fn quaternion_mul(&self, q1: &Operand, q2: &Operand) -> Result<Operand> {
        let nc =
            || value_error("Only commutative expressions can be multiplied with a Quaternion.");
        match (q1, q2) {
            (Operand::Scalar(x), Operand::Scalar(y)) => Ok(Operand::Scalar(self.q_mul(x, y))),
            (Operand::Scalar(s), Operand::Quat(q)) => {
                if q.real_field && ask(s, Fact::Complex) == Some(true) {
                    let z = self.complex_quat(s)?;
                    self.quaternion_mul(&Operand::Quat(z), q2)
                } else if ask(s, Fact::Commutative) == Some(true) {
                    Ok(Operand::Quat(self.quat(
                        self.q_mul(s, &q.a),
                        self.q_mul(s, &q.b),
                        self.q_mul(s, &q.c),
                        self.q_mul(s, &q.d),
                    )?))
                } else {
                    Err(nc())
                }
            }
            (Operand::Quat(q), Operand::Scalar(s)) => {
                if q.real_field && ask(s, Fact::Complex) == Some(true) {
                    let z = self.complex_quat(s)?;
                    self.quaternion_mul(q1, &Operand::Quat(z))
                } else if ask(s, Fact::Commutative) == Some(true) {
                    Ok(Operand::Quat(self.quat(
                        self.q_mul(s, &q.a),
                        self.q_mul(s, &q.b),
                        self.q_mul(s, &q.c),
                        self.q_mul(s, &q.d),
                    )?))
                } else {
                    Err(nc())
                }
            }
            (Operand::Quat(p), Operand::Quat(q)) => Ok(Operand::Quat(self.quat_mul(p, q)?)),
        }
    }
    fn quaternion_conjugate(&self, q: &Quaternion) -> Result<Quaternion> {
        self.quaternion(
            [
                q.a.clone(),
                self.neg_(&q.b),
                self.neg_(&q.c),
                self.neg_(&q.d),
            ],
            true,
            q.norm.clone(),
        )
    }
    fn quaternion_norm(&self, q: &Quaternion) -> Result<Expr> {
        if let Some(n) = &q.norm {
            return Ok(n.clone());
        }
        // trigsimp simplifies the sin(x)**2 + cos(x)**2 from from_axis_angle
        let mut s = self.q_pow(&q.a, 2);
        for x in [&q.b, &q.c, &q.d] {
            s = self.q_add(&s, &self.q_pow(x, 2));
        }
        Ok(self.q_sqrt(&self.q_trigsimp(&s)?))
    }
    fn quaternion_normalize(&self, q: &Quaternion) -> Result<Quaternion> {
        let n = self.quaternion_norm(q)?;
        self.quat_scale(q, self.q_div(&self.one(), &n))
    }
    fn quaternion_inverse(&self, q: &Quaternion) -> Result<Quaternion> {
        let n = self.quaternion_norm(q)?;
        // `not q.norm()`: only a zero number is falsy
        if n.as_number().is_some_and(|x| x.is_zero()) {
            return Err(value_error(
                "Cannot compute inverse for a quaternion with zero norm",
            ));
        }
        // (SymPy computes the norm again, to the same value)
        let conj = self.quaternion_conjugate(q)?;
        self.quat_scale(&conj, self.q_div(&self.one(), &self.q_pow(&n, 2)))
    }
    fn quaternion_pow(&self, q: &Quaternion, p: i64) -> Result<Quaternion> {
        let (mut q, mut p) = (q.clone(), p);
        if p < 0 {
            q = self.quaternion_inverse(&q)?;
            p = p
                .checked_neg()
                .ok_or_else(|| value_error("exponent too large"))?;
        }
        if p == 1 {
            return Ok(q);
        }
        let mut res = self.quat(self.one(), self.zero(), self.zero(), self.zero())?;
        while p > 0 {
            if p & 1 == 1 {
                res = self.quat_mul(&res, &q)?;
            }
            p >>= 1;
            if p > 0 {
                q = self.quat_mul(&q, &q)?;
            }
        }
        Ok(res)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait QuaternionArithContextInternal {
    /// `q1 * q2` for two quaternions.
    fn quat_mul(&self, q1: &Quaternion, q2: &Quaternion) -> Result<Quaternion>;
    /// `q * s` for a scalar `s`, which is a quaternion again.
    fn quat_scale(&self, q: &Quaternion, s: Expr) -> Result<Quaternion>;
    /// `s * q` for a scalar `s`.
    fn quat_rscale(&self, s: Expr, q: &Quaternion) -> Result<Quaternion>;
    /// `Quaternion(re(z), im(z), 0, 0)`.
    fn complex_quat(&self, z: &Expr) -> Result<Quaternion>;
}

impl QuaternionArithContextInternal for crate::Context {
    fn quat_mul(&self, q1: &Quaternion, q2: &Quaternion) -> Result<Quaternion> {
        let norm = if q1.norm.is_none() && q2.norm.is_none() {
            None
        } else {
            Some(self.q_mul(&self.quaternion_norm(q1)?, &self.quaternion_norm(q2)?))
        };
        let m = |x: &Expr, y: &Expr| self.q_mul(x, y);
        let n = |x: &Expr, y: &Expr| self.q_mul(&self.neg_(x), y);
        // -q1.b*q2.b - q1.c*q2.c - q1.d*q2.d + q1.a*q2.a
        let mut a = n(&q1.b, &q2.b);
        a = self.q_sub(&a, &m(&q1.c, &q2.c));
        a = self.q_sub(&a, &m(&q1.d, &q2.d));
        a = self.q_add(&a, &m(&q1.a, &q2.a));
        // q1.b*q2.a + q1.c*q2.d - q1.d*q2.c + q1.a*q2.b
        let mut b = m(&q1.b, &q2.a);
        b = self.q_add(&b, &m(&q1.c, &q2.d));
        b = self.q_sub(&b, &m(&q1.d, &q2.c));
        b = self.q_add(&b, &m(&q1.a, &q2.b));
        // -q1.b*q2.d + q1.c*q2.a + q1.d*q2.b + q1.a*q2.c
        let mut c = n(&q1.b, &q2.d);
        c = self.q_add(&c, &m(&q1.c, &q2.a));
        c = self.q_add(&c, &m(&q1.d, &q2.b));
        c = self.q_add(&c, &m(&q1.a, &q2.c));
        // q1.b*q2.c - q1.c*q2.b + q1.d*q2.a + q1.a * q2.d
        let mut d = m(&q1.b, &q2.c);
        d = self.q_sub(&d, &m(&q1.c, &q2.b));
        d = self.q_add(&d, &m(&q1.d, &q2.a));
        d = self.q_add(&d, &m(&q1.a, &q2.d));
        self.quaternion([a, b, c, d], true, norm)
    }
    fn quat_scale(&self, q: &Quaternion, s: Expr) -> Result<Quaternion> {
        match self.quaternion_mul(&Operand::Quat(q.clone()), &Operand::Scalar(s))? {
            Operand::Quat(r) => Ok(r),
            Operand::Scalar(_) => unreachable!("a quaternion times a scalar is a quaternion"),
        }
    }
    fn quat_rscale(&self, s: Expr, q: &Quaternion) -> Result<Quaternion> {
        match self.quaternion_mul(&Operand::Scalar(s), &Operand::Quat(q.clone()))? {
            Operand::Quat(r) => Ok(r),
            Operand::Scalar(_) => unreachable!("a scalar times a quaternion is a quaternion"),
        }
    }
    fn complex_quat(&self, z: &Expr) -> Result<Quaternion> {
        let re = self.q_f(Func::Re, std::slice::from_ref(z));
        let im = self.q_f(Func::Im, std::slice::from_ref(z));
        self.quat(re, im, self.zero(), self.zero())
    }
}
