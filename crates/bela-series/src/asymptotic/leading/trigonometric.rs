use super::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait AsymptoticLeadingTrigonometricContextInternal {
    /// The `_eval_as_leading_term` of `sin`, `cos`, `tan`, `cot`, `sec`
    /// and `csc`.
    fn trig_leading_term(
        &self,
        e: &Expr,
        f: Func,
        arg: &Expr,
        x: &Expr,
        cdir: &Expr,
    ) -> Result<Expr>;
}

impl AsymptoticLeadingTrigonometricContextInternal for crate::Context {
    fn trig_leading_term(
        &self,
        e: &Expr,
        f: Func,
        arg: &Expr,
        x: &Expr,
        cdir: &Expr,
    ) -> Result<Expr> {
        use Func::*;
        let pi = self.special(Special::Pi);
        let pi2 = self.div_r(&pi, &self.int(2))?;
        let mut x0 = self.cancel_(&self.subs1(arg, x, &self.zero())?)?;
        // n: the multiple of pi (or pi/2) at x0, and the shift of arg.
        let n = match f {
            Sin | Csc => self.div_r(&x0, &pi)?,
            Cos | Sec => self.div_r(&self.add_r(vec![x0.clone(), pi2.clone()])?, &pi)?,
            _ => self.div_r(&self.mul_r(vec![self.int(2), x0.clone()])?, &pi)?,
        };
        if facts(&n).integer() == Some(true) {
            let shifted = match f {
                Sin | Csc => self.sub_r(arg, &self.mul_r(vec![n.clone(), pi.clone()])?)?,
                Cos | Sec => self.add_r(vec![
                    arg.clone(),
                    self.neg_(&self.mul_r(vec![n.clone(), pi.clone()])?),
                    pi2.clone(),
                ])?,
                _ => self.sub_r(
                    arg,
                    &self.div_r(&self.mul_r(vec![n.clone(), pi.clone()])?, &self.int(2))?,
                )?,
            };
            let lt = self.asymptotic_lt0(&shifted, x)?;
            let sgn = || self.pow_r(&self.int(-1), &n);
            return match f {
                Sin | Cos => self.mul_r(vec![sgn()?, lt]),
                Sec | Csc => self.div_r(&sgn()?, &lt),
                Tan => {
                    if facts(&n).even() == Some(true) {
                        Ok(lt)
                    } else {
                        self.neg_r(&self.div_r(&self.one(), &lt)?)
                    }
                }
                _ => {
                    if facts(&n).even() == Some(true) {
                        self.div_r(&self.one(), &lt)
                    } else {
                        self.neg_r(&lt)
                    }
                }
            };
        }
        if is_special(&x0, Special::ComplexInfinity) {
            let d = if negative(&self.re_(cdir)) == Some(true) {
                "-"
            } else {
                "+"
            };
            x0 = self.asymptotic_limit(arg, x, &self.zero(), d)?;
        }
        if x0 == self.oo() || x0 == self.neg_oo() {
            return match f {
                Sin | Cos => self.accum_bounds(&self.int(-1), &self.one()),
                _ => self.accum_bounds(&self.neg_oo(), &self.oo()),
            };
        }
        if finite(&x0) == Some(true) {
            self.func_r(f, vec![x0])
        } else {
            Ok(e.clone())
        }
    }
}
