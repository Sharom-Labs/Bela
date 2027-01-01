use super::*;
#[allow(unused_imports)]
use crate::prelude::*;
use bela_core::display::text::Excerpt;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait AsymptoticLeadingAlgebraicContextInternal {
    /// `Add._eval_as_leading_term`.
    fn add_eval_as_leading_term(&self, e: &Expr, x: &Expr, logx: Logx, cdir: &Expr)
    -> Result<Expr>;
    /// `Pow._eval_as_leading_term`.
    fn pow_eval_as_leading_term(
        &self,
        e: &Expr,
        b: &Expr,
        ex: &Expr,
        x: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr>;
}

impl AsymptoticLeadingAlgebraicContextInternal for crate::Context {
    fn add_eval_as_leading_term(
        &self,
        e: &Expr,
        x: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr> {
        let o = match self.get_o(e) {
            Some(o) => o,
            None => self.asymptotic_order(&self.zero(), None)?,
        };
        let mut old = self.remove_o(e);
        if has_piecewise(&old) {
            old = self.piecewise_fold(&old, None)?;
        }
        if sympy_args(e).iter().any(|a| is_func(a, Func::Log)) {
            old = self.expand_log_only(&old);
        }
        let expr = self.expand_mul_(&old);
        if !is_add(&expr) {
            return self.asymptotic_lterm(&expr, x, logx, cdir);
        }
        let args = sympy_args(&expr);
        let infinite: Vec<Expr> = args
            .iter()
            .filter(|t| infinite(t) == Some(true))
            .cloned()
            .collect();
        let dummy_logx;
        let lx = match logx {
            Some(l) => l.clone(),
            None => {
                dummy_logx = self.new_dummy(Some("logx"), &[]);
                dummy_logx.clone()
            }
        };
        let leading_terms = args
            .iter()
            .map(|t| self.asymptotic_lterm(t, x, Some(&lx), cdir))
            .collect::<Result<Vec<_>>>()?;
        let mut min = self.asymptotic_order(&self.zero(), None)?;
        let mut new_expr = self.zero();
        // `except TypeError: return expr` around the loop (`in` raises
        // TypeError when `contains` can't decide).
        let undecided = || type_err("contains did not evaluate to a bool");
        let r: Result<()> = (|| {
            for term in &leading_terms {
                let order = self.asymptotic_order_x(term, x)?;
                let in_min = self
                    .asymptotic_order_contains(&min, &order)?
                    .ok_or_else(undecided)?;
                if !truthy(&min) || !in_min {
                    min = order;
                    new_expr = term.clone();
                } else if self
                    .asymptotic_order_contains(&order, &min)?
                    .ok_or_else(undecided)?
                {
                    // `new_expr += term`: Python's operator (bounds absorb).
                    new_expr = self.py_add(&new_expr, term)?;
                }
            }
            Ok(())
        })();
        match r {
            Err(e) if exc(&e) == Exc::Type => return Ok(expr),
            r => r?,
        }
        if logx.is_none() {
            new_expr = self.subs1(&new_expr, &lx, &self.log_(x)?)?;
        }
        let mut is_zero = zero(&new_expr);
        if is_zero.is_none() {
            new_expr = self.cancel_(&self.trigsimp_series(&new_expr)?)?;
            is_zero = zero(&new_expr);
        }
        if is_zero == Some(true) {
            let mut n0 = match self.asymptotic_getn(&min) {
                Ok(Some(n)) => n,
                Ok(None) => self.one(),
                Err(e) if exc(&e) == Exc::NotImpl => self.one(),
                Err(e) => return Err(e),
            };
            if has_symbol(&n0) {
                n0 = self.one();
            }
            let mut incr = self.one();
            let mut res = self.asymptotic_order(&self.one(), None)?;
            while is_order(&res) {
                let n = self.add_r(vec![n0.clone(), incr.clone()])?;
                let s = self.asymptotic_eval_nseries(&old, x, &n, logx, cdir)?;
                let s = self.cancel_(&s)?;
                let s = self.powsimp(&s, false, Combine::All, false);
                res = self.trigsimp_series(&s)?;
                incr = self.mul_r(vec![incr, self.int(2)])?;
            }
            return self.asymptotic_lterm(&res, x, logx, cdir);
        }
        if is_nan(&new_expr) {
            return self.add_r(vec![self.raw_add(infinite), o]);
        }
        Ok(new_expr)
    }
    fn pow_eval_as_leading_term(
        &self,
        e: &Expr,
        b: &Expr,
        ex: &Expr,
        x: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr> {
        if is_special(b, Special::E) {
            let arg = self.asymptotic_lterm(ex, x, logx, &self.zero())?;
            let mut arg0 = self.subs1(&arg, x, &self.zero())?;
            if is_nan(&arg0) {
                arg0 = self.asymptotic_limit(&arg, x, &self.zero(), "+")?;
            }
            if infinite(&arg0) == Some(false) {
                return self.pow_r(b, &arg0);
            }
            return Err(pole(format!("Cannot expand {} around 0", Excerpt(e))));
        }
        if has(ex, x) {
            let lt = self.exp_(&self.mul_r(vec![ex.clone(), self.log_(b)?])?)?;
            return self.asymptotic_lterm(&lt, x, logx, cdir);
        }
        let f = match self.asymptotic_lterm(b, x, logx, cdir) {
            Ok(f) => f,
            Err(Error::Pole(_)) => return Ok(e.clone()),
            Err(err) => return Err(err),
        };
        if facts(ex).integer() != Some(true) && negative(&f) == Some(true) && !has(&f, x) {
            let ndir = self.asymptotic_dir(&self.sub_r(b, &f)?, x, cdir)?;
            let im = self.im_(&ndir);
            if negative(&im) == Some(true) {
                let p = self.pow_r(&f, ex)?;
                let s = self.pow_r(&self.int(-1), &self.mul_r(vec![self.int(-2), ex.clone()])?)?;
                return self.mul_r(vec![p, s]);
            } else if zero(&im) == Some(true) {
                let log_lt = self.asymptotic_eval_as_leading_term(&self.log_(b)?, x, logx, cdir)?;
                if infinite(&log_lt) == Some(false) {
                    return self.exp_(&self.mul_r(vec![ex.clone(), log_lt])?);
                }
            }
        }
        if facts(ex).integer() != Some(true) && branch_side::is_below(self, b, &f, x, logx, cdir)? {
            let turn = self.pow_r(&self.int(-1), &self.mul_r(vec![self.int(-2), ex.clone()])?)?;
            return self.mul_r(vec![self.pow_r(&f, ex)?, turn]);
        }
        self.pow_r(&f, ex)
    }
}
