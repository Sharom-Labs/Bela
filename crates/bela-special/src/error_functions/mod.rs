//! `sympy/functions/special/error_functions.py`: `eval` and `fdiff` of
//! the error functions (`erf`, `erfc`, `erfi`, `erf2` and their inverses,
//! with the helper `_erfs`); the exponential, logarithmic, trigonometric
//! and Fresnel integrals are in the submodules.
#[allow(unused_imports)]
use crate::prelude::*;

pub mod expint;
pub mod fresnel;
pub(crate) mod native;
pub mod trig;

pub(crate) use trig::trigfunc as trigfunc_of;

use super::util::*;
use crate::assume::facts;
use crate::expr::{Expr, Func};

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait ErrorFunctionsContextInternal {
    /// `eval` of `erf`, `erfc`, `erfi`, `erf2`, `erfinv`, `erfcinv`,
    /// `erf2inv`, `_erfs` and `_eis`.
    fn eval_erf_family(&self, f: Func, a: &[Expr]) -> Option<Expr>;
    /// `erf.eval(arg)`.
    fn eval_erf(&self, arg: &Expr) -> Option<Expr>;
    /// `erfc.eval(arg)`.
    fn eval_erfc(&self, arg: &Expr) -> Option<Expr>;
    /// `erfi.eval(z)`.
    fn eval_erfi(&self, z: &Expr) -> Option<Expr>;
    /// `erf(y) - erf(x)`.
    fn erf_diff(&self, x: &Expr, y: &Expr) -> Expr;
    /// `erf2.eval(x, y)`.
    fn eval_erf2(&self, x: &Expr, y: &Expr) -> Option<Expr>;
    /// `erfinv.eval(z)`.
    fn eval_erfinv(&self, z: &Expr) -> Option<Expr>;
    /// `erfcinv.eval(z)`.
    fn eval_erfcinv(&self, z: &Expr) -> Option<Expr>;
    /// `erf2inv.eval(x, y)`.
    fn eval_erf2inv(&self, x: &Expr, y: &Expr) -> Option<Expr>;
    /// `2*exp(sign*x**2)/sqrt(pi)` times `c`.
    fn gauss(&self, c: i64, sign: i64, x: &Expr) -> Expr;
    /// `fdiff` of the functions of `error_functions.py`, or `None` for
    /// `ArgumentIndexError`.
    fn error_fdiff(&self, e: &Expr, f: Func, a: &[Expr], i: usize) -> Option<Expr>;
}

