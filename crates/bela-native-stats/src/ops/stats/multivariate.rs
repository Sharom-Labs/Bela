//! Joint/matrix distributions and ensembles share checked engine constructors.
use crate::bind::Args;
use crate::context::readers::list;
use crate::error::Result;
use crate::op::{Lit, Op, Ty, opt, pos, varargs, varkw};
use crate::{Ctx, Value};
use bela_core::Expr;
use bela_core::matrix_data::Matrix;
use bela_stats::StatsClass as C;
use bela_stats::prelude::JointContext as _;
use bela_stats::prelude::NewContext as _;
use bela_stats::prelude::RandomMatrixContext as _;
use bela_stats::prelude::RootContext as _;
#[allow(unused_imports)]
use bela_stats::prelude::*;

// The Python API converts list parameters to ImmutableMatrix before construction.
pub fn parameter(ctx: &Ctx<'_>, value: &Value) -> Result<Expr> {
    if let Value::Shared(object) = value
        && let Some(matrix) = bela_native_matrix_support::storage::matrix(object)?
    {
        return Ok(bela_core::matrix_node::from_matrix(ctx.core, &matrix));
    }
    if matches!(value, Value::Foreign(_))
        && ctx
            .host
            .instance_of(value, &Value::Class("builtins.list".into()))?
    {
        return parameter(ctx, &Value::List(list(ctx, value)?));
    }
    if let Value::List(items) = value {
        let (cols, data) = if matches!(items.first(), Some(Value::List(_) | Value::Tuple(_))) {
            let rows = items
                .iter()
                .map(|r| list(ctx, r))
                .collect::<Result<Vec<_>>>()?;
            let cols = rows.first().map_or(0, Vec::len);
            if rows.iter().any(|r| r.len() != cols) {
                return Err(crate::error::NativeError::Core(
                    bela_core::Error::InvalidArgument("mismatched dimensions".into()),
                ));
            }
            (
                cols,
                rows.into_iter()
                    .flatten()
                    .map(|v| ctx.sympify_expr(&v))
                    .collect::<Result<Vec<_>>>()?,
            )
        } else {
            (
                usize::from(!items.is_empty()),
                items
                    .iter()
                    .map(|v| ctx.sympify_expr(v))
                    .collect::<Result<Vec<_>>>()?,
            )
        };
        return Ok(bela_core::matrix_node::from_matrix(
            ctx.core,
            &Matrix::new(items.len(), cols, data),
        ));
    }
    ctx.sympify_expr(value)
}
fn construct(ctx: &Ctx<'_>, a: &Args, class: C) -> Result<Value> {
    let mut args = (1..a.op.params.len())
        .filter(|i| a.op.params[*i].kind != crate::op::Kind::VarArgs)
        .map(|i| parameter(ctx, &a.value(i)))
        .collect::<Result<Vec<_>>>()?;
    if matches!(
        a.op.name,
        "MultivariateBeta" | "Multinomial" | "NegativeMultinomial"
    ) {
        let p = match a.varargs.first() {
            Some(Value::List(v)) => Value::List(v.clone()),
            Some(_) => Value::List(a.varargs.clone()),
            None => {
                return Err(crate::error::NativeError::Core(bela_core::Error::Index(
                    "tuple index out of range".into(),
                )));
            }
        };
        args.push(parameter(ctx, &p)?);
    }
    let name = super::symbol_name(ctx, &a.value(0))?;
    Ok(Value::Expr(
        ctx.core.stats_multivariate_rv(&name, class, args)?,
    ))
}
fn ensemble(ctx: &Ctx<'_>, a: &Args, class: C) -> Result<Value> {
    let c = ctx.core;
    let name = super::symbol_name(ctx, &a.value(0))?;
    let dim = ctx.sympify_expr(&a.value(1))?;
    let model = c.stats_new(class, vec![name.clone(), dim.clone()])?;
    let space = c.stats_new(C::RandomMatrixPSpace, vec![name.clone(), model])?;
    Ok(Value::Expr(c.stats_new(
        C::RandomMatrixSymbol,
        vec![name, dim.clone(), dim, space],
    )?))
}
fn finite(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let c = ctx.core;
    let name = super::symbol_name(ctx, &a.value(0))?;
    let (class, args, check) = match a.op.name {
        "Coin" => (
            C::BernoulliDistribution,
            vec![
                if a.given(1).is_none() {
                    c.rational(1, 2)?
                } else {
                    ctx.sympify_expr(&a.value(1))?
                },
                c.symbol("H"),
                c.symbol("T"),
            ],
            true,
        ),
        "DiscreteUniform" => (
            C::DiscreteUniformDistribution,
            list(ctx, &a.value(1))?
                .iter()
                .map(|v| ctx.sympify_expr(v))
                .collect::<Result<Vec<_>>>()?,
            true,
        ),
        "FiniteRV" => (
            C::FiniteDistributionHandmade,
            vec![ctx.sympify_expr(&a.value(1))?],
            match a.varkw.iter().find(|(k, _)| k == "check") {
                Some((_, v)) => ctx.truthy(v)?,
                None => false,
            },
        ),
        _ => unreachable!(),
    };
    Ok(Value::Expr(c.stats_rv(&name, class, args, check)?))
}
fn query(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let x = ctx.sympify_expr(&a.value(0))?;
    let c = ctx.core;
    let result = match a.op.name {
        "marginal_distribution" => {
            let indices = a
                .varargs
                .iter()
                .map(|v| match v {
                    Value::List(v) | Value::Tuple(v) => c
                        .tuple(
                            &v.iter()
                                .map(|i| ctx.sympify_expr(i))
                                .collect::<Result<Vec<_>>>()?,
                        )
                        .map_err(Into::into),
                    _ => ctx.sympify_expr(v),
                })
                .collect::<Result<Vec<_>>>()?;
            c.joint_marginal_distribution(&x, &indices)?
        }
        "joint_eigen_distribution" => c.joint_eigen_distribution(&x)?,
        "JointEigenDistribution" => c.joint_eigen_distribution_explicit(&x)?,
        "level_spacing_distribution" => {
            let space = c.stats_pspace(&x)?;
            let model = space.args().get(1).ok_or_else(|| {
                crate::error::NativeError::Core(bela_core::Error::Attribute(
                    "'NoneType' object has no attribute 'level_spacing_distribution'".into(),
                ))
            })?;
            c.ensemble_level_spacing(model)?
        }
        _ => unreachable!(),
    };
    Ok(Value::Expr(result))
}
macro_rules! constructors {
    ($($id:ident, $name:literal, $home:literal, $class:ident, [$($p:expr),*];)*) => {
        $(pub static $id: Op = Op::function($name,$home,&[$($p),*],Ty::Any,|ctx,a| construct(ctx,a,C::$class));)*
    };
}
macro_rules! ensembles {
    ($($id:ident, $name:literal, $class:ident; )*) => {
        $(pub static $id: Op = Op::function($name,concat!("sympy.stats.random_matrix_models.",$name),&[pos("sym",Ty::Any),pos("dim",Ty::Any)],Ty::Any,|ctx,a| ensemble(ctx,a,C::$class));)*
    };
}
macro_rules! functions {
    ($($id:ident, $name:literal, $home:literal, $kernel:ident, [$($p:expr),*];)*) => {
        $(pub static $id: Op = Op::function($name,$home,&[$($p),*],Ty::Any,$kernel);)*
    };
}

