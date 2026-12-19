//! `dispersionset(p, q)` (`sympy/polys/dispersion.py`): the integer shifts
//! `a >= 0` for which `p(x)` and `q(x + a)` have a common factor, from
//! matching irreducible factors of equal degree and leading coefficient
//! by their next coefficients (Man and Wright, as in Koepf's book).
#[allow(unused_imports)]
use crate::prelude::*;

use super::poly::Poly;
use crate::Result;
use crate::error::Error;
use crate::expr::Expr;
use crate::number::Number;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait DispersionContext {
    /// `dispersionset(p, q)`, `q = p` when `None`: the shifts, in the
    /// order found.
    fn poly_dispersionset(&self, p: &Poly, q: Option<&Poly>) -> Result<Vec<Expr>>;
}

impl DispersionContext for crate::Context {
    fn poly_dispersionset(&self, p: &Poly, q: Option<&Poly>) -> Result<Vec<Expr>> {
        let same = q.is_none();
        let q = q.unwrap_or(p);
        if p.gens.len() != 1 || q.gens.len() != 1 {
            return Err(Error::InvalidArgument(
                "Polynomials need to be univariate".into(),
            ));
        }
        if p.gens[0] != q.gens[0] {
            return Err(Error::InvalidArgument(
                "Polynomials must have the same generator".into(),
            ));
        }
        let deg = |f: &Poly| self.poly_degree(f, 0).unwrap_or(-1);
        // the dispersion of a constant polynomial is zero
        if deg(p) < 1 || deg(q) < 1 {
            return Ok(vec![self.zero()]);
        }
        let fp = self.poly_factor_list_pub(p)?.1;
        let fq = if same {
            fp.clone()
        } else {
            self.poly_factor_list_pub(q)?.1
        };
        let mut found: Vec<Expr> = vec![];
        for (s, _) in &fp {
            for (t, _) in &fq {
                let (m, n) = (deg(s), deg(t));
                if n != m {
                    continue;
                }
                let (an, bn) = (self.poly_lc(s), self.poly_lc(t));
                if !self.sub_(&an, &bn).is_zero() {
                    continue;
                }
                // the roles of s and t are switched w.r.t. Man and Wright
                let i = (m - 1) as usize;
                let anm1 = self.poly_nth(s, &[i]);
                let bnm1 = self.poly_nth(t, &[i]);
                let nb = self.mul_(vec![self.integer(n), bn]);
                let alpha = self.div_(&self.sub_(&anm1, &bnm1), &nb);
                let Some(Number::Integer(a)) = alpha.as_number() else {
                    continue;
                };
                if a.is_negative() || found.contains(&alpha) {
                    continue;
                }
                if n > 1 {
                    let shifted = self.poly_shift(t, &alpha)?;
                    if !self.poly_is_zero(&self.poly_sub(s, &shifted)?) {
                        continue;
                    }
                }
                found.push(alpha);
            }
        }
        Ok(found)
    }
}