impl ErrorFunctionsContextInternal for crate::Context {
    fn eval_erf_family(&self, f: Func, a: &[Expr]) -> Option<Expr> {
        match f {
            Func::Erf => self.eval_erf(&a[0]),
            Func::Erfc => self.eval_erfc(&a[0]),
            Func::Erfi => self.eval_erfi(&a[0]),
            Func::Erf2 => self.eval_erf2(&a[0], &a[1]),
            Func::Erfinv => self.eval_erfinv(&a[0]),
            Func::Erfcinv => self.eval_erfcinv(&a[0]),
            Func::Erf2inv => self.eval_erf2inv(&a[0], &a[1]),
            // `_erfs.eval`
            Func::Erfs => (facts(&a[0]).zero() == Some(true)).then(|| self.one()),
            _ => None,
        }
    }
    fn eval_erf(&self, arg: &Expr) -> Option<Expr> {
        if is_number_class(arg) {
            if is_nan(arg) {
                return Some(self.nan());
            } else if is_oo(arg) {
                return Some(self.one());
            } else if is_neg_oo(arg) {
                return Some(self.int(-1));
            } else if facts(arg).zero() == Some(true) {
                return Some(self.zero());
            }
        }
        if let Some(x) = func_args(arg, Func::Erfinv) {
            return Some(x[0].clone());
        }
        if let Some(x) = func_args(arg, Func::Erfcinv) {
            return Some(self.sub_(&self.one(), &x[0]));
        }
        if facts(arg).zero() == Some(true) {
            return Some(self.zero());
        }
        // Only happens with unevaluated erf2inv
        if let Some(x) = func_args(arg, Func::Erf2inv) {
            if facts(&x[0]).zero() == Some(true) {
                return Some(x[1].clone());
            }
        }
        // Try to pull out factors of I
        if let Some(t) = self.extract_multiplicatively(arg, &self.i_unit()) {
            if is_oo(&t) || is_neg_oo(&t) {
                return Some(arg.clone());
            }
        }
        // Try to pull out factors of -1
        if self.could_extract_minus_sign(arg) {
            return Some(self.neg_(&self.sf1(Func::Erf, &self.neg_(arg))));
        }
        None
    }
    fn eval_erfc(&self, arg: &Expr) -> Option<Expr> {
        if is_number_class(arg) {
            if is_nan(arg) {
                return Some(self.nan());
            } else if is_oo(arg) {
                return Some(self.zero());
            } else if facts(arg).zero() == Some(true) {
                return Some(self.one());
            }
        }
        if let Some(x) = func_args(arg, Func::Erfinv) {
            return Some(self.sub_(&self.one(), &x[0]));
        }
        if let Some(x) = func_args(arg, Func::Erfcinv) {
            return Some(x[0].clone());
        }
        if facts(arg).zero() == Some(true) {
            return Some(self.one());
        }
        if let Some(t) = self.extract_multiplicatively(arg, &self.i_unit()) {
            if is_oo(&t) || is_neg_oo(&t) {
                return Some(self.neg_(arg));
            }
        }
        if self.could_extract_minus_sign(arg) {
            return Some(self.sub_(&self.int(2), &self.sf1(Func::Erfc, &self.neg_(arg))));
        }
        None
    }
    fn eval_erfi(&self, z: &Expr) -> Option<Expr> {
        if is_number_class(z) {
            if is_nan(z) {
                return Some(self.nan());
            } else if facts(z).zero() == Some(true) {
                return Some(self.zero());
            } else if is_oo(z) {
                return Some(self.oo());
            }
        }
        if facts(z).zero() == Some(true) {
            return Some(self.zero());
        }
        if self.could_extract_minus_sign(z) {
            return Some(self.neg_(&self.sf1(Func::Erfi, &self.neg_(z))));
        }
        let i = self.i_unit();
        let nz = self.extract_multiplicatively(z, &i)?;
        if is_oo(&nz) {
            return Some(i);
        }
        if let Some(x) = func_args(&nz, Func::Erfinv) {
            return Some(self.m2(&i, &x[0]));
        }
        if let Some(x) = func_args(&nz, Func::Erfcinv) {
            return Some(self.m2(&i, &self.sub_(&self.one(), &x[0])));
        }
        if let Some(x) = func_args(&nz, Func::Erf2inv) {
            if facts(&x[0]).zero() == Some(true) {
                return Some(self.m2(&i, &x[1]));
            }
        }
        None
    }
    fn erf_diff(&self, x: &Expr, y: &Expr) -> Expr {
        self.sub_(&self.sf1(Func::Erf, y), &self.sf1(Func::Erf, x))
    }
    fn eval_erf2(&self, x: &Expr, y: &Expr) -> Option<Expr> {
        let chk = |e: &Expr| is_oo(e) || is_neg_oo(e) || is_int_zero(e);
        if is_nan(x) || is_nan(y) {
            return Some(self.nan());
        } else if x == y {
            return Some(self.zero());
        } else if chk(x) || chk(y) {
            return Some(self.erf_diff(x, y));
        }
        if let Some(a) = func_args(y, Func::Erf2inv) {
            if a[0] == *x {
                return Some(a[1].clone());
            }
        }
        if facts(x).zero() == Some(true)
            || facts(y).zero() == Some(true)
            || self.is_real_infinite(x)
            || self.is_real_infinite(y)
        {
            return Some(self.erf_diff(x, y));
        }
        // Try to pull out -1 factor
        let sx = self.could_extract_minus_sign(x);
        let sy = self.could_extract_minus_sign(y);
        if sx && sy {
            return Some(self.neg_(&self.sf2(Func::Erf2, &self.neg_(x), &self.neg_(y))));
        } else if sx || sy {
            return Some(self.erf_diff(x, y));
        }
        None
    }
    fn eval_erfinv(&self, z: &Expr) -> Option<Expr> {
        if is_nan(z) {
            return Some(self.nan());
        } else if is_int(z, -1) {
            return Some(self.neg_oo());
        } else if facts(z).zero() == Some(true) {
            return Some(self.zero());
        } else if is_int_one(z) {
            return Some(self.oo());
        }
        if let Some(a) = func_args(z, Func::Erf) {
            if facts(&a[0]).extended_real() == Some(true) {
                return Some(a[0].clone());
            }
        }
        // Try to pull out factors of -1
        let nz = self.extract_multiplicatively(z, &self.int(-1))?;
        let a = func_args(&nz, Func::Erf)?;
        (facts(&a[0]).extended_real() == Some(true)).then(|| self.neg_(&a[0]))
    }
    fn eval_erfcinv(&self, z: &Expr) -> Option<Expr> {
        if is_nan(z) {
            Some(self.nan())
        } else if facts(z).zero() == Some(true) {
            Some(self.oo())
        } else if is_int_one(z) {
            Some(self.zero())
        } else if is_int(z, 2) {
            Some(self.neg_oo())
        } else {
            None
        }
    }
    fn eval_erf2inv(&self, x: &Expr, y: &Expr) -> Option<Expr> {
        let zx = facts(x).zero() == Some(true);
        let zy = facts(y).zero() == Some(true);
        if is_nan(x) || is_nan(y) {
            Some(self.nan())
        } else if zx && zy {
            Some(self.zero())
        } else if zx && is_int_one(y) {
            Some(self.oo())
        } else if is_int_one(x) && zy {
            Some(self.one())
        } else if zx {
            Some(self.sf1(Func::Erfinv, y))
        } else if is_oo(x) {
            Some(self.sf1(Func::Erfcinv, &self.neg_(y)))
        } else if zy {
            Some(x.clone())
        } else if is_oo(y) {
            Some(self.sf1(Func::Erfinv, x))
        } else {
            None
        }
    }
    fn gauss(&self, c: i64, sign: i64, x: &Expr) -> Expr {
        let e = self.exp1(&self.m2(&self.int(sign), &self.sqr(x)));
        self.div_(&self.m2(&self.int(c), &e), &self.sqrt_pi())
    }
    fn error_fdiff(&self, e: &Expr, f: Func, a: &[Expr], i: usize) -> Option<Expr> {
        let x = &a[0];
        Some(match (f, i) {
            (Func::Erf, 0) => self.gauss(2, -1, x),
            (Func::Erfc, 0) => self.gauss(-2, -1, x),
            (Func::Erfi, 0) => self.gauss(2, 1, x),
            (Func::Erf2, 0) => self.gauss(-2, -1, x),
            (Func::Erf2, 1) => self.gauss(2, -1, &a[1]),
            (Func::Erfinv | Func::Erfcinv, 0) => {
                // sqrt(pi)*exp(self.func(self.args[0])**2)*S.Half
                let v = self.mul_(vec![
                    self.sqrt_pi(),
                    self.exp1(&self.sqr(&self.sf1(f, x))),
                    self.half(),
                ]);
                if f == Func::Erfinv { v } else { self.neg_(&v) }
            }
            // exp(self.func(x,y)**2-x**2)
            (Func::Erf2inv, 0) => self.exp1(&self.sub_(&self.sqr(e), &self.sqr(x))),
            // sqrt(pi)*S.Half*exp(self.func(x,y)**2)
            (Func::Erf2inv, 1) => {
                self.mul_(vec![self.sqrt_pi(), self.half(), self.exp1(&self.sqr(e))])
            }
            // -2/sqrt(pi) + 2*z*_erfs(z)
            (Func::Erfs, 0) => self.add_(vec![
                self.div_(&self.int(-2), &self.sqrt_pi()),
                self.mul_(vec![self.int(2), x.clone(), self.sf1(Func::Erfs, x)]),
            ]),
            // S.One / z - _eis(z)
            (Func::Eis, 0) => self.sub_(&self.div_(&self.one(), x), &self.sf1(Func::Eis, x)),
            (Func::Ei, 0) => {
                let arg = self.unpolarify_(x);
                self.div_(&self.exp1(&arg), &arg)
            }
            (Func::Expint, _) => return self.expint_fdiff(a, i),
            (Func::LogIntegral | Func::OffsetLogIntegral, 0) => {
                self.div_(&self.one(), &self.log1(x))
            }
            (Func::Si | Func::Ci | Func::Shi | Func::Chi, 0) => {
                let arg = self.unpolarify_(x);
                self.div_(&self.sf1(trig::trigfunc(f), &arg), &arg)
            }
            (Func::Fresnels | Func::Fresnelc, 0) => {
                let g = if f == Func::Fresnels {
                    Func::Sin
                } else {
                    Func::Cos
                };
                self.sf1(g, &self.mul_(vec![self.half(), self.pi_(), self.sqr(x)]))
            }
            _ => return None,
        })
    }
}
