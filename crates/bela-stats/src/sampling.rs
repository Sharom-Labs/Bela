//! Sampling (`sympy/stats/sampling`, the `sample` methods of the
//! distributions in `rv.py`, `joint_rv.py` and `matrix_distributions.py`):
//! which call of SciPy, NumPy or PyMC realizes a distribution, and with which
//! parameters. The bindings make the call; the parameters here are the
//! symbolic values SymPy converts (`float(dist.std)`, `float(exp(dist.mean))`,
//! `1/float(dist.rate)`, ...) together with that conversion.
//!
//! Ported from SymPy 1.14 (`sympy/stats/sampling/sample_scipy.py`,
//! `sample_numpy.py`, `sample_pymc.py`), Copyright (c) SymPy Development
//! Team, BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use super::crv_types::spec;
use super::formula::eval_str;
use super::{StatsClass, class_of};
use crate::error::Result;
use crate::expr::Expr;

use StatsClass as C;

/// The conversion SymPy applies to a parameter before handing it over.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SampleConv {
    /// `float(p)`.
    Float,
    /// `1 / float(p)`.
    RecipFloat,
    /// `int(p)`.
    Int,
    /// `matrix2numpy(p).flatten()` (an object array).
    ObjFlat,
    /// `matrix2numpy(p)` (an object array).
    ObjMatrix,
    /// `matrix2numpy(p, float).flatten()`.
    FloatFlat,
    /// `matrix2numpy(p, float)`.
    FloatMatrix,
    /// `list2numpy(p, float).flatten()`.
    FloatList,
    /// `(1, p.shape[0])`.
    RowShape,
    /// `(1, len(p))`.
    LenShape,
    /// `p.shape`.
    MatShape,
}

/// A keyword argument of the call: its name (`""`: positional),
/// conversion and value.
pub type SampleKwarg = (&'static str, SampleConv, Expr);

/// How the size reaches a joint or matrix sampler.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SampleSize {
    /// `size` itself.
    Size,
    /// `prod(size)`.
    Prod,
}

/// How a distribution is realized.
#[derive(Clone, Debug)]
pub enum SamplePlan {
    /// `scipy.stats.<name>.rvs(**kwargs, size=size, random_state=rng)`.
    ScipyRvs {
        name: &'static str,
        kwargs: Vec<SampleKwarg>,
    },
    /// A `scipy.stats.rv_continuous` (`rv_discrete` when `discrete`)
    /// subclass whose `_pdf` (`_pmf`) is `pdf` lambdified in `var`, on
    /// `[float(a), float(b)]`.
    ScipyHandmade {
        discrete: bool,
        pdf: Expr,
        var: Expr,
        a: Expr,
        b: Expr,
    },
    /// `rv_discrete(name='scipy_rv', values=...)` from `dist.dict`.
    ScipyFinite,
    /// `pymc.<name>('X', **kwargs)` in a model, sampled.
    Pymc {
        name: &'static str,
        kwargs: Vec<SampleKwarg>,
    },
    /// `rng.<name>(**kwargs, size=size)`.
    Numpy {
        name: &'static str,
        kwargs: Vec<SampleKwarg>,
    },
    /// `(numpy.random.pareto(a=float(alpha), size=size) + 1) * float(xm)`
    /// (the global generator, as SymPy has it).
    NumpyPareto { alpha: Expr, xm: Expr },
    /// A joint or matrix distribution: the `scipy.stats.<name>.rvs` call
    /// (NumPy generator method, PyMC variable), reshaped to `size + shape`
    /// where the shape is that of the converted `shape_of` argument
    /// (flattened for a joint distribution).
    Multi {
        lib: SampleLib,
        name: &'static str,
        kwargs: Vec<SampleKwarg>,
        size: SampleSize,
        /// Whether `random_state=rng` is passed (SymPy's Wishart doesn't).
        seeded: bool,
        shape_of: Expr,
        flat: bool,
    },
}

/// A sampling library.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SampleLib {
    Scipy,
    Numpy,
    /// PyMC (or PyMC3).
    Pymc,
}

impl SampleLib {
    /// The library of a `library=` name, `None` for an unsupported one.
    pub fn from_name(name: &str) -> Option<SampleLib> {
        match name {
            "scipy" => Some(SampleLib::Scipy),
            "numpy" => Some(SampleLib::Numpy),
            "pymc" | "pymc3" => Some(SampleLib::Pymc),
            _ => None,
        }
    }
}

use SampleLib::{Numpy as N, Pymc as P, Scipy as S};