constructors! {
    MULTIVARIATENORMAL, "MultivariateNormal", "sympy.stats.joint_rv_types.MultivariateNormal", MultivariateNormalDistribution, [pos("name", Ty::Any), pos("mu", Ty::Any), pos("sigma", Ty::Any)];
    MULTIVARIATELAPLACE, "MultivariateLaplace", "sympy.stats.joint_rv_types.MultivariateLaplace", MultivariateLaplaceDistribution, [pos("name", Ty::Any), pos("mu", Ty::Any), pos("sigma", Ty::Any)];
    MULTIVARIATET, "MultivariateT", "sympy.stats.joint_rv_types.MultivariateT", MultivariateTDistribution, [pos("syms", Ty::Any), pos("mu", Ty::Any), pos("sigma", Ty::Any), pos("v", Ty::Any)];
    NORMALGAMMA, "NormalGamma", "sympy.stats.joint_rv_types.NormalGamma", NormalGammaDistribution, [pos("sym", Ty::Any), pos("mu", Ty::Any), pos("lamda", Ty::Any), pos("alpha", Ty::Any), pos("beta", Ty::Any)];
    MULTIVARIATEBETA, "MultivariateBeta", "sympy.stats.joint_rv_types.MultivariateBeta", MultivariateBetaDistribution, [pos("syms", Ty::Any), varargs("alpha", Ty::Any)];
    MULTIVARIATEEWENS, "MultivariateEwens", "sympy.stats.joint_rv_types.MultivariateEwens", MultivariateEwensDistribution, [pos("syms", Ty::Any), pos("n", Ty::Any), pos("theta", Ty::Any)];
    GENERALIZEDMULTIVARIATELOGGAMMA, "GeneralizedMultivariateLogGamma", "sympy.stats.joint_rv_types.GeneralizedMultivariateLogGamma", GeneralizedMultivariateLogGammaDistribution, [pos("syms", Ty::Any), pos("delta", Ty::Any), pos("v", Ty::Any), pos("lamda", Ty::Any), pos("mu", Ty::Any)];
    MULTINOMIAL, "Multinomial", "sympy.stats.joint_rv_types.Multinomial", MultinomialDistribution, [pos("syms", Ty::Any), pos("n", Ty::Any), varargs("p", Ty::Any)];
    NEGATIVEMULTINOMIAL, "NegativeMultinomial", "sympy.stats.joint_rv_types.NegativeMultinomial", NegativeMultinomialDistribution, [pos("syms", Ty::Any), pos("k0", Ty::Any), varargs("p", Ty::Any)];
    MATRIXGAMMA, "MatrixGamma", "sympy.stats.matrix_distributions.MatrixGamma", MatrixGammaDistribution, [pos("symbol", Ty::Any), pos("alpha", Ty::Any), pos("beta", Ty::Any), pos("scale_matrix", Ty::Any)];
    WISHART, "Wishart", "sympy.stats.matrix_distributions.Wishart", WishartDistribution, [pos("symbol", Ty::Any), pos("n", Ty::Any), pos("scale_matrix", Ty::Any)];
    MATRIXNORMAL, "MatrixNormal", "sympy.stats.matrix_distributions.MatrixNormal", MatrixNormalDistribution, [pos("symbol", Ty::Any), pos("location_matrix", Ty::Any), pos("scale_matrix_1", Ty::Any), pos("scale_matrix_2", Ty::Any)];
    MATRIXSTUDENTT, "MatrixStudentT", "sympy.stats.matrix_distributions.MatrixStudentT", MatrixStudentTDistribution, [pos("symbol", Ty::Any), pos("nu", Ty::Any), pos("location_matrix", Ty::Any), pos("scale_matrix_1", Ty::Any), pos("scale_matrix_2", Ty::Any)];
}
ensembles! {
    GAUSSIANENSEMBLE, "GaussianEnsemble", GaussianEnsembleModel;
    GAUSSIANUNITARYENSEMBLE, "GaussianUnitaryEnsemble", GaussianUnitaryEnsembleModel;
    GAUSSIANORTHOGONALENSEMBLE, "GaussianOrthogonalEnsemble", GaussianOrthogonalEnsembleModel;
    GAUSSIANSYMPLECTICENSEMBLE, "GaussianSymplecticEnsemble", GaussianSymplecticEnsembleModel;
    CIRCULARENSEMBLE, "CircularEnsemble", CircularEnsembleModel;
    CIRCULARUNITARYENSEMBLE, "CircularUnitaryEnsemble", CircularUnitaryEnsembleModel;
    CIRCULARORTHOGONALENSEMBLE, "CircularOrthogonalEnsemble", CircularOrthogonalEnsembleModel;
    CIRCULARSYMPLECTICENSEMBLE, "CircularSymplecticEnsemble", CircularSymplecticEnsembleModel;
}
functions! {
    MARGINAL_DISTRIBUTION, "marginal_distribution", "sympy.stats.joint_rv_types.marginal_distribution", query, [pos("rv", Ty::Any), varargs("indices", Ty::Any)];
    JOINT_EIGEN_DISTRIBUTION, "joint_eigen_distribution", "sympy.stats.random_matrix_models.joint_eigen_distribution", query, [pos("mat", Ty::Any)];
    JOINTEIGENDISTRIBUTION, "JointEigenDistribution", "sympy.stats.random_matrix_models.JointEigenDistribution", query, [pos("mat", Ty::Any)];
    LEVEL_SPACING_DISTRIBUTION, "level_spacing_distribution", "sympy.stats.random_matrix_models.level_spacing_distribution", query, [pos("mat", Ty::Any)];
    FINITERV, "FiniteRV", "sympy.stats.frv_types.FiniteRV", finite, [pos("name", Ty::Any), pos("density", Ty::Any), varkw("kwargs")];
    DISCRETEUNIFORM, "DiscreteUniform", "sympy.stats.frv_types.DiscreteUniform", finite, [pos("name", Ty::Any), pos("items", Ty::Any)];
    COIN, "Coin", "sympy.stats.frv_types.Coin", finite, [pos("name", Ty::Any), opt("p", Ty::Any, Lit::Name("1/2"))];
}
