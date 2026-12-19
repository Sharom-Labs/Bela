//! The finite distributions of `sympy/stats/frv_types.py` whose mass
//! function is a formula (see [`super::crv_types`]; `pdf` is SymPy's
//! `pmf`, in `x`). Their sets and dicts, and the other distributions, are
//! in [`super::frv`].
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

pub(crate) static FINITE: &[Spec] = &[
    Spec {
        pdf: f(
            "Piecewise((S.One/sides, (x >= 1) & (x <= sides) & Contains(x, S.Integers)), (S.Zero, True))",
        ),
        checks: &[(
            "(is_positive(sides), is_integer(sides))",
            "number of sides must be a positive integer.",
        )],
        ..spec(C::DieDistribution, &["sides"])
    },
    Spec {
        checks: &[("(p >= 0, p <= 1)", "p should be in range [0, 1].")],
        ..spec(C::BernoulliDistribution, &["p", "succ", "fail"])
    },
    Spec {
        pdf: f(
            "Piecewise((binomial(n, x) * p**x * (1 - p)**(n - x), (x >= 0) & (x <= n) & Contains(x, S.Integers)), (S.Zero, True))",
        ),
        checks: &[
            (
                "(is_integer(n), is_nonnegative(n))",
                "'n' must be nonnegative integer.",
            ),
            ("(p <= 1, p >= 0)", "p should be in range [0, 1]."),
        ],
        ..spec(C::BinomialDistribution, &["n", "p", "succ", "fail"])
    },
    Spec {
        pdf: f("binomial(n, x) * beta(x + alpha, n - x + beta) / beta(alpha, beta)"),
        checks: &[
            (
                "(is_integer(n), is_nonnegative(n))",
                "'n' must be nonnegative integer. n = {n}.",
            ),
            (
                "(alpha > 0)",
                "'alpha' must be: alpha > 0 . alpha = {alpha}",
            ),
            ("(beta > 0)", "'beta' must be: beta > 0 . beta = {beta}"),
        ],
        ..spec(C::BetaBinomialDistribution, &["n", "alpha", "beta"])
    },
    // `check(n, N, m)` is called with the arguments `(N, m, n)`.
    Spec {
        pdf: f("binomial(m, x) * binomial(N - m, n - x)/binomial(N, n)"),
        checks: &[
            (
                "(is_integer(m), is_nonnegative(m))",
                "'N' must be nonnegative integer. N = {m}.",
            ),
            (
                "(is_integer(N), is_nonnegative(N))",
                "'n' must be nonnegative integer. n = {N}.",
            ),
            (
                "(is_integer(n), is_nonnegative(n))",
                "'m' must be nonnegative integer. m = {n}.",
            ),
        ],
        ..spec(C::HypergeometricDistribution, &["N", "m", "n"])
    },
    Spec {
        pdf: f(
            "Piecewise((1/k, Eq(x, 1) & is_integer(x)), (1/(x*(x - 1)), (x >= 1) & (x <= k) & is_integer(x)), (S.Zero, True))",
        ),
        checks: &[(
            "pyand(is_integer(k), is_positive(k))",
            "'k' must be a positive integer.",
        )],
        ..spec(C::IdealSolitonDistribution, &["k"])
    },
    Spec {
        checks: &[
            (
                "pyand(is_integer(k), is_positive(k))",
                "'k' must be a positive integer",
            ),
            (
                "pyand(delta > 0, delta <= 1)",
                "'delta' must be a real number in the interval (0,1)",
            ),
            ("is_positive(c)", "'c' must be a positive real number."),
        ],
        ..spec(C::RobustSolitonDistribution, &["k", "delta", "c"])
    },
];
