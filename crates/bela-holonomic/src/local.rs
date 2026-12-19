//! The local structure of a holonomic function at a point: the degree of
//! its annihilator, the shift `x -> x + a`, and the roots of the indicial
//! equation.

use bela_core::Expr;
use bela_polys::domain::Coef;

use crate::Result;
use crate::function::Hf;
use crate::operator::Op;
use crate::poly::Base;
use crate::util::{self as u, add, int, sub};

/// A polynomial's coefficients, highest first (`all_coeffs()`, `[0]` for
/// zero).
pub fn all_coeffs(b: &Base, p: &[Coef]) -> Vec<Coef> {
    if p.is_empty() {
        vec![b.k.zero()]
    } else {
        p.to_vec()
    }
}

impl Hf {
    /// `degree()`: the highest power of `x` in the annihilator.
    pub fn degree(&self) -> i64 {
        self.ann
            .coeffs
            .iter()
            .map(|c| bela_polys::densebasic::dup_degree(c))
            .max()
            .unwrap_or(i64::MIN)
    }

    /// `shift_x(a)`: `x + a` for `x`.
    pub fn shift_x(&self, a: &Expr) -> Result<Hf> {
        let b = self.base();
        let xa = add(&self.x, a)?;
        let coeffs = self
            .ann
            .coeffs
            .iter()
            .map(|i| b.from_sympy(&crate::ctx().subs(&b.to_sympy(i), &self.x, &xa)?))
            .collect::<Result<_>>()?;
        let sol = Op::new(coeffs, self.alg());
        if !self.have_init_cond() {
            return Ok(Hf::bare(sol, &self.x));
        }
        Ok(Hf::new(sol, &self.x, sub(&self.x0, a)?, self.y0.clone()))
    }

    /// `_indicial()`: the roots of the indicial equation, with their
    /// multiplicities.
    pub fn indicial(&self) -> Result<Vec<(Expr, usize)>> {
        if !self.x0.is_zero() {
            return self.shift_x(&self.x0)?.indicial();
        }
        let b = self.base();
        let x = &self.x;
        let list = &self.ann.coeffs;
        let mut s = b.zero();
        let mut y = b.one();
        let pole_degree = |q: &[Coef]| -> Result<i64> {
            let r = u::roots(&b.to_sympy(&q.to_vec()), x, Some("Z"))?;
            Ok(r.iter()
                .find(|(k, _)| k.is_zero())
                .map_or(0, |(_, m)| *m as i64))
        };
        let degree = self.degree();
        let inf = 10 * (degree.max(1) + (self.ann.order() as i64).max(1));
        let mut bmin = i64::MAX;
        for (j, q) in list.iter().enumerate() {
            let dq = if q.is_empty() { inf } else { pole_degree(q)? };
            bmin = bmin.min(dq - j as i64);
        }
        for (i, j) in list.iter().enumerate() {
            let l = all_coeffs(b, j);
            let degree = l.len() as i64 - 1;
            let idx = i as i64 + bmin;
            if 0 <= idx && idx <= degree {
                let c = &l[(degree - idx) as usize];
                let t = bela_polys::densearith::dup_mul_ground(&y, c, &b.k);
                s = b.add(&s, &t);
            }
            y = b.mul(&y, &b.from_sympy(&sub(x, &int(i as i64))?)?);
        }
        u::roots(&b.to_sympy(&s), x, None)
    }
}