/// The univariate maps: `(class, library, name, [(keyword, conversion,
/// formula in the parameter names)])`.
type Row = (
    StatsClass,
    SampleLib,
    &'static str,
    &'static [(&'static str, SampleConv, &'static str)],
);

use SampleConv::{Float as F, Int as I, RecipFloat as R};

const SINGLE: &[Row] = &[
    // sample_scipy.py
    (C::ChiSquaredDistribution, S, "chi2", &[("df", F, "k")]),
    (
        C::ExponentialDistribution,
        S,
        "expon",
        &[("scale", R, "rate")],
    ),
    (
        C::GammaDistribution,
        S,
        "gamma",
        &[("a", F, "k"), ("scale", F, "theta")],
    ),
    (
        C::LogNormalDistribution,
        S,
        "lognorm",
        &[("scale", F, "exp(mean)"), ("s", F, "std")],
    ),
    (
        C::NormalDistribution,
        S,
        "norm",
        &[("loc", F, "mean"), ("scale", F, "std")],
    ),
    (
        C::ParetoDistribution,
        S,
        "pareto",
        &[("b", F, "alpha"), ("scale", F, "xm")],
    ),
    (C::StudentTDistribution, S, "t", &[("df", F, "nu")]),
    (
        C::UniformDistribution,
        S,
        "uniform",
        &[("loc", F, "left"), ("scale", F, "right - left")],
    ),
    (
        C::BetaDistribution,
        S,
        "beta",
        &[("a", F, "alpha"), ("b", F, "beta")],
    ),
    (
        C::CauchyDistribution,
        S,
        "cauchy",
        &[("loc", F, "x0"), ("scale", F, "gamma")],
    ),
    (C::GeometricDistribution, S, "geom", &[("p", F, "p")]),
    (C::LogarithmicDistribution, S, "logser", &[("p", F, "p")]),
    (
        C::NegativeBinomialDistribution,
        S,
        "nbinom",
        &[("n", F, "r"), ("p", F, "p")],
    ),
    (C::PoissonDistribution, S, "poisson", &[("mu", F, "lamda")]),
    (
        C::SkellamDistribution,
        S,
        "skellam",
        &[("mu1", F, "mu1"), ("mu2", F, "mu2")],
    ),
    (
        C::YuleSimonDistribution,
        S,
        "yulesimon",
        &[("alpha", F, "rho")],
    ),
    (C::ZetaDistribution, S, "zipf", &[("a", F, "s")]),
    // sample_numpy.py
    (
        C::BetaDistribution,
        N,
        "beta",
        &[("a", F, "alpha"), ("b", F, "beta")],
    ),
    (C::ChiSquaredDistribution, N, "chisquare", &[("df", F, "k")]),
    (
        C::ExponentialDistribution,
        N,
        "exponential",
        &[("scale", R, "rate")],
    ),
    (
        C::FDistributionDistribution,
        N,
        "f",
        &[("dfnum", F, "d1"), ("dfden", F, "d2")],
    ),
    (
        C::GammaDistribution,
        N,
        "gamma",
        &[("shape", F, "k"), ("scale", F, "theta")],
    ),
    (
        C::GumbelDistribution,
        N,
        "gumbel",
        &[("loc", F, "mu"), ("scale", F, "beta")],
    ),
    (
        C::LaplaceDistribution,
        N,
        "laplace",
        &[("loc", F, "mu"), ("scale", F, "b")],
    ),
    (
        C::LogisticDistribution,
        N,
        "logistic",
        &[("loc", F, "mu"), ("scale", F, "s")],
    ),
    (
        C::LogNormalDistribution,
        N,
        "lognormal",
        &[("mean", F, "mean"), ("sigma", F, "std")],
    ),
    (
        C::NormalDistribution,
        N,
        "normal",
        &[("loc", F, "mean"), ("scale", F, "std")],
    ),
    (
        C::RayleighDistribution,
        N,
        "rayleigh",
        &[("scale", F, "sigma")],
    ),
    (
        C::TriangularDistribution,
        N,
        "triangular",
        &[("left", F, "a"), ("mode", F, "b"), ("right", F, "c")],
    ),
    (
        C::UniformDistribution,
        N,
        "uniform",
        &[("low", F, "left"), ("high", F, "right")],
    ),
    (C::GeometricDistribution, N, "geometric", &[("p", F, "p")]),
    (C::PoissonDistribution, N, "poisson", &[("lam", F, "lamda")]),
    (C::ZetaDistribution, N, "zipf", &[("a", F, "s")]),
    (
        C::BinomialDistribution,
        N,
        "binomial",
        &[("n", I, "n"), ("p", F, "p")],
    ),
    (
        C::HypergeometricDistribution,
        N,
        "hypergeometric",
        &[("ngood", I, "N"), ("nbad", I, "m"), ("nsample", I, "n")],
    ),
    // sample_pymc.py
    (
        C::BetaDistribution,
        P,
        "Beta",
        &[("alpha", F, "alpha"), ("beta", F, "beta")],
    ),
    (
        C::CauchyDistribution,
        P,
        "Cauchy",
        &[("alpha", F, "x0"), ("beta", F, "gamma")],
    ),
    (
        C::ChiSquaredDistribution,
        P,
        "ChiSquared",
        &[("nu", F, "k")],
    ),
    (
        C::ExponentialDistribution,
        P,
        "Exponential",
        &[("lam", F, "rate")],
    ),
    (
        C::GammaDistribution,
        P,
        "Gamma",
        &[("alpha", F, "k"), ("beta", R, "theta")],
    ),
    (
        C::LogNormalDistribution,
        P,
        "Lognormal",
        &[("mu", F, "mean"), ("sigma", F, "std")],
    ),
    (
        C::NormalDistribution,
        P,
        "Normal",
        &[("", F, "mean"), ("", F, "std")],
    ),
    (
        C::GaussianInverseDistribution,
        P,
        "Wald",
        &[("mu", F, "mean"), ("lam", F, "shape")],
    ),
    (
        C::ParetoDistribution,
        P,
        "Pareto",
        &[("alpha", F, "alpha"), ("m", F, "xm")],
    ),
    (
        C::UniformDistribution,
        P,
        "Uniform",
        &[("lower", F, "left"), ("upper", F, "right")],
    ),
    (C::GeometricDistribution, P, "Geometric", &[("p", F, "p")]),
    (
        C::NegativeBinomialDistribution,
        P,
        "NegativeBinomial",
        &[("mu", F, "p*r/(1 - p)"), ("alpha", F, "r")],
    ),
    (C::PoissonDistribution, P, "Poisson", &[("mu", F, "lamda")]),
    (C::BernoulliDistribution, P, "Bernoulli", &[("p", F, "p")]),
    (
        C::BinomialDistribution,
        P,
        "Binomial",
        &[("n", I, "n"), ("p", F, "p")],
    ),
];

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SamplingContext {
    /// The call realizing the distribution `d` with `library`, `None`
    /// where SymPy's has none.
    fn sample_plan(&self, d: &Expr, library: SampleLib) -> Result<Option<SamplePlan>>;
}

