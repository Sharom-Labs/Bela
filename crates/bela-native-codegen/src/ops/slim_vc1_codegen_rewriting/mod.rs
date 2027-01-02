//! Portable access to the scalar rewriting callback kernels.
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Ctx, Result, Value};
use bela_codegen::rewriting as rw;
use bela_core::Error;

fn call(c: &Ctx<'_>, name: &str, value: Value, function: &str) -> Result<Value> {
    if matches!(
        name,
        "exp2_query" | "logsumexp_query" | "is_log" | "sqrtm1_query"
    ) {
        return Ok(Value::Bool(c.convert(&value).is_ok_and(
            |expression| match name {
                "exp2_query" => rw::exp2_query(&expression),
                "logsumexp_query" => rw::logsumexp_query(&expression),
                "sqrtm1_query" => rw::sqrtm1_query(c.core, &expression),
                _ => rw::is_log(&expression),
            },
        )));
    }
    let expression = c.convert(&value)?;
    Ok(match name {
        "exp2_value" => Value::Expr(rw::exp2_value(c.core, &expression)?),
        "log2_cost" => Value::int(rw::log2_cost(&expression)),
        "logsumexp_value" => Value::Expr(rw::logsumexp_value(c.core, &expression)?),
        "sqrtm1_value" => Value::Expr(rw::sqrtm1_value(c.core, &expression)?),
        "log1p_value" => Value::Expr(rw::log1p_value(c.core, &expression)?),
        "func_m1_cost" => Value::int(rw::func_minus_one_cost(
            c.core,
            &expression,
            rw::function_named(function)?,
        )),
        "group_add_terms" => {
            let (number, with, other) =
                rw::group_add_terms(c.core, &expression, rw::function_class_named(function)?)?;
            Value::Tuple(vec![
                Value::Expr(number),
                Value::List(with.into_iter().map(Value::Expr).collect()),
                Value::List(other.into_iter().map(Value::Expr).collect()),
            ])
        }
        _ => {
            return Err(
                Error::InvalidArgument(format!("unknown rewriting callback {name}")).into(),
            );
        }
    })
}
pub static CALL: Op = Op::function(
    "_slim_vc1_codegen_rewriting",
    "sympy_bela._runtime._slim_vc1_codegen_rewriting",
    &[
        pos("name", Ty::Str),
        pos("expression", Ty::Any),
        opt("function", Ty::Str, Lit::Str("")),
    ],
    Ty::Any,
    |c, a| {
        call(
            c,
            &c.string(&a.value(0), "name")?,
            a.value(1),
            &c.string(&a.value(2), "function")?,
        )
    },
)
.borrow_objects();
// The typed scalar compatibility names all have the same strict-conversion
// shape. Keep conversion-failure-as-False in the canonical callback policy.
macro_rules! scalar {
    ($id:ident, $name:literal, $which:literal) => {
        pub static $id: Op = Op::function(
            $name,
            concat!("sympy_bela._runtime.", $name),
            &[pos("e", Ty::Any)],
            Ty::Any,
            |c, a| call(c, $which, a.value(0), ""),
        )
        .borrow_objects();
    };
}
scalar!(EXP2_QUERY, "rw_exp2_query", "exp2_query");
scalar!(EXP2_VALUE, "rw_exp2_value", "exp2_value");
scalar!(LOG2_COST, "rw_log2_cost", "log2_cost");
scalar!(LOGSUMEXP_QUERY, "rw_logsumexp_query", "logsumexp_query");
scalar!(LOGSUMEXP_VALUE, "rw_logsumexp_value", "logsumexp_value");
scalar!(IS_LOG, "rw_is_log", "is_log");
scalar!(LOG1P_VALUE, "rw_log1p_value", "log1p_value");
crate::register_ops! { CALL, EXP2_QUERY, EXP2_VALUE, LOG2_COST, LOGSUMEXP_QUERY, LOGSUMEXP_VALUE, IS_LOG, LOG1P_VALUE }
