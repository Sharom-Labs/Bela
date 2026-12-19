//! The public entry points of `bivariate.py`'s helpers, for the bindings.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::error::Result;
use crate::expr::Expr;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait BivariateApiContext {
    /// `_filtered_gens(poly, symbol)` for the generators of `poly`.
    fn filtered_gens_pub(&self, gens: &[Expr], symbol: &Expr) -> Result<Vec<Expr>>;
    /// `_lambert(eq, x)`.
    fn lambert_pub(&self, eq: &Expr, x: &Expr) -> Result<Vec<Expr>>;
    /// `_solve_lambert(f, symbol, gens)`.
    fn solve_lambert_pub(&self, f: &Expr, symbol: &Expr, gens: &[Expr]) -> Result<Vec<Expr>>;
    /// The public helper's non-recursive mode: the first test also accepts
    /// expressions, but later tests require a Poly's degree method.
    fn bivariate_type_mode_pub(
        &self,
        f: &Expr,
        x: &Expr,
        y: &Expr,
        first: bool,
        is_poly: bool,
    ) -> Result<Option<(Expr, Expr, Expr)>>;
    /// `bivariate_type(f, x, y)`.
    fn bivariate_type_pub(
        &self,
        f: &Expr,
        x: &Expr,
        y: &Expr,
    ) -> Result<Option<(Expr, Expr, Expr)>>;
}

impl BivariateApiContext for crate::Context {
    fn filtered_gens_pub(&self, gens: &[Expr], symbol: &Expr) -> Result<Vec<Expr>> {
        self.check_all(gens)?;
        self.check(symbol)?;
        self.filtered_gens(gens, symbol)
    }
    fn lambert_pub(&self, eq: &Expr, x: &Expr) -> Result<Vec<Expr>> {
        self.check(eq)?;
        self.check(x)?;
        self.lambert(eq, x)
    }
    fn solve_lambert_pub(&self, f: &Expr, symbol: &Expr, gens: &[Expr]) -> Result<Vec<Expr>> {
        self.check(f)?;
        self.check(symbol)?;
        self.check_all(gens)?;
        self.solve_lambert(f, symbol, gens)
    }
    fn bivariate_type_mode_pub(
        &self,
        f: &Expr,
        x: &Expr,
        y: &Expr,
        first: bool,
        is_poly: bool,
    ) -> Result<Option<(Expr, Expr, Expr)>> {
        self.check_all(&[f.clone(), x.clone(), y.clone()])?;
        if first {
            return self.bivariate_type(f, x, y);
        }
        let u = self.dummy(Some("u"), &[(crate::assume::Fact::Positive, true)], None)?;
        let mut terms = vec![];
        for term in self.make_add_args(f) {
            let term = self.mexpand_rec(&self.subs(&term, x, &self.div(&u, y)?)?);
            let free = self.free_symbols(&term);
            if free.contains(x) || free.contains(y) {
                if !is_poly {
                    return Err(crate::Error::Attribute(format!(
                        "'{}' object has no attribute 'degree'",
                        crate::order::class_name(f)
                    )));
                }
                return self.bivariate_type_inner(f, x, y, &u);
            }
            terms.push(term);
        }
        Ok(Some((
            self.mul([x.clone(), y.clone()])?,
            self.add(terms)?,
            u,
        )))
    }
    fn bivariate_type_pub(
        &self,
        f: &Expr,
        x: &Expr,
        y: &Expr,
    ) -> Result<Option<(Expr, Expr, Expr)>> {
        self.check_all(&[f.clone(), x.clone(), y.clone()])?;
        self.bivariate_type(f, x, y)
    }
}
