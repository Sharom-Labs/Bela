//! Gamma-matrix kernels over genuine abstract-index tensor nodes.
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Ctx, MatrixClass, Result, Value};
use bela_core::{Error, Expr};
#[allow(unused_imports)]
use bela_native_matrix_support as matrix_owner;
use bela_physics::hep::Dirac;
use bela_physics::hep::Gamma;
#[allow(unused_imports)]
use bela_physics::prelude::*;
use bela_tensor::tens as tn;
use bela_tensor::tens::index::IndexName;

fn canonical(ctx: &Ctx<'_>) -> Result<(Expr, Expr)> {
    let lorentz = tn::index::index_type(
        ctx.core,
        &ctx.core.symbol("LorentzIndex"),
        Some(ctx.core.symbol("L")),
        Some(ctx.core.integer(4)),
        None,
        ctx.core.one(),
        ctx.core.symbol("metric"),
    )?;
    let gamma = tn::head::head(
        ctx.core,
        &ctx.core.symbol("GammaMatrix"),
        vec![lorentz.clone()],
        None,
        &tn::none_comm(ctx.core),
    )?;
    Ok((gamma, lorentz))
}
fn metadata(ctx: &Ctx<'_>) -> Result<(Expr, Expr)> {
    let (gamma, lorentz) = canonical(ctx)?;
    let gamma = ctx.host.module_value(
        "sympy.physics.hep.gamma_matrices",
        "GammaMatrix",
        Value::Expr(gamma),
    )?;
    let lorentz = ctx.host.module_value(
        "sympy.physics.hep.gamma_matrices",
        "LorentzIndex",
        Value::Expr(lorentz),
    )?;
    Ok((ctx.basic(&gamma)?, ctx.basic(&lorentz)?))
}
fn output(result: Gamma) -> Value {
    match result {
        Gamma::Expr(e) => Value::Expr(e),
        Gamma::Matrix(m) => {
            matrix_owner::values::from_arc(std::sync::Arc::new((m, MatrixClass::MutableDense)))
        }
    }
}
fn compute(ctx: &Ctx<'_>, a: &Args, name: &str) -> Result<Value> {
    let sort = if name == "simplify_gpgp" {
        ctx.truthy(&a.value(1))?
    } else {
        false
    };
    let e = a.basic(ctx, 0).map_err(|_| match name {
        "kahane_simplify" => Error::Assertion(String::new()),
        "simplify_gpgp" => Error::Attribute(format!(
            "'{}' object has no attribute '{}'",
            ctx.host.type_name(&a.value(0)),
            if sort {
                "sorted_components"
            } else {
                "components"
            }
        )),
        _ => Error::InvalidArgument("wrong type".into()),
    })?;
    let (gamma, lorentz) = metadata(ctx)?;
    let d = Dirac {
        gamma: &gamma,
        lorentz: &lorentz,
    };
    Ok(match name {
        "gamma_trace" => Value::Expr(ctx.core.hep_gamma_trace(&e, d)?),
        "simplify_gpgp" => Value::Expr(ctx.core.hep_simplify_gpgp(&e, sort, d)?),
        "kahane_simplify" => output(ctx.core.hep_kahane_simplify(&e, d)?),
        "simplify_gamma_expression" => output(ctx.core.hep_simplify_gamma_expression(&e, d)?),
        _ => unreachable!(),
    })
}
macro_rules! unary {
    ($id:ident,$name:literal,$arg:literal) => {
        pub static $id: Op = Op::function(
            $name,
            concat!("sympy.physics.hep.gamma_matrices.", $name),
            &[pos($arg, Ty::Any)],
            Ty::Any,
            |ctx, a| compute(ctx, a, $name),
        );
    };
}
unary!(GAMMA_TRACE, "gamma_trace", "t");
unary!(KAHANE, "kahane_simplify", "expression");
unary!(SIMPLIFY, "simplify_gamma_expression", "expression");
pub static GPGP: Op = Op::function(
    "simplify_gpgp",
    "sympy.physics.hep.gamma_matrices.simplify_gpgp",
    &[pos("ex", Ty::Any), opt("sort", Ty::Any, Lit::Bool(true))],
    Ty::Any,
    |ctx, a| compute(ctx, a, "simplify_gpgp"),
);
pub static EXTRACT: Op = Op::function(
    "extract_type_tens",
    "sympy.physics.hep.gamma_matrices.extract_type_tens",
    &[pos("expression", Ty::Any), pos("component", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let e = a
            .basic(ctx, 0)
            .map_err(|_| Error::InvalidArgument("wrong type".into()))?;
        let component = a.value(1);
        let converted = ctx.basic(&component).ok();
        let (x, y) = ctx
            .core
            .hep_extract_type_tens_with(&e, |head| -> Result<bool> {
                if let Some(c) = &converted {
                    Ok(head == c)
                } else if matches!(component, Value::Foreign(_)) {
                    ctx.host.eq(&Value::Expr(head.clone()), &component)
                } else {
                    Ok(false)
                }
            })?;
        Ok(Value::Tuple(vec![Value::Expr(x), Value::Expr(y)]))
    },
);

// Typed constructor fixtures: no textual GammaMatrix(...) function stand-ins.
pub static DATA: Op = Op::function(
    "_hep_data",
    "sympy_bela._runtime.hep_data",
    &[pos("name", Ty::Str)],
    Ty::Any,
    |ctx, a| {
        let (g, l) = canonical(ctx)?;
        Ok(Value::Expr(
            match ctx.string(&a.value(0), "name")?.as_str() {
                "GammaMatrix" => g,
                "LorentzIndex" => l,
                _ => return Err(Error::InvalidArgument("unknown HEP datum".into()).into()),
            },
        ))
    },
);
pub static CHAIN: Op = Op::function(
    "_hep_chain",
    "sympy_bela._runtime.hep_chain",
    &[pos("factors", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let (g, l) = canonical(ctx)?;
        let factors = crate::context::readers::list(ctx, &a.value(0))?;
        let mut result = ctx.core.one();
        for factor in factors {
            let fields = crate::context::readers::list(ctx, &factor)?;
            if fields.len() != 2 {
                return Err(Error::Type("expected head and index name".into()).into());
            }
            let name = ctx.string(&fields[0], "head")?;
            let label = ctx.string(&fields[1], "index")?;
            let (up, label) = label
                .strip_prefix('-')
                .map_or((true, label.as_str()), |s| (false, s));
            let index = tn::index::tensor_index(
                ctx.core,
                IndexName::Name(ctx.core.symbol(label)),
                &l,
                up,
                None,
            )?;
            let head = if name == "G" {
                g.clone()
            } else {
                tn::head::head(
                    ctx.core,
                    &ctx.core.symbol(&name),
                    vec![l.clone()],
                    None,
                    &ctx.core.zero(),
                )?
            };
            result = tn::expr::times(ctx.core, &result, &tn::head::call(&head, vec![index])?)?;
        }
        Ok(Value::Expr(result))
    },
);
