//! Native gamma-family names with word boundaries (`log_gamma`, not SymPy's
//! `loggamma`) and the incomplete gamma functions with the main variable
//! first and `s=` keyword-only: `gamma_lower(x, s=a)` (native API design,
//! "Functions sweep"). `double_factorial` replaces SymPy's `factorial2`.
use bela_core::Func;

use super::native_trigonometric::unary;
use crate::op::{Ty, kwonly_required, pos};
use crate::{Op, Value};

unary! {
    LOG_GAMMA = LogGamma, "log_gamma",
        "The logarithm of the gamma function, analytic on the complex plane cut along the \
         negative real axis (not log(gamma(x)) off the positive reals).";
    DOUBLE_FACTORIAL = Factorial2, "double_factorial",
        "The double factorial n!! = n*(n - 2)*(n - 4)*..., ending at 1 or 2; 0!! = 1.";
}

macro_rules! incomplete {
    ($($name:ident = $f:ident, $text:literal, $doc:literal;)*) => {$(
        pub static $name: Op = Op::function(
            concat!("native.", $text),
            concat!("sympy_bela.ext.native.", $text),
            &[pos("x", Ty::Basic), kwonly_required("s", Ty::Basic)],
            Ty::Basic,
            |c, a| {
                let (x, s) = (a.expr(c, 0)?, a.expr(c, 1)?);
                Ok(Value::Expr(c.core.func(Func::$f, &[s, x])?))
            },
        )
        .native_construction()
        .missing_argument_hint(concat!("pass the parameter by keyword: ", $text, "(x, s=a)"))
        .positional_overflow_hint(concat!(
            $text,
            "(x, s=a); SymPy's order (s, x) is the reverse, so s is keyword-only"
        ))
        .source_documentation(Some($doc));
    )*};
}

incomplete! {
    GAMMA_LOWER = Lowergamma, "gamma_lower",
        "The lower incomplete gamma function, the integral of t**(s - 1)*exp(-t) from 0 to x.";
    GAMMA_UPPER = Uppergamma, "gamma_upper",
        "The upper incomplete gamma function, the integral of t**(s - 1)*exp(-t) from x to \
         infinity; gamma_lower(x, s=a) + gamma_upper(x, s=a) == gamma_function(a).";
}

crate::register_ops! { LOG_GAMMA, DOUBLE_FACTORIAL, GAMMA_LOWER, GAMMA_UPPER }
