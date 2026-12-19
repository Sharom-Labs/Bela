//! `terms_gcd(f, *gens, **args)`: the monomial and coefficient common to
//! the terms of an expression, factored out.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::Result;
use crate::error::Error;
use crate::expr::{Compound, Expr, Node};
use crate::options::PolyOpts;
use crate::poly::not_an_expr;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PolytoolsTermsGcdContext {
    /// `terms_gcd(f, *gens, deep=deep, clear=clear, **args)`.
    fn terms_gcd_opts(&self, f: &Expr, opts: &PolyOpts, deep: bool, clear: bool) -> Result<Expr>;
}

impl PolytoolsTermsGcdContext for crate::Context {
    fn terms_gcd_opts(&self, f: &Expr, opts: &PolyOpts, deep: bool, clear: bool) -> Result<Expr> {
        if let Node::Compound(k, a) = f.node().clone()
            && k.is_relational()
        {
            if k == Compound::Equality {
                let l = self.terms_gcd_opts(&a[0], opts, deep, clear)?;
                let r = self.terms_gcd_opts(&a[1], opts, deep, clear)?;
                return self.relational(Compound::Equality, &l, &r);
            }
            return Err(Error::Type(format!(
                "Inequalities cannot be used with terms_gcd. Found: {}",
                crate::display::to_str(f)
            )));
        }
        if not_an_expr(f) || f.args().is_empty() {
            return Ok(f.clone());
        }
        if deep {
            let args = f
                .args()
                .iter()
                .map(|a| self.terms_gcd_opts(a, opts, true, clear))
                .collect::<Result<Vec<_>>>()?;
            let new = self.rebuild(f.node(), args)?;
            let opts = PolyOpts {
                expand: false,
                ..opts.clone()
            };
            return self.terms_gcd_opts(&new, &opts, false, clear);
        }
        let p = match self.poly_from_expr_opts(f, opts)? {
            Ok(p) => p,
            Err(failed) => return Ok(failed.expr),
        };
        let (j, mut p) = self.poly_terms_gcd(&p);
        let field = p.dom.is_field();
        let mut denom = self.one();
        if field {
            let (d, g) = self.poly_clear_denoms(&p, true)?;
            denom = d;
            p = g;
        }
        let (mut coeff, p) = self.poly_primitive(&p)?;
        if field {
            coeff = self.div_(&coeff, &denom);
        }
        let term = self.mul_(
            p.gens
                .iter()
                .zip(&j)
                .map(|(x, &k)| self.pow_(x, &self.int(k as i64)))
                .collect(),
        );
        let fe = self.poly_as_expr(&p);
        let one = self.one();
        let one = one.as_number().expect("a number");
        if coeff
            .as_number()
            .is_some_and(|n| n.cmp_value(one) == std::cmp::Ordering::Equal)
        {
            coeff = self.one();
            if term.is_one() {
                return Ok(f.clone());
            }
        }
        if clear {
            return Ok(self.keep_coeff(&coeff, &self.mul_(vec![term, fe])));
        }
        let kept = self.keep_coeff_with(&coeff, &fe, false, true);
        let (c, rest) = self.as_coeff_mul_expr(&kept);
        Ok(self.keep_coeff_with(&c, &self.mul_(vec![term, rest]), false, true))
    }
}