impl SamplingContext for crate::Context {
    fn sample_plan(&self, d: &Expr, library: SampleLib) -> Result<Option<SamplePlan>> {
        let Some(c) = class_of(d) else {
            return Ok(None);
        };
        if c.is_joint_distribution() || c.is_matrix_distribution() {
            return Ok(self.multi_plan(d, c, library));
        }
        if let Some(&(_, _, name, params)) = SINGLE.iter().find(|r| r.0 == c && r.1 == library) {
            let kwargs = self.sample_kwargs(d, c, params)?;
            return Ok(Some(match library {
                S => SamplePlan::ScipyRvs { name, kwargs },
                N => SamplePlan::Numpy { name, kwargs },
                P => SamplePlan::Pymc { name, kwargs },
            }));
        }
        match library {
            N if c == C::ParetoDistribution => {
                let a = d.args();
                return Ok(Some(SamplePlan::NumpyPareto {
                    alpha: a[1].clone(),
                    xm: a[0].clone(),
                }));
            }
            N | P => return Ok(None),
            S => {}
        }
        if c.is_single_finite() {
            return Ok(Some(SamplePlan::ScipyFinite));
        }
        let discrete = c == C::DiscreteDistributionHandmade;
        if !(discrete || c.is_single_continuous()) {
            return Ok(None);
        }
        let z = self.dummy(Some("z"), &[], None)?;
        let pdf = self.dist_pdf(d, &z)?;
        let set = self.dist_set(d)?;
        Ok(Some(SamplePlan::ScipyHandmade {
            discrete,
            pdf,
            var: z,
            a: self.set_inf(&set)?,
            b: self.set_sup(&set)?,
        }))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SamplingContextInternal {
    fn sample_kwargs(
        &self,
        d: &Expr,
        c: StatsClass,
        params: &[(&'static str, SampleConv, &'static str)],
    ) -> Result<Vec<SampleKwarg>>;
    fn multi_plan(&self, d: &Expr, c: StatsClass, lib: SampleLib) -> Option<SamplePlan>;
}

impl SamplingContextInternal for crate::Context {
    fn sample_kwargs(
        &self,
        d: &Expr,
        c: StatsClass,
        params: &[(&'static str, SampleConv, &'static str)],
    ) -> Result<Vec<SampleKwarg>> {
        let s = spec(c).expect("a distribution of the types");
        let env: Vec<(&str, Expr)> = s
            .args
            .iter()
            .copied()
            .zip(d.args().iter().cloned())
            .collect();
        params
            .iter()
            .map(|&(k, conv, f)| Ok((k, conv, eval_str(self, f, &env)?)))
            .collect()
    }
    fn multi_plan(&self, d: &Expr, c: StatsClass, lib: SampleLib) -> Option<SamplePlan> {
        use SampleConv::{
            FloatFlat, FloatList, FloatMatrix, Int, LenShape, MatShape, ObjFlat, ObjMatrix,
            RowShape,
        };
        let a = d.args();
        let arg = |i: usize| a[i].clone();
        let multi =
            |name, kwargs: Vec<SampleKwarg>, size, seeded, shape_of, flat| SamplePlan::Multi {
                lib,
                name,
                kwargs,
                size,
                seeded,
                shape_of,
                flat,
            };
        let joint = |name, kwargs: Vec<SampleKwarg>, shape_of: Expr| {
            let size = if lib == S {
                SampleSize::Size
            } else {
                SampleSize::Prod
            };
            multi(name, kwargs, size, true, shape_of, true)
        };
        let matrix = |name, kwargs: Vec<SampleKwarg>, seeded, shape_of: Expr| {
            multi(name, kwargs, SampleSize::Prod, seeded, shape_of, false)
        };
        Some(match (c, lib) {
            (C::MultivariateNormalDistribution, S) => joint(
                "multivariate_normal",
                vec![("mean", ObjFlat, arg(0)), ("cov", ObjMatrix, arg(1))],
                arg(0),
            ),
            (C::MultivariateNormalDistribution, N) => joint(
                "multivariate_normal",
                vec![("mean", FloatFlat, arg(0)), ("cov", FloatMatrix, arg(1))],
                arg(0),
            ),
            (C::MultivariateNormalDistribution, P) => joint(
                "MvNormal",
                vec![
                    ("mu", FloatFlat, arg(0)),
                    ("cov", FloatMatrix, arg(1)),
                    ("shape", RowShape, arg(0)),
                ],
                arg(0),
            ),
            (C::MultivariateBetaDistribution, S | N) => {
                joint("dirichlet", vec![("alpha", FloatList, arg(0))], arg(0))
            }
            (C::MultivariateBetaDistribution, P) => {
                joint("Dirichlet", vec![("a", FloatList, arg(0))], arg(0))
            }
            (C::MultinomialDistribution, S) => joint(
                "multinomial",
                vec![("n", Int, arg(0)), ("p", FloatList, arg(1))],
                arg(1),
            ),
            (C::MultinomialDistribution, N) => joint(
                "multinomial",
                vec![("n", Int, arg(0)), ("pvals", FloatList, arg(1))],
                arg(1),
            ),
            (C::MultinomialDistribution, P) => joint(
                "Multinomial",
                vec![
                    ("n", Int, arg(0)),
                    ("p", FloatList, arg(1)),
                    ("shape", LenShape, arg(1)),
                ],
                arg(1),
            ),
            (C::WishartDistribution, S) => matrix(
                "wishart",
                vec![("df", Int, arg(0)), ("scale", FloatMatrix, arg(1))],
                false,
                arg(1),
            ),
            (C::WishartDistribution, P) => matrix(
                "WishartBartlett",
                vec![("nu", Int, arg(0)), ("S", FloatMatrix, arg(1))],
                true,
                arg(1),
            ),
            (C::MatrixNormalDistribution, S) => matrix(
                "matrix_normal",
                vec![
                    ("mean", FloatMatrix, arg(0)),
                    ("rowcov", FloatMatrix, arg(1)),
                    ("colcov", FloatMatrix, arg(2)),
                ],
                true,
                arg(0),
            ),
            (C::MatrixNormalDistribution, P) => matrix(
                "MatrixNormal",
                vec![
                    ("mu", FloatMatrix, arg(0)),
                    ("rowcov", FloatMatrix, arg(1)),
                    ("colcov", FloatMatrix, arg(2)),
                    ("shape", MatShape, arg(0)),
                ],
                true,
                arg(0),
            ),
            _ => return None,
        })
    }
}
