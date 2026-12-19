//! `fdiff` of the `sympy.functions.special` classes.

use crate::op::{Lit, Op, Ty, opt, pos};
use crate::ops::functions::fdiff::{Indices, fn_fdiff};

fn_fdiff!(
    FDIFF_BESSELBASE,
    "special.bessel",
    "BesselBase",
    opt("argindex", Ty::Any, Lit::Int(2)),
    Indices::Except(&[1])
);
fn_fdiff!(
    FDIFF_SPHERICALBESSELBASE,
    "special.bessel",
    "SphericalBesselBase",
    opt("argindex", Ty::Any, Lit::Int(2)),
    Indices::Except(&[1])
);
fn_fdiff!(
    FDIFF_AIRYAI,
    "special.bessel",
    "airyai",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Except(&[])
);
fn_fdiff!(
    FDIFF_AIRYBI,
    "special.bessel",
    "airybi",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Except(&[])
);
fn_fdiff!(
    FDIFF_AIRYAIPRIME,
    "special.bessel",
    "airyaiprime",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Except(&[])
);
fn_fdiff!(
    FDIFF_AIRYBIPRIME,
    "special.bessel",
    "airybiprime",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Except(&[])
);
fn_fdiff!(
    FDIFF_MARCUMQ,
    "special.bessel",
    "marcumq",
    opt("argindex", Ty::Any, Lit::Int(2)),
    Indices::Except(&[1])
);
fn_fdiff!(
    FDIFF_BETA,
    "special.beta_functions",
    "beta",
    pos("argindex", Ty::Any),
    Indices::Except(&[])
);
fn_fdiff!(
    FDIFF_BETAINC,
    "special.beta_functions",
    "betainc",
    pos("argindex", Ty::Any),
    Indices::Except(&[1, 2])
);
fn_fdiff!(
    FDIFF_BETAINC_REGULARIZED,
    "special.beta_functions",
    "betainc_regularized",
    pos("argindex", Ty::Any),
    Indices::Except(&[1, 2])
);
fn_fdiff!(
    FDIFF_DIRACDELTA,
    "special.delta_functions",
    "DiracDelta",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Except(&[])
);
fn_fdiff!(
    FDIFF_HEAVISIDE,
    "special.delta_functions",
    "Heaviside",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Except(&[2])
);
fn_fdiff!(
    FDIFF_ELLIPTIC_K,
    "special.elliptic_integrals",
    "elliptic_k",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Ignored
);
fn_fdiff!(
    FDIFF_ELLIPTIC_F,
    "special.elliptic_integrals",
    "elliptic_f",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Except(&[])
);
fn_fdiff!(
    FDIFF_ELLIPTIC_E,
    "special.elliptic_integrals",
    "elliptic_e",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Except(&[])
);
fn_fdiff!(
    FDIFF_ELLIPTIC_PI,
    "special.elliptic_integrals",
    "elliptic_pi",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Except(&[])
);
fn_fdiff!(
    FDIFF_ERF,
    "special.error_functions",
    "erf",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Except(&[])
);
fn_fdiff!(
    FDIFF_ERFC,
    "special.error_functions",
    "erfc",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Except(&[])
);
fn_fdiff!(
    FDIFF_ERFI,
    "special.error_functions",
    "erfi",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Except(&[])
);
fn_fdiff!(
    FDIFF_ERF2,
    "special.error_functions",
    "erf2",
    pos("argindex", Ty::Any),
    Indices::Except(&[])
);
fn_fdiff!(
    FDIFF_ERFINV,
    "special.error_functions",
    "erfinv",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Except(&[])
);
fn_fdiff!(
    FDIFF_ERFCINV,
    "special.error_functions",
    "erfcinv",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Except(&[])
);
fn_fdiff!(
    FDIFF_ERF2INV,
    "special.error_functions",
    "erf2inv",
    pos("argindex", Ty::Any),
    Indices::Except(&[])
);
fn_fdiff!(
    FDIFF_EI,
    "special.error_functions",
    "Ei",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Except(&[])
);
fn_fdiff!(
    FDIFF_EXPINT,
    "special.error_functions",
    "expint",
    pos("argindex", Ty::Any),
    Indices::Except(&[])
);
fn_fdiff!(
    FDIFF_LI,
    "special.error_functions",
    "li",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Except(&[])
);
fn_fdiff!(
    FDIFF_LI_CAPITAL,
    "special.error_functions",
    "Li",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Except(&[])
);
fn_fdiff!(
    FDIFF_TRIGONOMETRICINTEGRAL,
    "special.error_functions",
    "TrigonometricIntegral",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Except(&[])
);
fn_fdiff!(
    FDIFF_FRESNELINTEGRAL,
    "special.error_functions",
    "FresnelIntegral",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Except(&[])
);
fn_fdiff!(
    FDIFF_GAMMA,
    "special.gamma_functions",
    "gamma",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Except(&[])
);
fn_fdiff!(
    FDIFF_LOWERGAMMA,
    "special.gamma_functions",
    "lowergamma",
    opt("argindex", Ty::Any, Lit::Int(2)),
    Indices::Except(&[])
);
fn_fdiff!(
    FDIFF_UPPERGAMMA,
    "special.gamma_functions",
    "uppergamma",
    opt("argindex", Ty::Any, Lit::Int(2)),
    Indices::Except(&[])
);
fn_fdiff!(
    FDIFF_POLYGAMMA,
    "special.gamma_functions",
    "polygamma",
    opt("argindex", Ty::Any, Lit::Int(2)),
    Indices::Except(&[1])
);
fn_fdiff!(
    FDIFF_LOGGAMMA,
    "special.gamma_functions",
    "loggamma",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Except(&[])
);
fn_fdiff!(
    FDIFF_DIGAMMA,
    "special.gamma_functions",
    "digamma",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Ignored
);
fn_fdiff!(
    FDIFF_TRIGAMMA,
    "special.gamma_functions",
    "trigamma",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Ignored
);
fn_fdiff!(
    FDIFF_MULTIGAMMA,
    "special.gamma_functions",
    "multigamma",
    opt("argindex", Ty::Any, Lit::Int(2)),
    Indices::Except(&[1])
);
fn_fdiff!(
    FDIFF_HYPER,
    "special.hyper",
    "hyper",
    opt("argindex", Ty::Any, Lit::Int(3)),
    Indices::Except(&[1, 2])
);
fn_fdiff!(
    FDIFF_MEIJERG,
    "special.hyper",
    "meijerg",
    opt("argindex", Ty::Any, Lit::Int(3)),
    Indices::Except(&[1, 2])
);
fn_fdiff!(
    FDIFF_APPELLF1,
    "special.hyper",
    "appellf1",
    opt("argindex", Ty::Any, Lit::Int(5)),
    Indices::Except(&[])
);
fn_fdiff!(
    FDIFF_MATHIEUS,
    "special.mathieu_functions",
    "mathieus",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Except(&[1, 2])
);
fn_fdiff!(
    FDIFF_MATHIEUC,
    "special.mathieu_functions",
    "mathieuc",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Except(&[1, 2])
);
fn_fdiff!(
    FDIFF_MATHIEUSPRIME,
    "special.mathieu_functions",
    "mathieusprime",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Except(&[1, 2])
);
fn_fdiff!(
    FDIFF_MATHIEUCPRIME,
    "special.mathieu_functions",
    "mathieucprime",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Except(&[1, 2])
);
fn_fdiff!(
    FDIFF_JACOBI,
    "special.polynomials",
    "jacobi",
    opt("argindex", Ty::Any, Lit::Int(4)),
    Indices::Except(&[1])
);
fn_fdiff!(
    FDIFF_GEGENBAUER,
    "special.polynomials",
    "gegenbauer",
    opt("argindex", Ty::Any, Lit::Int(3)),
    Indices::Except(&[1])
);
fn_fdiff!(
    FDIFF_CHEBYSHEVT,
    "special.polynomials",
    "chebyshevt",
    opt("argindex", Ty::Any, Lit::Int(2)),
    Indices::Except(&[1])
);
fn_fdiff!(
    FDIFF_CHEBYSHEVU,
    "special.polynomials",
    "chebyshevu",
    opt("argindex", Ty::Any, Lit::Int(2)),
    Indices::Except(&[1])
);
fn_fdiff!(
    FDIFF_LEGENDRE,
    "special.polynomials",
    "legendre",
    opt("argindex", Ty::Any, Lit::Int(2)),
    Indices::Except(&[1])
);
fn_fdiff!(
    FDIFF_ASSOC_LEGENDRE,
    "special.polynomials",
    "assoc_legendre",
    opt("argindex", Ty::Any, Lit::Int(3)),
    Indices::Except(&[1, 2])
);
fn_fdiff!(
    FDIFF_HERMITE,
    "special.polynomials",
    "hermite",
    opt("argindex", Ty::Any, Lit::Int(2)),
    Indices::Except(&[1])
);
fn_fdiff!(
    FDIFF_HERMITE_PROB,
    "special.polynomials",
    "hermite_prob",
    opt("argindex", Ty::Any, Lit::Int(2)),
    Indices::Except(&[1])
);
fn_fdiff!(
    FDIFF_LAGUERRE,
    "special.polynomials",
    "laguerre",
    opt("argindex", Ty::Any, Lit::Int(2)),
    Indices::Except(&[1])
);
fn_fdiff!(
    FDIFF_ASSOC_LAGUERRE,
    "special.polynomials",
    "assoc_laguerre",
    opt("argindex", Ty::Any, Lit::Int(3)),
    Indices::Except(&[1])
);
fn_fdiff!(
    FDIFF_SINGULARITYFUNCTION,
    "special.singularity_functions",
    "SingularityFunction",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Except(&[2, 3])
);
fn_fdiff!(
    FDIFF_YNM,
    "special.spherical_harmonics",
    "Ynm",
    opt("argindex", Ty::Any, Lit::Int(4)),
    Indices::Except(&[1, 2])
);
fn_fdiff!(
    FDIFF_LERCHPHI,
    "special.zeta_functions",
    "lerchphi",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Except(&[2])
);
fn_fdiff!(
    FDIFF_POLYLOG,
    "special.zeta_functions",
    "polylog",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Except(&[1])
);
fn_fdiff!(
    FDIFF_ZETA,
    "special.zeta_functions",
    "zeta",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Except(&[1])
);
