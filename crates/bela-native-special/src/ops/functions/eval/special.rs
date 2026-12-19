//! `eval` of the `sympy.functions.special` classes.

use crate::op::{Lit, Op, Ty, opt, pos, varargs};
use crate::ops::functions::eval::fn_eval;

fn_eval!(
    EVAL_BESSELBASE,
    "special.bessel",
    "BesselBase",
    [pos("nu", Ty::Any), pos("z", Ty::Any)]
);
fn_eval!(
    EVAL_BESSELJ,
    "special.bessel",
    "besselj",
    [pos("nu", Ty::Any), pos("z", Ty::Any)]
);
fn_eval!(
    EVAL_BESSELY,
    "special.bessel",
    "bessely",
    [pos("nu", Ty::Any), pos("z", Ty::Any)]
);
fn_eval!(
    EVAL_BESSELI,
    "special.bessel",
    "besseli",
    [pos("nu", Ty::Any), pos("z", Ty::Any)]
);
fn_eval!(
    EVAL_BESSELK,
    "special.bessel",
    "besselk",
    [pos("nu", Ty::Any), pos("z", Ty::Any)]
);
fn_eval!(
    EVAL_JN,
    "special.bessel",
    "jn",
    [pos("nu", Ty::Any), pos("z", Ty::Any)]
);
fn_eval!(
    EVAL_AIRYAI,
    "special.bessel",
    "airyai",
    [pos("arg", Ty::Any)]
);
fn_eval!(
    EVAL_AIRYBI,
    "special.bessel",
    "airybi",
    [pos("arg", Ty::Any)]
);
fn_eval!(
    EVAL_AIRYAIPRIME,
    "special.bessel",
    "airyaiprime",
    [pos("arg", Ty::Any)]
);
fn_eval!(
    EVAL_AIRYBIPRIME,
    "special.bessel",
    "airybiprime",
    [pos("arg", Ty::Any)]
);
fn_eval!(
    EVAL_MARCUMQ,
    "special.bessel",
    "marcumq",
    [pos("m", Ty::Any), pos("a", Ty::Any), pos("b", Ty::Any)]
);
fn_eval!(
    EVAL_BETA,
    "special.beta_functions",
    "beta",
    [pos("x", Ty::Any), opt("y", Ty::Any, Lit::None)]
);
fn_eval!(
    EVAL_DIRACDELTA,
    "special.delta_functions",
    "DiracDelta",
    [pos("arg", Ty::Any), opt("k", Ty::Any, Lit::Int(0))]
);
fn_eval!(
    EVAL_HEAVISIDE,
    "special.delta_functions",
    "Heaviside",
    [pos("arg", Ty::Any), opt("H0", Ty::Any, Lit::Name("1/2"))]
);
fn_eval!(
    EVAL_ELLIPTIC_K,
    "special.elliptic_integrals",
    "elliptic_k",
    [pos("m", Ty::Any)]
);
fn_eval!(
    EVAL_ELLIPTIC_F,
    "special.elliptic_integrals",
    "elliptic_f",
    [pos("z", Ty::Any), pos("m", Ty::Any)]
);
fn_eval!(
    EVAL_ELLIPTIC_E,
    "special.elliptic_integrals",
    "elliptic_e",
    [pos("m", Ty::Any), opt("z", Ty::Any, Lit::None)]
);
fn_eval!(
    EVAL_ELLIPTIC_PI,
    "special.elliptic_integrals",
    "elliptic_pi",
    [
        pos("n", Ty::Any),
        pos("m", Ty::Any),
        opt("z", Ty::Any, Lit::None)
    ]
);
fn_eval!(
    EVAL_ERF,
    "special.error_functions",
    "erf",
    [pos("arg", Ty::Any)]
);
fn_eval!(
    EVAL_ERFC,
    "special.error_functions",
    "erfc",
    [pos("arg", Ty::Any)]
);
fn_eval!(
    EVAL_ERFI,
    "special.error_functions",
    "erfi",
    [pos("z", Ty::Any)]
);
fn_eval!(
    EVAL_ERF2,
    "special.error_functions",
    "erf2",
    [pos("x", Ty::Any), pos("y", Ty::Any)]
);
fn_eval!(
    EVAL_ERFINV,
    "special.error_functions",
    "erfinv",
    [pos("z", Ty::Any)]
);
fn_eval!(
    EVAL_ERFCINV,
    "special.error_functions",
    "erfcinv",
    [pos("z", Ty::Any)]
);
fn_eval!(
    EVAL_ERF2INV,
    "special.error_functions",
    "erf2inv",
    [pos("x", Ty::Any), pos("y", Ty::Any)]
);
fn_eval!(
    EVAL_EI,
    "special.error_functions",
    "Ei",
    [pos("z", Ty::Any)]
);
fn_eval!(
    EVAL_EXPINT,
    "special.error_functions",
    "expint",
    [pos("nu", Ty::Any), pos("z", Ty::Any)]
);
fn_eval!(
    EVAL_LI,
    "special.error_functions",
    "li",
    [pos("z", Ty::Any)]
);
fn_eval!(
    EVAL_LI_CAPITAL,
    "special.error_functions",
    "Li",
    [pos("z", Ty::Any)]
);
fn_eval!(
    EVAL_TRIGONOMETRICINTEGRAL,
    "special.error_functions",
    "TrigonometricIntegral",
    [pos("z", Ty::Any)]
);
fn_eval!(
    EVAL_FRESNELINTEGRAL,
    "special.error_functions",
    "FresnelIntegral",
    [pos("z", Ty::Any)]
);
fn_eval!(
    EVAL_GAMMA,
    "special.gamma_functions",
    "gamma",
    [pos("arg", Ty::Any)]
);
fn_eval!(
    EVAL_LOWERGAMMA,
    "special.gamma_functions",
    "lowergamma",
    [pos("a", Ty::Any), pos("x", Ty::Any)]
);
fn_eval!(
    EVAL_UPPERGAMMA,
    "special.gamma_functions",
    "uppergamma",
    [pos("a", Ty::Any), pos("z", Ty::Any)]
);
fn_eval!(
    EVAL_POLYGAMMA,
    "special.gamma_functions",
    "polygamma",
    [pos("n", Ty::Any), pos("z", Ty::Any)]
);
fn_eval!(
    EVAL_LOGGAMMA,
    "special.gamma_functions",
    "loggamma",
    [pos("z", Ty::Any)]
);
fn_eval!(
    EVAL_DIGAMMA,
    "special.gamma_functions",
    "digamma",
    [pos("z", Ty::Any)]
);
fn_eval!(
    EVAL_TRIGAMMA,
    "special.gamma_functions",
    "trigamma",
    [pos("z", Ty::Any)]
);
fn_eval!(
    EVAL_MULTIGAMMA,
    "special.gamma_functions",
    "multigamma",
    [pos("x", Ty::Any), pos("p", Ty::Any)]
);
fn_eval!(
    EVAL_HYPER,
    "special.hyper",
    "hyper",
    [pos("ap", Ty::Any), pos("bq", Ty::Any), pos("z", Ty::Any)]
);
fn_eval!(
    EVAL_APPELLF1,
    "special.hyper",
    "appellf1",
    [
        pos("a", Ty::Any),
        pos("b1", Ty::Any),
        pos("b2", Ty::Any),
        pos("c", Ty::Any),
        pos("x", Ty::Any),
        pos("y", Ty::Any)
    ]
);
fn_eval!(
    EVAL_MATHIEUS,
    "special.mathieu_functions",
    "mathieus",
    [pos("a", Ty::Any), pos("q", Ty::Any), pos("z", Ty::Any)]
);
fn_eval!(
    EVAL_MATHIEUC,
    "special.mathieu_functions",
    "mathieuc",
    [pos("a", Ty::Any), pos("q", Ty::Any), pos("z", Ty::Any)]
);
fn_eval!(
    EVAL_MATHIEUSPRIME,
    "special.mathieu_functions",
    "mathieusprime",
    [pos("a", Ty::Any), pos("q", Ty::Any), pos("z", Ty::Any)]
);
fn_eval!(
    EVAL_MATHIEUCPRIME,
    "special.mathieu_functions",
    "mathieucprime",
    [pos("a", Ty::Any), pos("q", Ty::Any), pos("z", Ty::Any)]
);
fn_eval!(
    EVAL_JACOBI,
    "special.polynomials",
    "jacobi",
    [
        pos("n", Ty::Any),
        pos("a", Ty::Any),
        pos("b", Ty::Any),
        pos("x", Ty::Any)
    ]
);
fn_eval!(
    EVAL_GEGENBAUER,
    "special.polynomials",
    "gegenbauer",
    [pos("n", Ty::Any), pos("a", Ty::Any), pos("x", Ty::Any)]
);
fn_eval!(
    EVAL_CHEBYSHEVT,
    "special.polynomials",
    "chebyshevt",
    [pos("n", Ty::Any), pos("x", Ty::Any)]
);
fn_eval!(
    EVAL_CHEBYSHEVU,
    "special.polynomials",
    "chebyshevu",
    [pos("n", Ty::Any), pos("x", Ty::Any)]
);
fn_eval!(
    EVAL_CHEBYSHEVT_ROOT,
    "special.polynomials",
    "chebyshevt_root",
    [pos("n", Ty::Any), pos("k", Ty::Any)]
);
fn_eval!(
    EVAL_CHEBYSHEVU_ROOT,
    "special.polynomials",
    "chebyshevu_root",
    [pos("n", Ty::Any), pos("k", Ty::Any)]
);
fn_eval!(
    EVAL_LEGENDRE,
    "special.polynomials",
    "legendre",
    [pos("n", Ty::Any), pos("x", Ty::Any)]
);
fn_eval!(
    EVAL_ASSOC_LEGENDRE,
    "special.polynomials",
    "assoc_legendre",
    [pos("n", Ty::Any), pos("m", Ty::Any), pos("x", Ty::Any)]
);
fn_eval!(
    EVAL_HERMITE,
    "special.polynomials",
    "hermite",
    [pos("n", Ty::Any), pos("x", Ty::Any)]
);
fn_eval!(
    EVAL_HERMITE_PROB,
    "special.polynomials",
    "hermite_prob",
    [pos("n", Ty::Any), pos("x", Ty::Any)]
);
fn_eval!(
    EVAL_LAGUERRE,
    "special.polynomials",
    "laguerre",
    [pos("n", Ty::Any), pos("x", Ty::Any)]
);
fn_eval!(
    EVAL_ASSOC_LAGUERRE,
    "special.polynomials",
    "assoc_laguerre",
    [pos("n", Ty::Any), pos("alpha", Ty::Any), pos("x", Ty::Any)]
);
fn_eval!(
    EVAL_SINGULARITYFUNCTION,
    "special.singularity_functions",
    "SingularityFunction",
    [
        pos("variable", Ty::Any),
        pos("offset", Ty::Any),
        pos("exponent", Ty::Any)
    ]
);
fn_eval!(
    EVAL_YNM,
    "special.spherical_harmonics",
    "Ynm",
    [
        pos("n", Ty::Any),
        pos("m", Ty::Any),
        pos("theta", Ty::Any),
        pos("phi", Ty::Any)
    ]
);
fn_eval!(
    EVAL_ZNM,
    "special.spherical_harmonics",
    "Znm",
    [
        pos("n", Ty::Any),
        pos("m", Ty::Any),
        pos("theta", Ty::Any),
        pos("phi", Ty::Any)
    ]
);
fn_eval!(
    EVAL_LEVICIVITA,
    "special.tensor_functions",
    "LeviCivita",
    [varargs("args", Ty::Any)]
);
fn_eval!(
    EVAL_KRONECKERDELTA,
    "special.tensor_functions",
    "KroneckerDelta",
    [
        pos("i", Ty::Any),
        pos("j", Ty::Any),
        opt("delta_range", Ty::Any, Lit::None)
    ]
);
fn_eval!(
    EVAL_POLYLOG,
    "special.zeta_functions",
    "polylog",
    [pos("s", Ty::Any), pos("z", Ty::Any)]
);
fn_eval!(
    EVAL_ZETA,
    "special.zeta_functions",
    "zeta",
    [pos("s", Ty::Any), opt("a", Ty::Any, Lit::None)]
);
fn_eval!(
    EVAL_DIRICHLET_ETA,
    "special.zeta_functions",
    "dirichlet_eta",
    [pos("s", Ty::Any), opt("a", Ty::Any, Lit::None)]
);
fn_eval!(
    EVAL_RIEMANN_XI,
    "special.zeta_functions",
    "riemann_xi",
    [pos("s", Ty::Any)]
);
fn_eval!(
    EVAL_STIELTJES,
    "special.zeta_functions",
    "stieltjes",
    [pos("n", Ty::Any), opt("a", Ty::Any, Lit::None)]
);
