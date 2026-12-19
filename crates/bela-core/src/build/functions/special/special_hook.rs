//! The kernel's side of the special functions (`Func::is_special_fn`):
//! each generic operation asks the methods registered through
//! `crate::ext::special_functions`, except for the members of that range
//! SymPy counts as elementary (`exp_polar`, `polar_lift`,
//! `periodic_argument`, `principal_branch`, `sinc`, `Rem`), whose `eval`,
//! `fdiff` and assumptions stay here (`build/polar.rs`,
//! `build/miscellaneous.rs`). Without the special functions installed,
//! their `eval` leaves them unevaluated and the other methods answer "no
//! rule".

use crate::assume::{Fact, ask};
use crate::error::Result;
use crate::expr::{Context, Expr, Func};
use crate::ext::special_functions::get;
use crate::rewrite::Target;

fn is(e: &Expr, f: Fact) -> Option<bool> {
    ask(e, f)
}

fn t(e: &Expr, f: Fact) -> bool {
    ask(e, f) == Some(true)
}

/// The `_eval_is_<fact>` handler of `func(*args)`, a special function:
/// `None` where the class has none.
pub(crate) fn special_fn_fact(
    c: &Context,
    func: Func,
    args: &[Expr],
    f: Fact,
) -> Option<Option<bool>> {
    use Fact::*;
    use Func as F;
    match func {
        F::Rem => (f != Commutative).then_some(None),
        F::ExpPolar | F::Sinc => {
            let z = args.first()?;
            let ext_real = || t(z, ExtendedReal);
            Some(match (func, f) {
                // exp_polar (with ExpBase's handlers)
                (F::ExpPolar, ExtendedReal) => ext_real().then_some(true),
                (F::ExpPolar, Zero) => Some(super::func_util::is_neg_oo(z)),
                // ExpBase._eval_is_rational
                (F::ExpPolar, Rational) => match is(z, Zero) {
                    Some(true) => Some(true),
                    zero => (t(z, Rational) && zero == Some(false)).then_some(false),
                },
                (F::ExpPolar, Finite) => {
                    if t(z, Infinite) {
                        if t(z, ExtendedNegative) {
                            Some(true)
                        } else if t(z, ExtendedPositive) {
                            Some(false)
                        } else {
                            None
                        }
                    } else if t(z, Finite) {
                        Some(true)
                    } else {
                        None
                    }
                }
                // sinc
                (F::Sinc, Zero) => c.sinc_is_zero(z),
                (F::Sinc, Real | Finite) => (ext_real() || t(z, Imaginary)).then_some(true),
                _ => return None,
            })
        }
        F::PolarLift | F::PeriodicArgument | F::PrincipalBranch => None,
        _ => get()?.fact(c, func, args, f),
    }
}

impl Context {
    /// The result of an `eval` that can raise: the error is reported by
    /// `Context::func`, or when the result of `subs` and the like reaches
    /// the caller.
    pub fn eval_or_raise(&self, r: Result<Option<Expr>>) -> Option<Expr> {
        r.unwrap_or_else(|e| {
            super::func::raise_eval(e.clone());
            super::defer_error(e);
            None
        })
    }

    /// `cls.eval(*args)` of a special function.
    pub(crate) fn special_fn_eval(&self, f: Func, args: &[Expr]) -> Option<Expr> {
        use Func::*;
        match f {
            ExpPolar => self.eval_exp_polar(&args[0]),
            PolarLift => self.eval_polar_lift(&args[0]),
            PeriodicArgument => self.eval_periodic_argument(&args[0], &args[1]),
            PrincipalBranch => self.eval_principal_branch(&args[0], &args[1]),
            Sinc => self.eval_sinc(&args[0]),
            Rem => self.eval_or_raise(self.eval_rem(&args[0], &args[1])),
            _ => get()?.eval(self, f, args),
        }
    }

    /// `e.fdiff(i + 1)` of a special function, or `None` where SymPy raises
    /// `ArgumentIndexError` (the derivative then stays unevaluated).
    pub(crate) fn special_fn_fdiff(&self, e: &Expr, f: Func, a: &[Expr], i: usize) -> Option<Expr> {
        use Func::*;
        match f {
            Sinc => self.sinc_fdiff(&a[0], i),
            ExpPolar | PolarLift | PeriodicArgument | PrincipalBranch | Rem => None,
            _ => get()?.fdiff(self, e, f, a, i),
        }
    }

    /// `f(*args)._eval_conjugate()`, or `None` for the default.
    pub(crate) fn special_fn_conjugate(&self, f: Func, a: &[Expr]) -> Option<Expr> {
        use Func::*;
        match f {
            ExpPolar | PolarLift | PeriodicArgument | PrincipalBranch | Sinc | Rem => None,
            _ => get()?.conjugate(self, f, a),
        }
    }

    /// `f(*args)._eval_expand_func()`, or `None` where it has none (or it
    /// gives the function back).
    pub(crate) fn special_fn_expand_func(&self, e: &Expr, f: Func, a: &[Expr]) -> Option<Expr> {
        use Func::*;
        match f {
            ExpPolar | PolarLift | PeriodicArgument | PrincipalBranch | Sinc | Rem => None,
            _ => get()?.expand_func(self, e, f, a),
        }
    }

