use super::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait AsymptoticLeadingInverseFunctionsContextInternal {
    /// The `_eval_as_leading_term` of `asin`, `acos`, `atan` and `acot`.
    fn atrig_leading_term(
        &self,
        e: &Expr,
        f: Func,
        arg: &Expr,
        x: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr>;
    /// The `_eval_as_leading_term` of `asinh`, `acosh`, `atanh` and
    /// `acoth`.
    fn ahyp_leading_term(
        &self,
        e: &Expr,
        f: Func,
        arg: &Expr,
        x: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr>;
}

impl AsymptoticLeadingInverseFunctionsContextInternal for crate::Context {
    fn atrig_leading_term(
        &self,
        e: &Expr,
        f: Func,
        arg: &Expr,
        x: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr> {
        use Func::*;
        let pi = self.special(Special::Pi);
        let i = self.imaginary_unit();
        let one = self.one();
        let m1 = self.int(-1);
        let zoo = self.zoo();
        let x0 = self.cancel_(&self.subs1(arg, x, &self.zero())?)?;
        if is_nan(&x0) {
            return self.func_r(f, vec![self.asymptotic_lt0(arg, x)?]);
        }
        let cd = if truthy(cdir) {
            cdir.clone()
        } else {
            one.clone()
        };
        let fx0 = || self.func_r(f, vec![x0.clone()]);
        match f {
            Asin | Acos => {
                if f == Asin && zero(&x0) == Some(true) {
                    return self.asymptotic_lt0(arg, x);
                }
                if f == Acos && x0 == one {
                    let s = self.asymptotic_lt0(&self.sub_r(&one, arg)?, x)?;
                    let two = self.int(2);
                    return self.mul_r(vec![self.sqrt_r(&two)?, self.sqrt_r(&s)?]);
                }
                let special = if f == Asin {
                    x0 == m1 || x0 == one || x0 == zoo
                } else {
                    x0 == m1 || x0 == zoo
                };
                if special {
                    return self.log_form_leading_term(e, x, logx, cdir, f == Asin);
                }
                let q = self.sub_r(&one, &self.pow_r(&x0, &self.int(2))?)?;
                if negative(&q) == Some(true) {
                    let ndir = self.asymptotic_dir(arg, x, &cd)?;
                    let im = self.im_(&ndir);
                    if negative(&im) == Some(true) {
                        if negative(&x0) == Some(true) {
                            return if f == Asin {
                                self.sub_r(&self.neg_(&pi), &fx0()?)
                            } else {
                                self.sub_r(&self.mul_r(vec![self.int(2), pi.clone()])?, &fx0()?)
                            };
                        }
                    } else if positive(&im) == Some(true) {
                        if positive(&x0) == Some(true) {
                            return if f == Asin {
                                self.sub_r(&pi, &fx0()?)
                            } else {
                                self.neg_r(&fx0()?)
                            };
                        }
                    } else {
                        return self.log_form_leading_term(e, x, logx, cdir, true);
                    }
                }
                fx0()
            }
            Atan => {
                if zero(&x0) == Some(true) {
                    return self.asymptotic_lt0(arg, x);
                }
                if x0 == self.neg_(&i) || x0 == i || x0 == zoo {
                    return self.log_form_leading_term(e, x, logx, cdir, true);
                }
                let q = self.add_r(vec![one.clone(), self.pow_r(&x0, &self.int(2))?])?;
                if negative(&q) == Some(true) {
                    let ndir = self.asymptotic_dir(arg, x, &cd)?;
                    let re = self.re_(&ndir);
                    if negative(&re) == Some(true) {
                        if positive(&self.im_(&x0)) == Some(true) {
                            return self.sub_r(&fx0()?, &pi);
                        }
                    } else if positive(&re) == Some(true) {
                        if negative(&self.im_(&x0)) == Some(true) {
                            return self.add_r(vec![fx0()?, pi]);
                        }
                    } else {
                        return self.log_form_leading_term(e, x, logx, cdir, true);
                    }
                }
                fx0()
            }
            _ => {
                // acot
                if x0 == zoo {
                    return self.asymptotic_lt0(&self.div_r(&one, arg)?, x);
                }
                if x0 == self.neg_(&i) || x0 == i || x0.is_zero() {
                    return self.log_form_leading_term(e, x, logx, cdir, true);
                }
                let q = self.add_r(vec![one.clone(), self.pow_r(&x0, &self.int(2))?])?;
                if facts(&x0).imaginary() == Some(true) && positive(&q) == Some(true) {
                    let ndir = self.asymptotic_dir(arg, x, &cd)?;
                    let re = self.re_(&ndir);
                    if positive(&re) == Some(true) {
                        if positive(&self.im_(&x0)) == Some(true) {
                            return self.add_r(vec![fx0()?, pi]);
                        }
                    } else if negative(&re) == Some(true) {
                        if negative(&self.im_(&x0)) == Some(true) {
                            return self.sub_r(&fx0()?, &pi);
                        }
                    } else {
                        return self.log_form_leading_term(e, x, logx, cdir, true);
                    }
                }
                fx0()
            }
        }
    }
    fn ahyp_leading_term(
        &self,
        e: &Expr,
        f: Func,
        arg: &Expr,
        x: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr> {
        use Func::*;
        let pi = self.special(Special::Pi);
        let i = self.imaginary_unit();
        let ipi = self.mul_r(vec![i.clone(), pi.clone()])?;
        let one = self.one();
        let m1 = self.int(-1);
        let zoo = self.zoo();
        let x0 = self.cancel_(&self.subs1(arg, x, &self.zero())?)?;
        let cd = if truthy(cdir) {
            cdir.clone()
        } else {
            one.clone()
        };
        let fx0 = || self.func_r(f, vec![x0.clone()]);
        let nan_case = || -> Result<Expr> {
            let expr = self.func_r(f, vec![self.asymptotic_lt0(arg, x)?])?;
            Ok(if finite(&expr) == Some(true) {
                expr
            } else {
                e.clone()
            })
        };
        let log_form = || self.log_form_leading_term(e, x, logx, cdir, false);
        match f {
            Asinh => {
                if zero(&x0) == Some(true) {
                    return self.asymptotic_lt0(arg, x);
                }
                if is_nan(&x0) {
                    return nan_case();
                }
                if x0 == self.neg_(&i) || x0 == i || x0 == zoo {
                    return log_form();
                }
                let q = self.add_r(vec![one.clone(), self.pow_r(&x0, &self.int(2))?])?;
                if negative(&q) == Some(true) {
                    let ndir = self.asymptotic_dir(arg, x, &cd)?;
                    let re = self.re_(&ndir);
                    if positive(&re) == Some(true) {
                        if negative(&self.im_(&x0)) == Some(true) {
                            return self.sub_r(&self.neg_(&fx0()?), &ipi);
                        }
                    } else if negative(&re) == Some(true) {
                        if positive(&self.im_(&x0)) == Some(true) {
                            return self.add_r(vec![self.neg_(&fx0()?), ipi]);
                        }
                    } else {
                        return log_form();
                    }
                }
                fx0()
            }
            Acosh => {
                if x0 == m1 || x0.is_zero() || x0 == one || x0 == zoo {
                    return log_form();
                }
                if is_nan(&x0) {
                    return nan_case();
                }
                if negative(&self.sub_r(&x0, &one)?) == Some(true) {
                    let ndir = self.asymptotic_dir(arg, x, &cd)?;
                    let im = self.im_(&ndir);
                    if negative(&im) == Some(true) {
                        if negative(&self.add_r(vec![x0.clone(), one.clone()])?) == Some(true) {
                            return self
                                .sub_r(&fx0()?, &self.mul_r(vec![self.int(2), ipi.clone()])?);
                        }
                        return self.neg_r(&fx0()?);
                    } else if positive(&im) != Some(true) {
                        return log_form();
                    }
                }
                fx0()
            }
            Atanh => {
                if zero(&x0) == Some(true) {
                    return self.asymptotic_lt0(arg, x);
                }
                if is_nan(&x0) {
                    return nan_case();
                }
                if x0 == m1 || x0 == one || x0 == zoo {
                    return log_form();
                }
                let q = self.sub_r(&one, &self.pow_r(&x0, &self.int(2))?)?;
                if negative(&q) == Some(true) {
                    let ndir = self.asymptotic_dir(arg, x, &cd)?;
                    let im = self.im_(&ndir);
                    if negative(&im) == Some(true) {
                        if negative(&x0) == Some(true) {
                            return self.sub_r(&fx0()?, &ipi);
                        }
                    } else if positive(&im) == Some(true) {
                        if positive(&x0) == Some(true) {
                            return self.add_r(vec![fx0()?, ipi]);
                        }
                    } else {
                        return log_form();
                    }
                }
                fx0()
            }
            _ => {
                // acoth
                if x0 == zoo {
                    return self.asymptotic_lt0(&self.div_r(&one, arg)?, x);
                }
                if is_nan(&x0) {
                    return nan_case();
                }
                if x0 == m1 || x0 == one || x0.is_zero() {
                    return log_form();
                }
                let q = self.sub_r(&one, &self.pow_r(&x0, &self.int(2))?)?;
                if facts(&x0).real() == Some(true) && positive(&q) == Some(true) {
                    let ndir = self.asymptotic_dir(arg, x, &cd)?;
                    let im = self.im_(&ndir);
                    if negative(&im) == Some(true) {
                        if positive(&x0) == Some(true) {
                            return self.add_r(vec![fx0()?, ipi]);
                        }
                    } else if positive(&im) == Some(true) {
                        if negative(&x0) == Some(true) {
                            return self.sub_r(&fx0()?, &ipi);
                        }
                    } else {
                        return log_form();
                    }
                }
                fx0()
            }
        }
    }
}
