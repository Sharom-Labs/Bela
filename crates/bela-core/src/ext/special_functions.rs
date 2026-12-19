//! The class methods of the special functions (`sympy/functions/special/`),
//! for the kernel's generic operations: construction's `eval`, `fdiff`,
//! `_eval_conjugate`, `_eval_expand_func`, the `_eval_is_<fact>` handlers,
//! the rewrites, `doit`, `as_real_imag`, and the series methods
//! (`taylor_term`, `_eval_nseries`, `_eval_as_leading_term`,
//! `_eval_aseries`, the gruntz tractable rewrite, `_eval_is_meromorphic`).
//!
//! The functions are kernel heads (`Func::is_special_fn`); their methods
//! live in `bela-special` (`crate::special_functions` until the peel),
//! which registers them with [`register`]. The kernel dispatches in
//! `build/special_hook.rs`, which also keeps the methods of the members of
//! that `Func` range that SymPy counts as elementary (`exp_polar`,
//! `polar_lift`, `periodic_argument`, `principal_branch`, `sinc`, `Rem`).
//! A selected method without its provider records a missing-owner internal
//! error. Registered providers may legitimately answer "no rule", selecting
//! the generic behaviour as for an undefined function.

use std::sync::OnceLock;

use crate::assume::Fact;
use crate::error::Result;
use crate::expr::{Context, Expr, Func};
use crate::rewrite::Target;

