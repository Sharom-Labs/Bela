//! Retained expression-level S1 facades. Implementations live above the kernel.
use crate::build::power_options::Combine;
use crate::build::simplification_options::{EqualsValue, NsimplifyOpts};
use crate::build::simplify_settings::SimplifyOpts;
use crate::ext::simplify_residual::{Collected, GcdTerms, stages};
use crate::{Context, Error, Expr, Result};

impl Context {
    fn defer_simplification_error(&self, error: Error) -> Expr {
        super::defer_error(error);
        self.nan()
    }

    pub fn collect(
        &self,
        e: &Expr,
        syms: &[Expr],
        evaluate: bool,
        exact: Option<bool>,
    ) -> Result<Collected> {
        (stages("collect")?.collect)(self, e, syms, evaluate, exact, None)
    }

    pub fn collect_opts(
        &self,
        e: &Expr,
        syms: &[Expr],
        evaluate: bool,
        exact: Option<bool>,
        distribute_order_term: bool,
    ) -> Result<Collected> {
        (stages("collect")?.collect)(self, e, syms, evaluate, exact, Some(distribute_order_term))
    }

    pub fn powsimp(&self, e: &Expr, deep: bool, combine: Combine, force: bool) -> Expr {
        crate::ext::simplify::powsimp(self, e, deep, combine, force)
            .unwrap_or_else(|error| self.defer_simplification_error(error))
    }

    pub fn powdenest(&self, e: &Expr) -> Expr {
        match stages("powdenest") {
            Ok(s) => (s.powdenest)(self, e),
            Err(error) => self.defer_simplification_error(error),
        }
    }

    pub fn powdenest_opts(&self, e: &Expr, force: bool, polar: bool) -> Result<Expr> {
        (stages("powdenest")?.powdenest_opts)(self, e, force, polar)
    }

    pub fn powdenest_polar(&self, e: &Expr) -> Result<Expr> {
        (stages("powdenest")?.powdenest_polar)(self, e)
    }

    pub fn logcombine(&self, e: &Expr, force: bool) -> Expr {
        match stages("logcombine") {
            Ok(s) => (s.logcombine)(self, e, force),
            Err(error) => self.defer_simplification_error(error),
        }
    }

    pub fn factor_terms(&self, e: &Expr, clear: bool, fraction: bool, sign: bool) -> Expr {
        self.factor_terms_r(e, false, clear, fraction, sign)
    }

    pub fn factor_terms_r(
        &self,
        e: &Expr,
        radical: bool,
        clear: bool,
        fraction: bool,
        sign: bool,
    ) -> Expr {
        match stages("factor_terms") {
            Ok(s) => (s.factor_terms)(self, e, radical, clear, fraction, sign),
            Err(error) => self.defer_simplification_error(error),
        }
    }

    pub fn gcd_terms_full(&self, e: &Expr, clear: bool, fraction: bool) -> Expr {
        match stages("gcd_terms") {
            Ok(s) => (s.gcd_terms)(self, e, clear, fraction),
            Err(error) => self.defer_simplification_error(error),
        }
    }

    pub fn gcd_terms_unmasked_pub(&self, terms: &[Expr], fraction: bool) -> GcdTerms {
        match stages("gcd_terms") {
            Ok(s) => (s.gcd_terms_unmasked)(self, terms, fraction),
            Err(error) => {
                let n = self.defer_simplification_error(error);
                (n.clone(), n.clone(), n)
            }
        }
    }

    pub fn nsimplify(&self, e: &Expr, opts: &NsimplifyOpts) -> Result<Expr> {
        (stages("nsimplify")?.nsimplify)(self, e, opts)
    }

    pub fn equals(&self, a: &Expr, b: &Expr) -> Result<Option<bool>> {
        (stages("equals")?.equals)(self, a, b)
    }

    pub fn equals_diff(&self, a: &Expr, b: &Expr) -> Result<Expr> {
        (stages("equals")?.equals_diff)(self, a, b)
    }

    pub fn equals_is_true(&self, a: &Expr, b: &Expr) -> Result<bool> {
        (stages("equals")?.equals_is_true)(self, a, b)
    }

    pub fn equals_full(&self, a: &Expr, b: &Expr, failing: bool) -> Result<EqualsValue> {
        (stages("equals")?.equals_full)(self, a, b, failing)
    }

    pub fn simplify_relational(&self, e: &Expr, opts: SimplifyOpts) -> Result<Expr> {
        (stages("simplify_relational")?.relational)(self, e, opts)
    }

    pub fn simplify_univariate(&self, e: &Expr) -> Result<Expr> {
        (stages("simplify_univariate")?.univariate)(self, e)
    }
}
