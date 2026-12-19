//! `gbt(tf, sample_per, alpha)`: the generalized bilinear transform's
//! falling coefficients, with SymPy's Python arithmetic.
//! SymPy Development Team, BSD-3-Clause; physics/control/lti.py.
use crate::number::Number;
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Error, Expr, Node, Result};
use bela_polytools::prelude::PolyApiContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait ControlDiscretizeContext {
    /// The numerator and denominator coefficients (highest power first) of
    /// `num/den` in `var` discretized with sample period `period` by the
    /// transform with parameter `alpha` (already `limit_denominator(1000)`).
    fn control_gbt(
        &self,
        num: &Expr,
        den: &Expr,
        var: &Expr,
        period: &Expr,
        alpha: &Expr,
    ) -> Result<(Vec<Expr>, Vec<Expr>)>;
}

impl ControlDiscretizeContext for crate::Context {
    fn control_gbt(
        &self,
        num: &Expr,
        den: &Expr,
        var: &Expr,
        period: &Expr,
        alpha: &Expr,
    ) -> Result<(Vec<Expr>, Vec<Expr>)> {
        let np = self.control_all_coeffs(num, var)?;
        let dp = self.control_all_coeffs(den, var)?;
        let n = np.len().max(dp.len()) - 1;
        let one = self.one();
        let zm1 = self.py_sub(var, &one)?;
        // `alpha*z + 1 - alpha`.
        let shifted = self.py_sub(&self.py_add(&self.py_mul(alpha, var)?, &one)?, alpha)?;
        let poly = |cs: &[Expr]| -> Result<Vec<Expr>> {
            let mut terms = Vec::with_capacity(cs.len());
            for (i, c) in cs.iter().rev().enumerate() {
                let k = self.int((n - i) as i64);
                // A Python float period stays a float: `T**0` is `1.0`.
                let tk = if n == i && matches!(period.node(), Node::Number(Number::Float(_))) {
                    self.float(1.0)
                } else {
                    self.py_pow(period, &k)?
                };
                let t = self.py_mul(&tk, c)?;
                let t = self.py_mul(&t, &self.py_pow(&zm1, &self.int(i as i64))?)?;
                terms.push(self.py_mul(&t, &self.py_pow(&shifted, &k)?)?);
            }
            self.control_all_coeffs(&self.add(terms)?, var)
        };
        let nc = poly(&np)?;
        let dc = poly(&dp)?;
        let para = dc[0].clone();
        let scale = |cs: Vec<Expr>| -> Result<Vec<Expr>> {
            cs.iter().map(|c| self.py_div(c, &para)).collect()
        };
        Ok((scale(nc)?, scale(dc)?))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait ControlDiscretizeContextInternal {
    /// `expr.as_poly(var).all_coeffs()` (`as_poly` gives `None` on failure).
    fn control_all_coeffs(&self, e: &Expr, var: &Expr) -> Result<Vec<Expr>>;
}

impl ControlDiscretizeContextInternal for crate::Context {
    fn control_all_coeffs(&self, e: &Expr, var: &Expr) -> Result<Vec<Expr>> {
        let p = self
            .poly_new(e, std::slice::from_ref(var), None)
            .map_err(|_| {
                Error::Attribute("'NoneType' object has no attribute 'all_coeffs'".into())
            })?;
        self.poly_all_coeffs(&p)
    }
}
