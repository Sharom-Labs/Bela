//! Efficient expression-to-polynomial construction (`poly`, not `Poly`).
use crate::expr::Node;
use crate::options::PolyOpts;
use crate::poly::Poly;
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Expr, Result};
use num_traits::ToPrimitive;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PolytoolsEfficientContext {
    /// Source `poly`: multiply polynomial Add factors without first
    /// expanding the entire expression. Non-polynomial factors still fail.
    fn poly_efficient(&self, expr: &Expr, opts: &PolyOpts) -> Result<Poly>;
}

impl PolytoolsEfficientContext for crate::Context {
    fn poly_efficient(&self, expr: &Expr, opts: &PolyOpts) -> Result<Poly> {
        self.check(expr)?;
        crate::recursion::nested(|| self.poly_efficient_inner(expr, opts))?
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait PolytoolsEfficientContextInternal {
    fn poly_efficient_inner(&self, expr: &Expr, opts: &PolyOpts) -> Result<Poly>;
    /// Numeric arithmetic uses Poly's scalar coercion, while other
    /// expression factors use Poly._from_expr with the original options.
    fn poly_efficient_operand(&self, expr: &Expr, product: &Poly, opts: &PolyOpts) -> Result<Poly>;
}

impl PolytoolsEfficientContextInternal for crate::Context {
    fn poly_efficient_inner(&self, expr: &Expr, opts: &PolyOpts) -> Result<Poly> {
        let mut terms = Vec::new();
        let mut poly_terms = Vec::new();
        for term in self.make_add_args(expr) {
            let mut factors = Vec::new();
            let mut poly_factors = Vec::new();
            for factor in self.make_mul_args(&term) {
                if matches!(factor.node(), Node::Add(_)) {
                    poly_factors.push(self.poly_efficient(&factor, opts)?);
                } else if let Node::Pow([base, exponent]) = factor.node()
                    && matches!(base.node(), Node::Add(_))
                    && let Some(n) = exponent.as_number().and_then(|v| v.as_integer())
                    && !n.is_negative()
                {
                    let n = n.to_big().to_usize().ok_or(crate::Error::Memory)?;
                    poly_factors.push(self.poly_pow(&self.poly_efficient(base, opts)?, n));
                } else {
                    factors.push(factor);
                }
            }
            let mut polys = poly_factors.into_iter();
            if let Some(mut product) = polys.next() {
                for factor in polys {
                    product = self.poly_mul2(&product, &factor)?;
                }
                if !factors.is_empty() {
                    let factor = self.mul_(factors);
                    let p = self.poly_efficient_operand(&factor, &product, opts)?;
                    product = self.poly_mul2(&product, &p)?;
                }
                poly_terms.push(product);
            } else {
                terms.push(term);
            }
        }
        let mut polys = poly_terms.into_iter();
        let result = if let Some(mut result) = polys.next() {
            for term in polys {
                result = self.poly_add(&result, &term)?;
            }
            if !terms.is_empty() {
                let term = self.add_(terms);
                let p = self.poly_efficient_operand(&term, &result, opts)?;
                result = self.poly_add(&result, &p)?;
            }
            result
        } else {
            self.poly_new_opts(expr, opts)?
        };
        let gens = if opts.gens.is_empty() {
            crate::poly::sort_gens_by(result.gens.clone(), &opts.wrt, &opts.sort)
        } else {
            opts.gens.clone()
        };
        let perm: Vec<_> = gens
            .iter()
            .map(|g| {
                result
                    .gens
                    .iter()
                    .position(|v| v == g)
                    .expect("polynomial generator")
            })
            .collect();
        Ok(self.poly_reorder(&result, &perm))
    }
    fn poly_efficient_operand(&self, expr: &Expr, product: &Poly, opts: &PolyOpts) -> Result<Poly> {
        if crate::display::precedence::is_number_class(expr) {
            let scalar_opts = PolyOpts {
                gens: product.gens.clone(),
                ..Default::default()
            };
            self.poly_new_opts(expr, &scalar_opts)
        } else {
            self.poly_new_opts(expr, opts)
        }
    }
}
