use super::*;
#[allow(unused_imports)]
use crate::prelude::*;
use bela_core::display::text::Excerpt;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait AsymptoticLeadingFunctionsContextInternal {
    /// `_eval_as_leading_term` of the built-in functions.
    fn func_eval_as_leading_term(
        &self,
        e: &Expr,
        f: Func,
        args: &[Expr],
        x: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr>;
}

impl AsymptoticLeadingFunctionsContextInternal for crate::Context {
    fn func_eval_as_leading_term(
        &self,
        e: &Expr,
        f: Func,
        args: &[Expr],
        x: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr> {
        use Func::*;
        let arg = &args[0];
        match f {
            // `meijerg._eval_as_leading_term`: of `hyperexpand(self)`.
            Meijerg => {
                let h = self.hyperexpand(e)?;
                self.asymptotic_lterm(&h, x, logx, cdir)
            }
            Lowergamma
                if has(arg, x)
                    && !has(&args[1], x)
                    && zero(&args[1]) != Some(true)
                    && finite(&args[1]) != Some(false)
                    && let order = self.subs1(arg, x, &self.zero())?
                    && let Some(n) = gamma_pole(&order) =>
            {
                // The residue at the order -n is (-1)**n/n!, whatever the
                // endpoint. This also budgets product series.
                let sign = self.int_(if n % 2 == 0 { 1 } else { -1 });
                let residue =
                    self.div_r(&sign, &self.func_r(Func::Factorial, vec![self.int_(n)])?)?;
                let distance = self.sub_r(arg, &order)?;
                self.asymptotic_lterm(&self.div_r(&residue, &distance)?, x, logx, cdir)
            }
            Exp => {
                let arg = self.asymptotic_lterm(&self.cancel_(arg)?, x, logx, &self.zero())?;
                let mut arg0 = self.subs1(&arg, x, &self.zero())?;
                if is_nan(&arg) {
                    return Ok(self.nan());
                }
                if crate::calculus::accumbounds::is_accum(&arg0) {
                    return if negative(&self.re_(cdir)) == Some(true) {
                        self.exp_(&self.neg_(&arg0))
                    } else {
                        self.exp_(&arg0)
                    };
                }
                if is_nan(&arg0) {
                    arg0 = self.asymptotic_limit(&arg, x, &self.zero(), "+")?;
                }
                if infinite(&arg0) == Some(false) {
                    return self.exp_(&arg0);
                }
                Err(pole(format!("Cannot expand {} around 0", Excerpt(e))))
            }
            Log => self.log_eval_as_leading_term(arg, x, logx, cdir),
            Sin | Cos | Tan | Cot | Sec | Csc => self.trig_leading_term(e, f, arg, x, cdir),
            Asin | Acos | Atan | Acot => self.atrig_leading_term(e, f, arg, x, logx, cdir),
            Sinh | Cosh => {
                let a = self.asymptotic_lterm(arg, x, logx, cdir)?;
                let mut a0 = self.subs1(&a, x, &self.zero())?;
                if is_nan(&a0) {
                    let d = if negative(cdir) == Some(true) {
                        "-"
                    } else {
                        "+"
                    };
                    a0 = self.asymptotic_limit(&a, x, &self.zero(), d)?;
                }
                if zero(&a0) == Some(true) {
                    return Ok(if f == Sinh { a } else { self.one() });
                }
                if finite(&a0) == Some(true) {
                    return self.func_r(f, vec![a0]);
                }
                Ok(e.clone())
            }
            Tanh | Coth => {
                let a = self.asymptotic_lt0(arg, x)?;
                let o = self.asymptotic_order_x(&self.one(), x)?;
                if self.has_free(&a, x) && self.asymptotic_order_contains(&o, &a)? == Some(true) {
                    return Ok(if f == Tanh {
                        a
                    } else {
                        self.div_r(&self.one(), &a)?
                    });
                }
                self.func_r(f, vec![a])
            }
            Sech | Csch => {
                let g = if f == Sech { Cosh } else { Sinh };
                let r = self.div_r(&self.one(), &self.func_r(g, vec![arg.clone()])?)?;
                self.asymptotic_eval_as_leading_term(&r, x, logx, cdir)
            }
            Asinh | Acosh | Atanh | Acoth => self.ahyp_leading_term(e, f, arg, x, logx, cdir),
            Arg => {
                let t = self.new_dummy(Some("t"), &[(crate::assume::Fact::Positive, true)]);
                let cd = if cdir.is_zero() {
                    self.one()
                } else {
                    cdir.clone()
                };
                let z = self.subs1(arg, x, &self.mul_r(vec![cd, t])?)?;
                if positive(&z) == Some(true) {
                    Ok(self.zero())
                } else if negative(&z) == Some(true) {
                    Ok(self.special(Special::Pi))
                } else {
                    Err(pole(format!("Cannot expand {} around 0", Excerpt(e))))
                }
            }
            // Classes with methods of their own that bela doesn't port
            // yet.
            Piecewise | Floor | Ceiling | Frac | Mod | Factorial | Binomial | Gamma | Polygamma => {
                Ok(self
                    .special_leading_term(e, f, args, x, logx, cdir)?
                    .expect("a special function"))
            }
            Asec | Acsc | Asech | Acsch => {
                self.inverse_recip_leading_term(e, f, arg, x, logx, cdir)
            }
            LogGamma => {
                let at = self.asymptotic_limit(arg, x, &self.zero(), "+")?;
                match self.loggamma_shifted(arg, &at)? {
                    Some(sum) => self.asymptotic_lterm(&sum, x, logx, cdir),
                    None => self.function_eval_as_leading_term(e, x, logx),
                }
            }
            // zeta._eval_as_leading_term
            Zeta => {
                let s = &args[0];
                let a = args.get(1).cloned().unwrap_or_else(|| self.one());
                let (_, ex) = self.asymptotic_leadterm(&a, x, None, &self.zero())?;
                if negative(&ex) == Some(true) && positive(s) != Some(true) {
                    return Err(not_impl(format!("the leading term of {}", f.name())));
                }
                self.function_eval_as_leading_term(e, x, logx)
            }
            Min | Max => Ok(e.clone()),
            f if f.is_special_fn() => {
                match self.special_fn_leading_term(e, f, args, x, logx, cdir)? {
                    Some(r) => Ok(r),
                    None => self.function_eval_as_leading_term(e, x, logx),
                }
            }
            _ => self.function_eval_as_leading_term(e, x, logx),
        }
    }
}
