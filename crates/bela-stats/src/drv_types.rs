//! The discrete distributions of `sympy/stats/drv_types.py` (see
//! [`super::crv_types`] for the format; the mass function is in `x`).
#[allow(unused_imports)]
use crate::prelude::*;

use super::StatsClass;
use super::crv_types::Spec;
use super::formula::Formula;

use StatsClass as C;

const fn f(s: &'static str) -> Option<Formula> {
    Some(Formula::new(s))
}

const fn spec(class: StatsClass, args: &'static [&'static str]) -> Spec {
    Spec {
        class,
        args,
        defaults: &[],
        set: None,
        pdf: None,
        cdf: None,
        cf: None,
        mgf: None,
        quantile: None,
        checks: &[],
    }
}

pub(crate) static DISCRETE: &[Spec] = &[
    Spec {
        set: f("S.Naturals"),
        pdf: f("(a**2 * x * (1 - a)**(x - 1))"),
        cf: f("a**2*exp(I*t)/((1 + (a - 1)*exp(I*t))**2)"),
        mgf: f("a**2*exp(t)/((1 + (a - 1)*exp(t))**2)"),
        checks: &[("(0 < a, a < 1)", "a must be between 0 and 1")],
        ..spec(C::FlorySchulzDistribution, &["a"])
    },
    Spec {
        set: f("S.Naturals"),
        pdf: f("(1 - p)**(x - 1) * p"),
        cf: f("p * exp(I*t) / (1 - (1 - p)*exp(I*t))"),
        mgf: f("p * exp(t) / (1 - (1 - p) * exp(t))"),
        checks: &[("(0 < p, p <= 1)", "p must be between 0 and 1")],
        ..spec(C::GeometricDistribution, &["p"])
    },
    Spec {
        set: f("S.Naturals0"),
        pdf: f(
            "exp(-(a1 + a2)) * doit(Sum(a1**(x - 2*j) * a2**j/(factorial(x - 2*j) * factorial(j)), (j, 0, floor(x/2))))",
        ),
        mgf: f("exp(a1 * (exp(t) - 1) + a2 * (exp(2*t) - 1))"),
        cf: f("exp(a1 * (exp(I*t) - 1) + a2 * (exp(2*I*t) - 1))"),
        checks: &[
            ("is_nonnegative(a1)", "Parameter a1 must be >= 0."),
            ("is_nonnegative(a2)", "Parameter a2 must be >= 0."),
        ],
        ..spec(C::HermiteDistribution, &["a1", "a2"])
    },
    Spec {
        set: f("S.Naturals"),
        pdf: f("(-1) * p**x / (x * log(1 - p))"),
        cf: f("log(1 - p * exp(I*t)) / log(1 - p)"),
        mgf: f("log(1 - p * exp(t)) / log(1 - p)"),
        checks: &[("(p > 0, p < 1)", "p should be between 0 and 1")],
        ..spec(C::LogarithmicDistribution, &["p"])
    },
    Spec {
        set: f("S.Naturals0"),
        pdf: f("binomial(x + r - 1, x) * (1 - p)**x * p**r"),
        cf: f("(p / (1 - (1 - p) * exp(I*t)))**r"),
        mgf: f("(p / (1 - (1 - p) * exp(t)))**r"),
        checks: &[
            ("r > 0", "r should be positive"),
            ("(p > 0, p < 1)", "p should be between 0 and 1"),
        ],
        ..spec(C::NegativeBinomialDistribution, &["r", "p"])
    },
    Spec {
        set: f("S.Naturals0"),
        pdf: f("lamda**x / factorial(x) * exp(-lamda)"),
        cf: f("exp(lamda * (exp(I*t) - 1))"),
        mgf: f("exp(lamda * (exp(t) - 1))"),
        checks: &[("lamda > 0", "Lambda must be positive")],
        ..spec(C::PoissonDistribution, &["lamda"])
    },
    Spec {
        set: f("S.Integers"),
        pdf: f("exp(-(mu1 + mu2)) * (mu1 / mu2) ** (x / 2) * besseli(x, 2 * sqrt(mu1 * mu2))"),
        cdf: f("!Skellam doesn't have closed form for the CDF."),
        cf: f("exp(-(mu1 + mu2) + mu1 * exp(I * t) + mu2 * exp(-I * t))"),
        mgf: f("exp(-(mu1 + mu2) + mu1 * exp(t) + mu2 * exp(-t))"),
        checks: &[
            ("mu1 >= 0", "Parameter mu1 must be >= 0"),
            ("mu2 >= 0", "Parameter mu2 must be >= 0"),
        ],
        ..spec(C::SkellamDistribution, &["mu1", "mu2"])
    },
    Spec {
        set: f("S.Naturals"),
        pdf: f("rho * beta(x, rho + 1)"),
        cdf: f("Piecewise((1 - floor(x) * beta(floor(x), rho + 1), x >= 1), (0, True))"),
        cf: f("rho * hyper((1, 1), (rho + 2,), exp(I*t)) * exp(I*t) / (rho + 1)"),
        mgf: f("rho * hyper((1, 1), (rho + 2,), exp(t)) * exp(t) / (rho + 1)"),
        checks: &[("rho > 0", "rho should be positive")],
        ..spec(C::YuleSimonDistribution, &["rho"])
    },
    Spec {
        set: f("S.Naturals"),
        pdf: f("1 / (x**s * zeta(s))"),
        cf: f("polylog(s, exp(I*t)) / zeta(s)"),
        mgf: f("polylog(s, exp(t)) / zeta(s)"),
        checks: &[("s > 1", "s should be greater than 1")],
        ..spec(C::ZetaDistribution, &["s"])
    },
];
