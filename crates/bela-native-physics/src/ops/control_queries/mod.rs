//! Control queries over the existing engine nodes. No runtime mathematical dispatch.
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use bela_core::{Error, Expr, Number};
use bela_matrix::prelude::ReduceContext as _;
#[allow(unused_imports)]
use bela_matrix::prelude::*;
#[allow(unused_imports)]
use bela_native_matrix_support::MatrixHost as _;
use bela_physics::control::ControlClass;
use bela_physics::control::Root;
#[allow(unused_imports)]
use bela_physics::prelude::*;

fn expr_arg(ctx: &Ctx<'_>, v: &Value) -> Result<Expr> {
    match v {
        Value::List(xs) | Value::Tuple(xs) => Ok(ctx.core.tuple(
            &xs.iter()
                .map(|v| expr_arg(ctx, v))
                .collect::<Result<Vec<_>>>()?,
        )?),
        _ => ctx.sympify_expr(v),
    }
}

/// Fixture constructor for genuine Control nodes, not textual undefined heads.
pub static NEW: Op = Op::function(
    "_control_new",
    "sympy_bela._runtime._control_new",
    &[pos("kind", Ty::Str), pos("args", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let name = ctx.string(&a.value(0), "kind")?;
        let class = ControlClass::from_name(&name)
            .ok_or_else(|| Error::Type(format!("unknown control class {name}")))?;
        let args = crate::context::readers::list(ctx, &a.value(1))?
            .iter()
            .map(|v| expr_arg(ctx, v))
            .collect::<Result<Vec<_>>>()?;
        let node = ctx.core.control_new(class, args)?;
        if matches!(
            class,
            ControlClass::StateSpace | ControlClass::TransferFunctionMatrix
        ) {
            super::control_state7::own(ctx, node)
        } else {
            Ok(Value::Expr(node))
        }
    },
);

fn roots(xs: Vec<Root>) -> Value {
    Value::List(
        xs.into_iter()
            .map(|(e, literal)| {
                if literal && let Some(Number::Integer(i)) = e.as_number() {
                    Value::Int(i.clone())
                } else {
                    Value::Expr(e)
                }
            })
            .collect(),
    )
}
fn tf_query(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.basic(ctx, 0)?;
    Ok(match a.op.name.rsplit('.').next().unwrap() {
        "to_expr" => Value::Expr(ctx.core.control_to_expr(&e)?),
        "dc_gain" => Value::Expr(ctx.core.control_tf_dc_gain(&e)?),
        "poles" => roots(ctx.core.control_tf_poles(&e)?),
        "zeros" => roots(ctx.core.control_tf_zeros(&e)?),
        "eval_frequency" => Value::Expr(
            ctx.core
                .control_tf_eval_frequency(&e, &ctx.sympify_expr(&a.value(1))?)?,
        ),
        "is_stable" => ctx
            .core
            .control_tf_is_stable(&e)?
            .map_or(Value::None, Value::Bool),
        _ => unreachable!(),
    })
}
fn tfm_roots(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::List(
        ctx.core
            .control_tfm_elem_roots(&a.basic(ctx, 0)?, a.op.name.ends_with("zeros"))?
            .into_iter()
            .map(|row| Value::List(row.into_iter().map(roots).collect()))
            .collect(),
    ))
}

/// Runtime fields remain live. C's native node owns the same four fields.
fn field(ctx: &Ctx<'_>, this: &Value, index: usize) -> Result<Value> {
    ctx.host.get_attr(this, ["_A", "_B", "_C", "_D"][index])
}
fn num_states(ctx: &Ctx<'_>, this: &Value) -> Result<Value> {
    ctx.host.get_attr(this, "num_states")
}
fn kalman(ctx: &Ctx<'_>, this: &Value, observable: bool) -> Result<Value> {
    use num_traits::ToPrimitive;
    let count = if observable {
        num_states(ctx, this)?
    } else {
        Value::int(ctx.host.matrix(&field(ctx, this, 0)?)?.rows as i64)
    };
    // Python's range reads the index protocol, not scalar sympification.
    let n = ctx.host.index_integer(&count)?;
    let n = if n.to_big() < 0.into() {
        0
    } else {
        n.to_big()
            .to_usize()
            .ok_or_else(|| Error::Overflow("Python int too large to convert to C ssize_t".into()))?
    };
    let seed = field(ctx, this, if observable { 2 } else { 1 })?;
    if n <= 1 {
        return Ok(seed);
    }
    let a_value = field(ctx, this, 0)?;
    let a = ctx.host.matrix(&a_value)?;
    let m = ctx
        .core
        .control_kalman_matrix_of(&a, &ctx.host.matrix(&seed)?, observable, n)?;
    ctx.host.matrix_like(ctx.core, &seed, m)
}
fn ss_query(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let name = a.op.name.rsplit('.').next().unwrap();
    let observable = name.contains("observab");
    let matrix_method = if observable {
        "observability_matrix"
    } else {
        "controllability_matrix"
    };
    if name == matrix_method {
        return kalman(ctx, &this, observable);
    }
    let matrix = if ctx.host.overrides(&this, matrix_method) {
        ctx.host.call_method(&this, matrix_method, vec![], vec![])?
    } else {
        kalman(ctx, &this, observable)?
    };
    if name.starts_with("is_") {
        let rank = if ctx.host.overrides(&matrix, "rank") {
            ctx.host.call_method(&matrix, "rank", vec![], vec![])?
        } else {
            Value::int(ctx.core.matrix_rank(&ctx.host.matrix(&matrix)?)? as i64)
        };
        return Ok(Value::Bool(ctx.host.eq(&rank, &num_states(ctx, &this)?)?));
    }
    if ctx.host.overrides(&matrix, "columnspace") {
        return ctx.host.call_method(&matrix, "columnspace", vec![], vec![]);
    }
    Ok(Value::List(
        ctx.core
            .matrix_columnspace(&ctx.host.matrix(&matrix)?)?
            .into_iter()
            .map(|m| ctx.host.matrix_like(ctx.core, &matrix, m))
            .collect::<Result<_>>()?,
    ))
}