    /// The rewrites of a special function (and of `zeta`, `catalan`,
    /// `polygamma` and `beta` in terms of special functions).
    pub(crate) fn special_fn_rewrite(
        &self,
        e: &Expr,
        f: Func,
        args: &[Expr],
        t: Target,
    ) -> Result<Option<Expr>> {
        match get() {
            Some(h) => h.rewrite(self, e, f, args, t),
            None => Err(crate::ext::required::missing(
                "bela-special",
                "special function operation",
            )),
        }
    }

    /// `DiracDelta(*args)` or `Heaviside(arg, H0)` rewritten as a
    /// `SingularityFunction`.
    pub fn special_fn_delta_rewrite(&self, e: &Expr, args: &[Expr]) -> Result<Option<Expr>> {
        match get() {
            Some(h) => h.delta_rewrite(self, e, args),
            None => Err(crate::ext::required::missing(
                "bela-special",
                "special function operation",
            )),
        }
    }

    /// `as_real_imag()` of the special functions that define it.
    pub(crate) fn special_fn_as_real_imag(&self, f: Func, args: &[Expr]) -> Option<(Expr, Expr)> {
        get()?.as_real_imag(self, f, args)
    }

    /// `doit()` of `beta` and `LeviCivita` (`e` the function, `args` its
    /// arguments after `doit`), or `None`.
    pub(crate) fn special_fn_doit(&self, f: Func, e: &Expr, args: &[Expr]) -> Option<Result<Expr>> {
        get()?.doit(self, f, e, args)
    }

    /// `TupleParametersBase._eval_derivative(s)` of `hyper` and `meijerg`:
    /// `None` gives `Derivative(e, s)`.
    pub(crate) fn special_fn_param_derivative(
        &self,
        e: &Expr,
        f: Func,
        a: &[Expr],
        s: &Expr,
    ) -> Result<Option<Expr>> {
        match get() {
            Some(h) => h.param_derivative(self, e, f, a, s),
            None => Err(crate::ext::required::missing(
                "bela-special",
                "special function operation",
            )),
        }
    }

    /// `taylor_term(n, x)` of a special function.
    pub fn special_fn_taylor_term(&self, f: Func, n: i64, x: &Expr) -> Option<Expr> {
        get()?.taylor_term(self, f, n, x)
    }

    /// `_eval_nseries` of the special functions; `None` for
    /// `Function._eval_nseries`.
    #[allow(clippy::too_many_arguments)]
    pub fn special_fn_nseries(
        &self,
        e: &Expr,
        f: Func,
        args: &[Expr],
        x: &Expr,
        n: &Expr,
        logx: Option<&Expr>,
        cdir: &Expr,
    ) -> Result<Option<Expr>> {
        match get() {
            Some(h) => h.nseries(self, e, f, args, x, n, logx, cdir),
            None => Err(crate::ext::required::missing(
                "bela-special",
                "special function operation",
            )),
        }
    }

    /// `_eval_as_leading_term` of the special functions; `None` for
    /// `Function`'s.
    pub fn special_fn_leading_term(
        &self,
        e: &Expr,
        f: Func,
        args: &[Expr],
        x: &Expr,
        logx: Option<&Expr>,
        cdir: &Expr,
    ) -> Result<Option<Expr>> {
        match get() {
            Some(h) => h.leading_term(self, e, f, args, x, logx, cdir),
            None => Err(crate::ext::required::missing(
                "bela-special",
                "special function operation",
            )),
        }
    }

    /// `_eval_aseries` of the special functions.
    pub fn special_fn_aseries(
        &self,
        e: &Expr,
        n: &Expr,
        args0: &[Expr],
        x: &Expr,
        logx: Option<&Expr>,
    ) -> Result<Option<Expr>> {
        match get() {
            Some(h) => h.aseries(self, e, n, args0, x, logx),
            None => Err(crate::ext::required::missing(
                "bela-special",
                "special function operation",
            )),
        }
    }

    /// `_eval_rewrite_as_tractable(*new, limitvar)` of the special functions.
    pub fn special_fn_tractable_limitvar(
        &self,
        e: &Expr,
        new: &[Expr],
        limitvar: &Expr,
    ) -> Result<Option<Expr>> {
        match get() {
            Some(h) => h.tractable_limitvar(self, e, new, limitvar),
            None => Err(crate::ext::required::missing(
                "bela-special",
                "special function operation",
            )),
        }
    }

    /// `BesselBase._eval_is_meromorphic(x, a)`, given that of the argument.
    pub fn special_fn_is_meromorphic(
        &self,
        f: Func,
        args: &[Expr],
        x: &Expr,
        a: &Expr,
        z_merom: Option<bool>,
    ) -> Result<Option<bool>> {
        match get() {
            Some(h) => h.is_meromorphic(self, f, args, x, a, z_merom),
            None => Err(crate::ext::required::missing(
                "bela-special",
                "special function operation",
            )),
        }
    }
}
