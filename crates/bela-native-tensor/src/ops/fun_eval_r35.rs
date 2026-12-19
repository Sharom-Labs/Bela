//! Deprecated tensor evaluation warns before resolving the substitution method.
use crate::object::{attr, base};
use crate::op::{Op, Ty, pos, varargs};
use crate::{Args, Ctx, Result, Value};

const MODULE: &str = "sympy.tensor.tensor";
const MESSAGE: &str = "\n        The Tensor.fun_eval() method is deprecated. Use\n        Tensor.substitute_indices() instead.\n        ";
const TARGET: &str = "deprecated-tensor-fun-eval";

pub static EVALUATE: Op = Op::method(
    "TensExpr.fun_eval",
    "sympy.tensor.tensor.TensExpr.fun_eval",
    "TensExpr",
    &[pos("self", Ty::Any), varargs("index_tuples", Ty::Any)],
    Ty::Any,
    evaluate,
)
.borrow_objects();

pub static DEPRECATE: Op = Op::function(
    "_r35_deprecate_fun_eval",
    "sympy_bela._runtime._r35_deprecate_fun_eval",
    &[],
    Ty::Any,
    |c, _| deprecate(c),
);
crate::register_ops! { EVALUATE, DEPRECATE }

fn deprecate(c: &Ctx<'_>) -> Result<Value> {
    if !c.host.exports_containers() {
        c.host.deprecation_warning(MESSAGE, "1.5", TARGET, 4)?;
        return Ok(Value::None);
    }
    let warning = base::global_value(c, MODULE, "sympy_deprecation_warning", Value::None)?;
    let original = base::global_value(c, MODULE, "_native_fun_eval_warning_r35", Value::None)?;
    // Neither shared method nor native helper adds a Python frame. Adjust
    // the retained warning implementation only; replacements see source kwargs.
    let level = if c.host.same_object(&warning, &original) {
        2
    } else {
        4
    };
    c.host.call_kw_preserving(
        &warning,
        vec![Value::str(MESSAGE)],
        vec![
            ("deprecated_since_version".into(), Value::str("1.5")),
            ("active_deprecations_target".into(), Value::str(TARGET)),
            ("stacklevel".into(), Value::int(level)),
        ],
    )?;
    Ok(Value::None)
}

fn evaluate(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    base::call_global(c, MODULE, "deprecate_fun_eval", vec![], vec![], |c, _| {
        deprecate(c)
    })?;
    attr::call(c, &a.value(0), "substitute_indices", a.varargs.clone())
}