macro_rules! methods {
    ($($id:ident, $owner:literal, $name:literal, $kernel:ident $(, $borrow:ident)?;)+) => {$ (
        pub static $id: Op = Op::method(
            concat!($owner, ".", $name), concat!("sympy.physics.control.lti.", $owner, ".", $name),
            $owner, &[pos("self", Ty::Any)], Ty::Any, $kernel)$(.$borrow())?;
    )+};
}
methods! {
    TF_TO_EXPR, "TransferFunction", "to_expr", tf_query;
    TF_DC_GAIN, "TransferFunction", "dc_gain", tf_query;
    TF_POLES, "TransferFunction", "poles", tf_query;
    TF_ZEROS, "TransferFunction", "zeros", tf_query;
    TF_IS_STABLE, "TransferFunction", "is_stable", tf_query;
    TFM_ELEM_POLES, "TransferFunctionMatrix", "elem_poles", tfm_roots;
    TFM_ELEM_ZEROS, "TransferFunctionMatrix", "elem_zeros", tfm_roots;
    SS_CONTROLLABILITY_MATRIX, "StateSpace", "controllability_matrix", ss_query, borrow_objects;
    SS_CONTROLLABLE_SUBSPACE, "StateSpace", "controllable_subspace", ss_query, borrow_objects;
    SS_IS_CONTROLLABLE, "StateSpace", "is_controllable", ss_query, borrow_objects;
    SS_OBSERVABILITY_MATRIX, "StateSpace", "observability_matrix", ss_query, borrow_objects;
    SS_OBSERVABLE_SUBSPACE, "StateSpace", "observable_subspace", ss_query, borrow_objects;
    SS_IS_OBSERVABLE, "StateSpace", "is_observable", ss_query, borrow_objects;
}
pub static TF_EVAL_FREQUENCY: Op = Op::method(
    "TransferFunction.eval_frequency",
    "sympy.physics.control.lti.TransferFunction.eval_frequency",
    "TransferFunction",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    tf_query,
);

fn margin(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let system = a.basic(ctx, 0).map_err(|_| {
        Error::InvalidArgument("Margins are only applicable for SISO LTI systems.".into())
    })?;
    Ok(Value::Expr(ctx.core.control_margin(&system, false)?))
}
fn plot_expr(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let w = ctx
        .core
        .dummy(Some("w"), &[(bela_core::assume::Fact::Real, true)], None)?;
    let (x, y) =
        ctx.core
            .control_plot_expr(&a.basic(ctx, 0)?, a.op.name == "nichols_plot_expr", &w)?;
    Ok(Value::Tuple(vec![
        Value::Expr(x),
        Value::Expr(y),
        Value::Expr(w),
    ]))
}
macro_rules! functions {
    ($($id:ident, $module:literal, $name:literal, $kernel:ident;)+) => {$ (
        pub static $id: Op = Op::function(
            $name, concat!("sympy.physics.control.", $module, ".", $name),
            &[pos("system", Ty::Any)], Ty::Any, $kernel);
    )+};
}
functions! {
    GAIN_MARGIN, "lti", "gain_margin", margin;
    NYQUIST_PLOT_EXPR, "control_plots", "nyquist_plot_expr", plot_expr;
    NICHOLS_PLOT_EXPR, "control_plots", "nichols_plot_expr", plot_expr;
}
