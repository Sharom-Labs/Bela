//! The series methods of `asec`, `acsc`, `asech` and `acsch`.
#[allow(unused_imports)]
use crate::prelude::*;

use super::leading::Logx;
use super::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait AsymptoticInverseRecipContextInternal {
    /// `taylor_term` of `asec`, `acsc`, `asech` and `acsch`.
    fn taylor_term_inverse_recip(&self, f: Func, n: i64, x: &Expr) -> Result<Expr>;
    /// The series at an endpoint of the branch cut of an inverse function
    /// (`asin(1 - t**2)` and the like): `ser.subs(t, sqrt(f)*sqrt(1 + g))`.
    #[allow(clippy::too_many_arguments)]
    fn branch_endpoint_nseries(
        &self,
        f: Func,
        inner: &dyn Fn(&Expr) -> Result<Expr>,
        arg1: &Expr,
        x: &Expr,
        n: &Expr,
        logx: Logx,
        not_meromorphic: Option<Expr>,
    ) -> Result<Expr>;
    /// `_eval_nseries` of `asec`, `acsc`, `asech` and `acsch`.
    #[allow(clippy::too_many_arguments)]
    fn inverse_recip_nseries(
        &self,
        e: &Expr,
        f: Func,
        arg: &Expr,
        x: &Expr,
        n: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr>;
    /// `_eval_as_leading_term` of `asec`, `acsc`, `asech` and `acsch`.
    #[allow(clippy::too_many_arguments)]
    fn inverse_recip_leading_term(
        &self,
        e: &Expr,
        f: Func,
        arg: &Expr,
        x: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr>;
}

impl AsymptoticInverseRecipContextInternal for crate::Context {
    fn taylor_term_inverse_recip(&self, f: Func, n: i64, x: &Expr) -> Result<Expr> {
        use Func::*;
        let i = self.imaginary_unit();
        let pi = self.special(Special::Pi);
        if n == 0 {
            let log2x = self.log_(&self.div_r(&self.int(2), x)?)?;
            return match f {
                Asec => self.mul_r(vec![i, log2x]),
                Acsc => self.add_r(vec![
                    self.div_r(&pi, &self.int(2))?,
                    self.neg_(&self.mul_r(vec![i.clone(), self.log_(&self.int(2))?])?),
                    self.mul_r(vec![i, self.log_(x)?])?,
                ]),
                _ => Ok(log2x),
            };
        }
        if n < 0 || n % 2 == 1 {
            return Ok(self.zero());
        }
        let k = n / 2;
        // R = RisingFactorial(1/2, k)*n; F = factorial(k)*n//2*n//2
        let mut rf = num_rational::BigRational::from_integer(1.into());
        for j in 0..k {
            rf *= num_rational::BigRational::new((2 * j + 1).into(), 2.into());
        }
        let r = self.mul_r(vec![
            self.number(Number::from_big_rational(rf)),
            self.int_(n),
        ])?;
        let mut fact = num_bigint::BigInt::from(1);
        for j in 2..=k {
            fact *= j;
        }
        let fl = |a: num_bigint::BigInt| -> num_bigint::BigInt {
            use num_integer::Integer as _;
            a.div_floor(&num_bigint::BigInt::from(2))
        };
        let ff = fl(fl(fact * n) * n);
        let ff = self.number(Number::Integer(Integer::from(ff)));
        let base = self.div_r(
            &self.mul_r(vec![self.div_r(&r, &ff)?, self.pow_r(x, &self.int_(n))?])?,
            &self.int(4),
        )?;
        match f {
            Asec => self.mul_r(vec![self.neg_(&i), base]),
            Acsc => self.mul_r(vec![i, base]),
            Asech => self.neg_r(&base),
            _ => self.mul_r(vec![self.pow_r(&self.int(-1), &self.int_(k + 1))?, base]),
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn branch_endpoint_nseries(
        &self,
        f: Func,
        inner: &dyn Fn(&Expr) -> Result<Expr>,
        arg1: &Expr,
        x: &Expr,
        n: &Expr,
        logx: Logx,
        not_meromorphic: Option<Expr>,
    ) -> Result<Expr> {
        let t = self.new_dummy(Some("t"), &[(crate::assume::Fact::Positive, true)]);
        let ser = self.rewrite(
            &self.func_r(f, vec![inner(&t)?])?,
            crate::rewrite::Target::Log,
        )?;
        let fl = self.asymptotic_lt0(arg1, x)?;
        let n2 = self.to_int(&super::elementary::terms_of_root(self, &fl, x, n)?)?;
        let ser =
            self.asymptotic_nseries(&ser, Some(&t), &self.zero(), n2, "+", None, &self.zero())?;
        let g = self.div_r(&self.sub_r(arg1, &fl)?, &fl)?;
        if let Some(c) = not_meromorphic {
            if self.asymptotic_is_meromorphic(&g, x, &self.zero())? != Some(true) {
                if n.is_zero() {
                    return self.asymptotic_order(&self.one(), None);
                }
                let o = self.asymptotic_order(&self.sqrt_r(x)?, None)?;
                return self.add_r(vec![c, o]);
            }
        }
        let res1 = self.asymptotic_eval_nseries(
            &self.sqrt_r(&self.add_r(vec![self.one(), g])?)?,
            x,
            n,
            logx,
            &self.zero(),
        )?;
        let res = self.expand_r(&self.mul_r(vec![self.remove_o(&res1), self.sqrt_r(&fl)?])?)?;
        let s = self.expand_r(&self.subs1(&self.remove_o(&ser), &t, &res)?)?;
        let s = self.powsimp(&s, false, Combine::All, false);
        self.add_r(vec![s, self.asymptotic_order_x(&self.pow_r(x, n)?, x)?])
    }
    #[allow(clippy::too_many_arguments)]
    fn inverse_recip_nseries(
        &self,
        e: &Expr,
        f: Func,
        arg: &Expr,
        x: &Expr,
        n: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr> {
        use Func::*;
        let pi = self.special(Special::Pi);
        let i = self.imaginary_unit();
        let one = self.one();
        let m1 = self.int(-1);
        let arg0 = super::elementary::value_at_zero(self, arg, x)?;
        let t2 = |t: &Expr| self.pow_r(t, &self.int(2));
        let ipi = self.mul_r(vec![i.clone(), pi.clone()])?;
        let log_form = || -> Result<Expr> {
            let r = self.rewrite(e, crate::rewrite::Target::Log)?;
            self.asymptotic_eval_nseries(&r, x, n, logx, cdir)
        };
        let cd = if truthy(cdir) {
            cdir.clone()
        } else {
            one.clone()
        };
        match f {
            Asec | Acsc => {
                if arg0 == one {
                    let a1 = self.add_r(vec![m1.clone(), arg.clone()])?;
                    return self.branch_endpoint_nseries(
                        f,
                        &|t| self.add_r(vec![one.clone(), t2(t)?]),
                        &a1,
                        x,
                        n,
                        logx,
                        None,
                    );
                }
                if arg0 == m1 {
                    let a1 = self.sub_r(&m1, arg)?;
                    return self.branch_endpoint_nseries(
                        f,
                        &|t| self.sub_r(&m1, &t2(t)?),
                        &a1,
                        x,
                        n,
                        logx,
                        None,
                    );
                }
                let res = self.asymptotic_function_eval_nseries(e, x, n, logx)?;
                if is_special(&arg0, Special::ComplexInfinity) {
                    return Ok(res);
                }
                let q = self.sub_r(&one, &self.pow_r(&arg0, &self.int(2))?)?;
                if facts(&arg0).real() == Some(true) && positive(&q) == Some(true) {
                    let ndir = self.asymptotic_dir(arg, x, &cd)?;
                    let im = self.im_(&ndir);
                    if negative(&im) == Some(true) {
                        if positive(&arg0) == Some(true) {
                            return if f == Asec {
                                self.neg_r(&res)
                            } else {
                                self.sub_r(&pi, &res)
                            };
                        }
                    } else if positive(&im) == Some(true) {
                        if negative(&arg0) == Some(true) {
                            return if f == Asec {
                                self.sub_r(&self.mul_r(vec![self.int(2), pi])?, &res)
                            } else {
                                self.sub_r(&self.neg_(&pi), &res)
                            };
                        }
                    } else {
                        return log_form();
                    }
                }
                Ok(res)
            }
            Asech => {
                if arg0 == one {
                    let a1 = self.sub_r(&one, arg)?;
                    return self.branch_endpoint_nseries(
                        f,
                        &|t| self.sub_r(&one, &t2(t)?),
                        &a1,
                        x,
                        n,
                        logx,
                        Some(self.zero()),
                    );
                }
                if arg0 == m1 {
                    let a1 = self.add_r(vec![one.clone(), arg.clone()])?;
                    return self.branch_endpoint_nseries(
                        f,
                        &|t| self.add_r(vec![m1.clone(), t2(t)?]),
                        &a1,
                        x,
                        n,
                        logx,
                        Some(ipi.clone()),
                    );
                }
                let res = self.asymptotic_function_eval_nseries(e, x, n, logx)?;
                if is_special(&arg0, Special::ComplexInfinity) {
                    return Ok(res);
                }
                if negative(&arg0) == Some(true)
                    || negative(&self.sub_r(&one, &arg0)?) == Some(true)
                {
                    let ndir = self.asymptotic_dir(arg, x, &cd)?;
                    let im = self.im_(&ndir);
                    if positive(&im) == Some(true) {
                        if positive(&arg0) == Some(true)
                            || negative(&self.add_r(vec![arg0.clone(), one])?) == Some(true)
                        {
                            return self.neg_r(&res);
                        }
                        return self.sub_r(&res, &self.mul_r(vec![self.int(2), ipi])?);
                    } else if negative(&im) != Some(true) {
                        return log_form();
                    }
                }
                Ok(res)
            }
            _ => {
                // acsch
                let half_ipi = self.div_r(&ipi, &self.int(2))?;
                if arg0 == i {
                    let a1 = self.add_r(vec![self.neg_(&i), arg.clone()])?;
                    return self.branch_endpoint_nseries(
                        f,
                        &|t| self.add_r(vec![i.clone(), t2(t)?]),
                        &a1,
                        x,
                        n,
                        logx,
                        Some(self.neg_(&half_ipi)),
                    );
                }
                if arg0 == self.neg_(&i) {
                    let a1 = self.add_r(vec![i.clone(), arg.clone()])?;
                    return self.branch_endpoint_nseries(
                        f,
                        &|t| self.add_r(vec![self.neg_(&i), t2(t)?]),
                        &a1,
                        x,
                        n,
                        logx,
                        Some(half_ipi),
                    );
                }
                let res = self.asymptotic_function_eval_nseries(e, x, n, logx)?;
                if is_special(&arg0, Special::ComplexInfinity) {
                    return Ok(res);
                }
                let q = self.add_r(vec![one.clone(), self.pow_r(&arg0, &self.int(2))?])?;
                if facts(&arg0).imaginary() == Some(true) && positive(&q) == Some(true) {
                    let ndir = self.asymptotic_dir(arg, x, &cd)?;
                    let re = self.re_(&ndir);
                    if positive(&re) == Some(true) {
                        if positive(&self.im_(&arg0)) == Some(true) {
                            return self.sub_r(&self.neg_(&res), &ipi);
                        }
                    } else if negative(&re) == Some(true) {
                        if negative(&self.im_(&arg0)) == Some(true) {
                            return self.add_r(vec![self.neg_(&res), ipi]);
                        }
                    } else {
                        return log_form();
                    }
                }
                Ok(res)
            }
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn inverse_recip_leading_term(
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
        let log_form = |expand: bool| -> Result<Expr> {
            let r = self.rewrite(e, crate::rewrite::Target::Log)?;
            let r = self.asymptotic_eval_as_leading_term(&r, x, logx, cdir)?;
            Ok(if expand { self.expand_(&r) } else { r })
        };
        let nan_case = || -> Result<Expr> {
            let ex = self.func_r(f, vec![self.asymptotic_lt0(arg, x)?])?;
            Ok(if finite(&ex) == Some(true) {
                ex
            } else {
                e.clone()
            })
        };
        match f {
            Asec | Acsc => {
                if is_nan(&x0) {
                    return self.func_r(f, vec![self.asymptotic_lt0(arg, x)?]);
                }
                if f == Asec && x0 == one {
                    let s = self.asymptotic_lt0(&self.sub_r(arg, &one)?, x)?;
                    return self.mul_r(vec![self.sqrt_r(&self.int(2))?, self.sqrt_r(&s)?]);
                }
                let special = if f == Asec {
                    x0 == m1 || x0.is_zero()
                } else {
                    x0 == m1 || x0 == one || x0.is_zero()
                };
                if special {
                    return log_form(f == Acsc);
                }
                if f == Acsc && x0 == zoo {
                    return self.asymptotic_lt0(&self.div_r(&one, arg)?, x);
                }
                let q = self.sub_r(&one, &self.pow_r(&x0, &self.int(2))?)?;
                if facts(&x0).real() == Some(true) && positive(&q) == Some(true) {
                    let ndir = self.asymptotic_dir(arg, x, &cd)?;
                    let im = self.im_(&ndir);
                    if negative(&im) == Some(true) {
                        if positive(&x0) == Some(true) {
                            return if f == Asec {
                                self.neg_r(&fx0()?)
                            } else {
                                self.sub_r(&pi, &fx0()?)
                            };
                        }
                    } else if positive(&im) == Some(true) {
                        if negative(&x0) == Some(true) {
                            return if f == Asec {
                                self.sub_r(&self.mul_r(vec![self.int(2), pi])?, &fx0()?)
                            } else {
                                self.sub_r(&self.neg_(&pi), &fx0()?)
                            };
                        }
                    } else {
                        return log_form(true);
                    }
                }
                fx0()
            }
            Asech => {
                if x0 == m1 || x0.is_zero() || x0 == one || x0 == zoo {
                    return log_form(false);
                }
                if is_nan(&x0) {
                    return nan_case();
                }
                if negative(&x0) == Some(true) || negative(&self.sub_r(&one, &x0)?) == Some(true) {
                    let ndir = self.asymptotic_dir(arg, x, &cd)?;
                    let im = self.im_(&ndir);
                    if positive(&im) == Some(true) {
                        if positive(&x0) == Some(true)
                            || negative(&self.add_r(vec![x0.clone(), one])?) == Some(true)
                        {
                            return self.neg_r(&fx0()?);
                        }
                        return self.sub_r(&fx0()?, &self.mul_r(vec![self.int(2), ipi])?);
                    } else if negative(&im) != Some(true) {
                        return log_form(false);
                    }
                }
                fx0()
            }
            _ => {
                // acsch
                if x0 == self.neg_(&i) || x0 == i || x0.is_zero() {
                    return log_form(false);
                }
                if is_nan(&x0) {
                    return nan_case();
                }
                if x0 == zoo {
                    return self.asymptotic_lt0(&self.div_r(&one, arg)?, x);
                }
                let q = self.add_r(vec![one.clone(), self.pow_r(&x0, &self.int(2))?])?;
                if facts(&x0).imaginary() == Some(true) && positive(&q) == Some(true) {
                    let ndir = self.asymptotic_dir(arg, x, &cd)?;
                    let re = self.re_(&ndir);
                    if positive(&re) == Some(true) {
                        if positive(&self.im_(&x0)) == Some(true) {
                            return self.sub_r(&self.neg_(&fx0()?), &ipi);
                        }
                    } else if negative(&re) == Some(true) {
                        if negative(&self.im_(&x0)) == Some(true) {
                            return self.add_r(vec![self.neg_(&fx0()?), ipi]);
                        }
                    } else {
                        return log_form(false);
                    }
                }
                fx0()
            }
        }
    }
}
