//! Native signatures for functions whose engine arguments are in a
//! different order or include an implicit endpoint.
use bela_core::Func;

use crate::op::{Lit, Ty, kwonly, kwonly_required, pos};
use crate::{Op, Value};

macro_rules! ordered {
    ($($id:ident = $f:ident, $name:literal,
        [$($param:expr),*], $args:expr, $hint:literal, $doc:literal;)*) => {$(
        pub static $id: Op = Op::function(
            concat!("native.", $name),
            concat!("sympy_bela.ext.native.", $name),
            &[$($param),*],
            Ty::Basic,
            |c, a| {
                let args = ($args)(c, a)?;
                Ok(Value::Expr(c.core.func(Func::$f, &args)?))
            },
        )
        .native_construction()
        .missing_argument_hint($hint)
        .positional_overflow_hint($hint)
        .source_documentation(Some($doc));
    )*};
}

const X: crate::op::Param = pos("x", Ty::Basic);
const N: crate::op::Param = pos("n", Ty::Basic);
const ORDER: crate::op::Param = kwonly_required("order", Ty::Basic);
const DEGREE: crate::op::Param = kwonly_required("degree", Ty::Basic);
const ALPHA: crate::op::Param = kwonly_required("alpha", Ty::Basic);
const BETA: crate::op::Param = kwonly_required("beta", Ty::Basic);
const CHARACTERISTIC: crate::op::Param = kwonly_required("characteristic", Ty::Basic);
const Q: crate::op::Param = kwonly_required("q", Ty::Basic);

fn permute<const N: usize>(
    c: &crate::Ctx<'_>,
    a: &crate::Args,
    indices: [usize; N],
) -> crate::Result<Vec<bela_core::Expr>> {
    indices.into_iter().map(|i| a.expr(c, i)).collect()
}

fn beta_args(c: &crate::Ctx<'_>, a: &crate::Args) -> crate::Result<Vec<bela_core::Expr>> {
    Ok(vec![
        a.expr(c, 1)?,
        a.expr(c, 2)?,
        c.core.zero(),
        a.expr(c, 0)?,
    ])
}

ordered! {
    RISING_FACTORIAL = RisingFactorial, "rising_factorial", [X, N],
        |c, a| permute(c, a, [0, 1]), "pass x and n: rising_factorial(x, n)",
        "The rising factorial x*(x + 1)*...*(x + n - 1) for nonnegative integer n.";
    FALLING_FACTORIAL = FallingFactorial, "falling_factorial", [X, N],
        |c, a| permute(c, a, [0, 1]), "pass x and n: falling_factorial(x, n)",
        "The falling factorial x*(x - 1)*...*(x - n + 1) for nonnegative integer n.";
    LEGENDRE = Legendre, "legendre", [X, DEGREE],
        |c, a| permute(c, a, [1, 0]), "pass degree=n by keyword",
        "The Legendre polynomial P_n(x).";
    LAGUERRE = AssocLaguerre, "laguerre", [X, DEGREE, kwonly("alpha", Ty::Basic, Lit::Int(0))],
        |c, a| permute(c, a, [1, 2, 0]), "pass degree=n by keyword; alpha defaults to 0",
        "The generalized Laguerre polynomial L_n^(alpha)(x); alpha=0 gives ordinary Laguerre.";
    GEGENBAUER = Gegenbauer, "gegenbauer", [X, DEGREE, ALPHA],
        |c, a| permute(c, a, [1, 2, 0]), "pass degree=n and alpha=a by keyword",
        "The Gegenbauer polynomial C_n^(alpha)(x).";
    JACOBI_POLYNOMIAL = Jacobi, "jacobi_polynomial", [X, DEGREE, ALPHA, BETA],
        |c, a| permute(c, a, [1, 2, 3, 0]), "pass degree=n, alpha=a and beta=b by keyword",
        "The Jacobi polynomial P_n^(alpha,beta)(x).";
    POLYGAMMA = Polygamma, "polygamma", [X, ORDER],
        |c, a| permute(c, a, [1, 0]), "pass order=n by keyword",
        "The polygamma function, the n-th derivative of the digamma function.";
    GENERALIZED_EXPONENTIAL_INTEGRAL = Expint, "generalized_exponential_integral", [X, ORDER],
        |c, a| permute(c, a, [1, 0]), "pass order=n by keyword",
        "The generalized exponential integral E_n(x), the integral of exp(-x*t)/t**n from 1 to infinity.";
    BETA_INCOMPLETE = Betainc, "beta_incomplete", [X, ALPHA, BETA],
        beta_args, "pass alpha=a and beta=b by keyword",
        "The incomplete beta integral B_x(alpha, beta) from 0 to x.";
    BETA_INCOMPLETE_REGULARIZED = BetaincRegularized, "beta_incomplete_regularized", [X, ALPHA, BETA],
        beta_args, "pass alpha=a and beta=b by keyword",
        "The regularized incomplete beta I_x(alpha, beta) = B_x(alpha, beta)/B(alpha, beta).";
    MARCUM_Q = Marcumq, "marcum_q", [pos("b", Ty::Basic), ORDER, kwonly_required("noncentrality", Ty::Basic)],
        |c, a| permute(c, a, [1, 2, 0]), "pass order=m and noncentrality=a by keyword",
        "The generalized Marcum Q of order m, noncentrality a and threshold b.";
    MATHIEU_C = Mathieuc, "mathieu_c", [X, CHARACTERISTIC, Q],
        |c, a| permute(c, a, [1, 2, 0]), "pass characteristic=a and q=q by keyword",
        "The even Mathieu solution C(a, q, x).";
    MATHIEU_S = Mathieus, "mathieu_s", [X, CHARACTERISTIC, Q],
        |c, a| permute(c, a, [1, 2, 0]), "pass characteristic=a and q=q by keyword",
        "The odd Mathieu solution S(a, q, x).";
}

crate::register_ops! {
    RISING_FACTORIAL, FALLING_FACTORIAL, LEGENDRE, LAGUERRE, GEGENBAUER,
    JACOBI_POLYNOMIAL, POLYGAMMA, GENERALIZED_EXPONENTIAL_INTEGRAL,
    BETA_INCOMPLETE, BETA_INCOMPLETE_REGULARIZED, MARCUM_Q, MATHIEU_C, MATHIEU_S
}