/// The special functions' class methods. `f` is the function, `args` its
/// arguments and `e` (where given) the function node itself.
pub trait SpecialFunctions: Send + Sync + 'static {
    /// `cls.eval(*args)`: `None` leaves the function unevaluated.
    fn eval(&self, cx: &Context, f: Func, args: &[Expr]) -> Option<Expr>;

    /// `e.fdiff(i + 1)`, or `None` where SymPy raises `ArgumentIndexError`.
    fn fdiff(&self, cx: &Context, e: &Expr, f: Func, args: &[Expr], i: usize) -> Option<Expr>;

    /// `_eval_conjugate()`, or `None` for the default.
    fn conjugate(&self, cx: &Context, f: Func, args: &[Expr]) -> Option<Expr>;

    /// `_eval_expand_func()`, or `None` where there is none.
    fn expand_func(&self, cx: &Context, e: &Expr, f: Func, args: &[Expr]) -> Option<Expr>;

    /// The class's `_eval_is_<fact>` handler: `None` where it has none,
    /// `Some(answer)` otherwise.
    fn fact(&self, cx: &Context, f: Func, args: &[Expr], fact: Fact) -> Option<Option<bool>>;

    /// `_eval_rewrite_as_<target>` of a special function, and the rules
    /// that rewrite `zeta`, `catalan`, `polygamma` and `beta` in terms of
    /// special functions: `None` where there is no rule.
    fn rewrite(
        &self,
        cx: &Context,
        e: &Expr,
        f: Func,
        args: &[Expr],
        target: Target,
    ) -> Result<Option<Expr>>;

    /// `DiracDelta`'s and `Heaviside`'s `_eval_rewrite_as_SingularityFunction`.
    fn delta_rewrite(&self, cx: &Context, e: &Expr, args: &[Expr]) -> Result<Option<Expr>>;

    /// `as_real_imag()` of the classes that define it (`AiryBase`).
    fn as_real_imag(&self, cx: &Context, f: Func, args: &[Expr]) -> Option<(Expr, Expr)>;

    /// `e.doit()` of the classes with a `doit` of their own (`beta`,
    /// `LeviCivita`; `args` are the arguments after `doit`), or `None`.
    fn doit(&self, cx: &Context, f: Func, e: &Expr, args: &[Expr]) -> Option<Result<Expr>>;

    /// `TupleParametersBase._eval_derivative(s)` of `hyper` and `meijerg`:
    /// `None` gives `Derivative(e, s)`.
    fn param_derivative(
        &self,
        cx: &Context,
        e: &Expr,
        f: Func,
        args: &[Expr],
        s: &Expr,
    ) -> Result<Option<Expr>>;

    /// `taylor_term(n, x)`, or `None` where the class has none.
    fn taylor_term(&self, cx: &Context, f: Func, n: i64, x: &Expr) -> Option<Expr>;

    /// `_eval_nseries`, or `None` for `Function._eval_nseries`.
    #[allow(clippy::too_many_arguments)]
    fn nseries(
        &self,
        cx: &Context,
        e: &Expr,
        f: Func,
        args: &[Expr],
        x: &Expr,
        n: &Expr,
        logx: Option<&Expr>,
        cdir: &Expr,
    ) -> Result<Option<Expr>>;

    /// `_eval_as_leading_term`, or `None` for `Function`'s.
    #[allow(clippy::too_many_arguments)]
    fn leading_term(
        &self,
        cx: &Context,
        e: &Expr,
        f: Func,
        args: &[Expr],
        x: &Expr,
        logx: Option<&Expr>,
        cdir: &Expr,
    ) -> Result<Option<Expr>>;

    /// `_eval_aseries(n, args0, x, logx)`, or `None` where there is none.
    fn aseries(
        &self,
        cx: &Context,
        e: &Expr,
        n: &Expr,
        args0: &[Expr],
        x: &Expr,
        logx: Option<&Expr>,
    ) -> Result<Option<Expr>>;

    /// `_eval_rewrite_as_tractable(*new, limitvar)` (gruntz), or `None`.
    fn tractable_limitvar(
        &self,
        cx: &Context,
        e: &Expr,
        new: &[Expr],
        limitvar: &Expr,
    ) -> Result<Option<Expr>>;

    /// `_eval_is_meromorphic(x, a)` of the Bessel functions, given that of
    /// the argument (`z_merom`).
    fn is_meromorphic(
        &self,
        cx: &Context,
        f: Func,
        args: &[Expr],
        x: &Expr,
        a: &Expr,
        z_merom: Option<bool>,
    ) -> Result<Option<bool>>;

    // prep-orthobool
    /// A fallible fdiff rule: orthogonal parameter derivatives can fail.
    /// Existing families retain their original infallible fdiff behavior.
    fn fdiff_checked(
        &self,
        cx: &Context,
        e: &Expr,
        f: Func,
        args: &[Expr],
        i: usize,
    ) -> Result<Option<Expr>> {
        Ok(self.fdiff(cx, e, f, args, i))
    }
    // prep-funcs: class overrides, with no-rule defaults for other providers.
    fn modulo(&self, _cx: &Context, _n: &Expr, _d: &Expr) -> Option<Expr> {
        None
    }

    fn expand_delta(&self, _cx: &Context, _d: &Expr, _x: &Expr) -> Result<Expr> {
        Err(crate::Error::Unsupported(
            "DiracDelta expansion: special functions are not installed".into(),
        ))
    }

    // E1: binary precision; outer None requests generic Function conversion,
    // Some(None) is a handled but unavailable class evaluation.
    fn evalf(&self, _cx: &Context, _f: Func, _args: &[Expr], _prec: i64) -> Option<Option<Expr>> {
        None
    }

    fn mpmath(
        &self,
        _f: Func,
        _args: &[bela_mp::context::MpNum],
        _prec: i64,
    ) -> Option<bela_mp::context::MpNum> {
        None
    }
}

static HOOK: OnceLock<&'static dyn SpecialFunctions> = OnceLock::new();

/// Register the special functions' methods (the first registration wins).
pub fn register(methods: &'static dyn SpecialFunctions) {
    let _ = HOOK.set(methods);
}

/// The registered methods, or `None` before the special functions are
/// installed.
#[inline]
pub fn get() -> Option<&'static dyn SpecialFunctions> {
    HOOK.get()
        .copied()
        .or_else(|| super::required::unavailable("bela-special", "special function methods"))
}
