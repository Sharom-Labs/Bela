//! Distribution constructors share the engine's checked stats_rv kernel.
#[allow(unused_imports)]
use bela_stats::prelude::*;

use crate::bind::Args;
use crate::error::Result;
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Ctx, Value};
use bela_stats::StatsClass;

fn construct(ctx: &Ctx<'_>, a: &Args, class: StatsClass) -> Result<Value> {
    let mut parameters = (1..a.op.params.len())
        .map(|i| ctx.sympify_expr(&a.value(i)))
        .collect::<Result<Vec<_>>>()?;
    if a.op.name == "Erlang" {
        parameters[1] = ctx.core.div(&ctx.core.one(), &parameters[1])?;
    }
    let name = super::rv_symbol_name(ctx, &a.value(0), class, &parameters, true)?;
    Ok(Value::Expr(
        ctx.core.stats_rv(&name, class, parameters, true)?,
    ))
}

macro_rules! constructors {
    ($($id:ident, $name:literal, $home:literal, $class:ident, [$($parameter:expr),*];)*) => {
        $(pub static $id: Op = Op::function($name, $home, &[$($parameter),*], Ty::Any,
            |ctx, a| construct(ctx, a, StatsClass::$class));)*
    };
}

constructors! {
    ARCSIN, "Arcsin", "sympy.stats.crv_types.Arcsin", ArcsinDistribution, [pos("name", Ty::Any), opt("a", Ty::Any, Lit::Int(0)), opt("b", Ty::Any, Lit::Int(1))];
    BENINI, "Benini", "sympy.stats.crv_types.Benini", BeniniDistribution, [pos("name", Ty::Any), pos("alpha", Ty::Any), pos("beta", Ty::Any), pos("sigma", Ty::Any)];
    BETA, "Beta", "sympy.stats.crv_types.Beta", BetaDistribution, [pos("name", Ty::Any), pos("alpha", Ty::Any), pos("beta", Ty::Any)];
    BETANONCENTRAL, "BetaNoncentral", "sympy.stats.crv_types.BetaNoncentral", BetaNoncentralDistribution, [pos("name", Ty::Any), pos("alpha", Ty::Any), pos("beta", Ty::Any), pos("lamda", Ty::Any)];
    BETAPRIME, "BetaPrime", "sympy.stats.crv_types.BetaPrime", BetaPrimeDistribution, [pos("name", Ty::Any), pos("alpha", Ty::Any), pos("beta", Ty::Any)];
    BOUNDEDPARETO, "BoundedPareto", "sympy.stats.crv_types.BoundedPareto", BoundedParetoDistribution, [pos("name", Ty::Any), pos("alpha", Ty::Any), pos("left", Ty::Any), pos("right", Ty::Any)];
    CAUCHY, "Cauchy", "sympy.stats.crv_types.Cauchy", CauchyDistribution, [pos("name", Ty::Any), pos("x0", Ty::Any), pos("gamma", Ty::Any)];
    CHI, "Chi", "sympy.stats.crv_types.Chi", ChiDistribution, [pos("name", Ty::Any), pos("k", Ty::Any)];
    CHINONCENTRAL, "ChiNoncentral", "sympy.stats.crv_types.ChiNoncentral", ChiNoncentralDistribution, [pos("name", Ty::Any), pos("k", Ty::Any), pos("l", Ty::Any)];
    CHISQUARED, "ChiSquared", "sympy.stats.crv_types.ChiSquared", ChiSquaredDistribution, [pos("name", Ty::Any), pos("k", Ty::Any)];
    DAGUM, "Dagum", "sympy.stats.crv_types.Dagum", DagumDistribution, [pos("name", Ty::Any), pos("p", Ty::Any), pos("a", Ty::Any), pos("b", Ty::Any)];
    DAVIS, "Davis", "sympy.stats.crv_types.Davis", DavisDistribution, [pos("name", Ty::Any), pos("b", Ty::Any), pos("n", Ty::Any), pos("mu", Ty::Any)];
    ERLANG, "Erlang", "sympy.stats.crv_types.Erlang", GammaDistribution, [pos("name", Ty::Any), pos("k", Ty::Any), pos("l", Ty::Any)];
    EXGAUSSIAN, "ExGaussian", "sympy.stats.crv_types.ExGaussian", ExGaussianDistribution, [pos("name", Ty::Any), pos("mean", Ty::Any), pos("std", Ty::Any), pos("rate", Ty::Any)];
    EXPONENTIAL, "Exponential", "sympy.stats.crv_types.Exponential", ExponentialDistribution, [pos("name", Ty::Any), pos("rate", Ty::Any)];
    EXPONENTIALPOWER, "ExponentialPower", "sympy.stats.crv_types.ExponentialPower", ExponentialPowerDistribution, [pos("name", Ty::Any), pos("mu", Ty::Any), pos("alpha", Ty::Any), pos("beta", Ty::Any)];
    FDISTRIBUTION, "FDistribution", "sympy.stats.crv_types.FDistribution", FDistributionDistribution, [pos("name", Ty::Any), pos("d1", Ty::Any), pos("d2", Ty::Any)];
    FISHERZ, "FisherZ", "sympy.stats.crv_types.FisherZ", FisherZDistribution, [pos("name", Ty::Any), pos("d1", Ty::Any), pos("d2", Ty::Any)];
    FRECHET, "Frechet", "sympy.stats.crv_types.Frechet", FrechetDistribution, [pos("name", Ty::Any), pos("a", Ty::Any), opt("s", Ty::Any, Lit::Int(1)), opt("m", Ty::Any, Lit::Int(0))];
    GAMMA, "Gamma", "sympy.stats.crv_types.Gamma", GammaDistribution, [pos("name", Ty::Any), pos("k", Ty::Any), pos("theta", Ty::Any)];
    GAMMAINVERSE, "GammaInverse", "sympy.stats.crv_types.GammaInverse", GammaInverseDistribution, [pos("name", Ty::Any), pos("a", Ty::Any), pos("b", Ty::Any)];
    GUMBEL, "Gumbel", "sympy.stats.crv_types.Gumbel", GumbelDistribution, [pos("name", Ty::Any), pos("beta", Ty::Any), pos("mu", Ty::Any), opt("minimum", Ty::Any, Lit::Bool(false))];
    GOMPERTZ, "Gompertz", "sympy.stats.crv_types.Gompertz", GompertzDistribution, [pos("name", Ty::Any), pos("b", Ty::Any), pos("eta", Ty::Any)];
    KUMARASWAMY, "Kumaraswamy", "sympy.stats.crv_types.Kumaraswamy", KumaraswamyDistribution, [pos("name", Ty::Any), pos("a", Ty::Any), pos("b", Ty::Any)];
    LEVY, "Levy", "sympy.stats.crv_types.Levy", LevyDistribution, [pos("name", Ty::Any), pos("mu", Ty::Any), pos("c", Ty::Any)];
    LOGCAUCHY, "LogCauchy", "sympy.stats.crv_types.LogCauchy", LogCauchyDistribution, [pos("name", Ty::Any), pos("mu", Ty::Any), pos("sigma", Ty::Any)];
    LOGISTIC, "Logistic", "sympy.stats.crv_types.Logistic", LogisticDistribution, [pos("name", Ty::Any), pos("mu", Ty::Any), pos("s", Ty::Any)];
    LOGLOGISTIC, "LogLogistic", "sympy.stats.crv_types.LogLogistic", LogLogisticDistribution, [pos("name", Ty::Any), pos("alpha", Ty::Any), pos("beta", Ty::Any)];
    LOGITNORMAL, "LogitNormal", "sympy.stats.crv_types.LogitNormal", LogitNormalDistribution, [pos("name", Ty::Any), pos("mu", Ty::Any), pos("s", Ty::Any)];
    LOGNORMAL, "LogNormal", "sympy.stats.crv_types.LogNormal", LogNormalDistribution, [pos("name", Ty::Any), pos("mean", Ty::Any), pos("std", Ty::Any)];
    LOMAX, "Lomax", "sympy.stats.crv_types.Lomax", LomaxDistribution, [pos("name", Ty::Any), pos("alpha", Ty::Any), pos("lamda", Ty::Any)];
    MAXWELL, "Maxwell", "sympy.stats.crv_types.Maxwell", MaxwellDistribution, [pos("name", Ty::Any), pos("a", Ty::Any)];
    MOYAL, "Moyal", "sympy.stats.crv_types.Moyal", MoyalDistribution, [pos("name", Ty::Any), pos("mu", Ty::Any), pos("sigma", Ty::Any)];
    NAKAGAMI, "Nakagami", "sympy.stats.crv_types.Nakagami", NakagamiDistribution, [pos("name", Ty::Any), pos("mu", Ty::Any), pos("omega", Ty::Any)];
    GAUSSIANINVERSE, "GaussianInverse", "sympy.stats.crv_types.GaussianInverse", GaussianInverseDistribution, [pos("name", Ty::Any), pos("mean", Ty::Any), pos("shape", Ty::Any)];
    PARETO, "Pareto", "sympy.stats.crv_types.Pareto", ParetoDistribution, [pos("name", Ty::Any), pos("xm", Ty::Any), pos("alpha", Ty::Any)];
    POWERFUNCTION, "PowerFunction", "sympy.stats.crv_types.PowerFunction", PowerFunctionDistribution, [pos("name", Ty::Any), pos("alpha", Ty::Any), pos("a", Ty::Any), pos("b", Ty::Any)];
    QUADRATICU, "QuadraticU", "sympy.stats.crv_types.QuadraticU", QuadraticUDistribution, [pos("name", Ty::Any), pos("a", Ty::Any), pos("b", Ty::Any)];
    RAISEDCOSINE, "RaisedCosine", "sympy.stats.crv_types.RaisedCosine", RaisedCosineDistribution, [pos("name", Ty::Any), pos("mu", Ty::Any), pos("s", Ty::Any)];
    RAYLEIGH, "Rayleigh", "sympy.stats.crv_types.Rayleigh", RayleighDistribution, [pos("name", Ty::Any), pos("sigma", Ty::Any)];
    RECIPROCAL, "Reciprocal", "sympy.stats.crv_types.Reciprocal", ReciprocalDistribution, [pos("name", Ty::Any), pos("a", Ty::Any), pos("b", Ty::Any)];
    SHIFTEDGOMPERTZ, "ShiftedGompertz", "sympy.stats.crv_types.ShiftedGompertz", ShiftedGompertzDistribution, [pos("name", Ty::Any), pos("b", Ty::Any), pos("eta", Ty::Any)];
    STUDENTT, "StudentT", "sympy.stats.crv_types.StudentT", StudentTDistribution, [pos("name", Ty::Any), pos("nu", Ty::Any)];
    TRAPEZOIDAL, "Trapezoidal", "sympy.stats.crv_types.Trapezoidal", TrapezoidalDistribution, [pos("name", Ty::Any), pos("a", Ty::Any), pos("b", Ty::Any), pos("c", Ty::Any), pos("d", Ty::Any)];
    TRIANGULAR, "Triangular", "sympy.stats.crv_types.Triangular", TriangularDistribution, [pos("name", Ty::Any), pos("a", Ty::Any), pos("b", Ty::Any), pos("c", Ty::Any)];
    UNIFORM, "Uniform", "sympy.stats.crv_types.Uniform", UniformDistribution, [pos("name", Ty::Any), pos("left", Ty::Any), pos("right", Ty::Any)];
    UNIFORMSUM, "UniformSum", "sympy.stats.crv_types.UniformSum", UniformSumDistribution, [pos("name", Ty::Any), pos("n", Ty::Any)];
    VONMISES, "VonMises", "sympy.stats.crv_types.VonMises", VonMisesDistribution, [pos("name", Ty::Any), pos("mu", Ty::Any), pos("k", Ty::Any)];
    WEIBULL, "Weibull", "sympy.stats.crv_types.Weibull", WeibullDistribution, [pos("name", Ty::Any), pos("alpha", Ty::Any), pos("beta", Ty::Any)];
    WIGNERSEMICIRCLE, "WignerSemicircle", "sympy.stats.crv_types.WignerSemicircle", WignerSemicircleDistribution, [pos("name", Ty::Any), pos("R", Ty::Any)];
    FLORYSCHULZ, "FlorySchulz", "sympy.stats.drv_types.FlorySchulz", FlorySchulzDistribution, [pos("name", Ty::Any), pos("a", Ty::Any)];
    GEOMETRIC, "Geometric", "sympy.stats.drv_types.Geometric", GeometricDistribution, [pos("name", Ty::Any), pos("p", Ty::Any)];
    HERMITE, "Hermite", "sympy.stats.drv_types.Hermite", HermiteDistribution, [pos("name", Ty::Any), pos("a1", Ty::Any), pos("a2", Ty::Any)];
    LOGARITHMIC, "Logarithmic", "sympy.stats.drv_types.Logarithmic", LogarithmicDistribution, [pos("name", Ty::Any), pos("p", Ty::Any)];
    NEGATIVEBINOMIAL, "NegativeBinomial", "sympy.stats.drv_types.NegativeBinomial", NegativeBinomialDistribution, [pos("name", Ty::Any), pos("r", Ty::Any), pos("p", Ty::Any)];
    POISSON, "Poisson", "sympy.stats.drv_types.Poisson", PoissonDistribution, [pos("name", Ty::Any), pos("lamda", Ty::Any)];
    SKELLAM, "Skellam", "sympy.stats.drv_types.Skellam", SkellamDistribution, [pos("name", Ty::Any), pos("mu1", Ty::Any), pos("mu2", Ty::Any)];
    YULESIMON, "YuleSimon", "sympy.stats.drv_types.YuleSimon", YuleSimonDistribution, [pos("name", Ty::Any), pos("rho", Ty::Any)];
    ZETA, "Zeta", "sympy.stats.drv_types.Zeta", ZetaDistribution, [pos("name", Ty::Any), pos("s", Ty::Any)];
    DIE, "Die", "sympy.stats.frv_types.Die", DieDistribution, [pos("name", Ty::Any), opt("sides", Ty::Any, Lit::Int(6))];
    BERNOULLI, "Bernoulli", "sympy.stats.frv_types.Bernoulli", BernoulliDistribution, [pos("name", Ty::Any), pos("p", Ty::Any), opt("succ", Ty::Any, Lit::Int(1)), opt("fail", Ty::Any, Lit::Int(0))];
    BINOMIAL, "Binomial", "sympy.stats.frv_types.Binomial", BinomialDistribution, [pos("name", Ty::Any), pos("n", Ty::Any), pos("p", Ty::Any), opt("succ", Ty::Any, Lit::Int(1)), opt("fail", Ty::Any, Lit::Int(0))];
    BETABINOMIAL, "BetaBinomial", "sympy.stats.frv_types.BetaBinomial", BetaBinomialDistribution, [pos("name", Ty::Any), pos("n", Ty::Any), pos("alpha", Ty::Any), pos("beta", Ty::Any)];
    HYPERGEOMETRIC, "Hypergeometric", "sympy.stats.frv_types.Hypergeometric", HypergeometricDistribution, [pos("name", Ty::Any), pos("N", Ty::Any), pos("m", Ty::Any), pos("n", Ty::Any)];
    RADEMACHER, "Rademacher", "sympy.stats.frv_types.Rademacher", RademacherDistribution, [pos("name", Ty::Any)];
    IDEALSOLITON, "IdealSoliton", "sympy.stats.frv_types.IdealSoliton", IdealSolitonDistribution, [pos("name", Ty::Any), pos("k", Ty::Any)];
    ROBUSTSOLITON, "RobustSoliton", "sympy.stats.frv_types.RobustSoliton", RobustSolitonDistribution, [pos("name", Ty::Any), pos("k", Ty::Any), pos("delta", Ty::Any), pos("c", Ty::Any)];
}
