//! Core function helpers. Python class allocation/registration remains adapter
//! work; count normalization and mathematical application are shared kernels.
use super::slim_co2_assumptions::nil;
use crate::op::{Ty, pos};
use crate::{Ctx, Op, Result, Value};
use bela_core::{Error, Expr, Func};

// `_mexpand` is already in the shared operation table; reuse its registration.
crate::register_ops! { FUNC_NAME, COREM, NARGS, AR3_ADAPTER_COREM, }
pub static FUNC_NAME: Op = Op::function(
    "_core_func_name",
    "sympy_bela._runtime.co2.core.function.func_name",
    &[pos("x", Ty::Any)],
    Ty::Any,
    |c, a| {
        let input = a.value(0);
        let function = c
            .host
            .borrow_attr(&input, "func")
            .unwrap_or_else(|_| input.clone());
        let name = match c.host.borrow_attr(&function, "__name__") {
            Ok(name) => c
                .string_value(&name)
                .ok_or_else(|| Error::Type("expected a string".into()))?,
            Err(_) => c.host.type_name(&input),
        };
        Ok(Value::str(leaf_name(&name)))
    },
)
.borrow_objects();
pub static COREM: Op = Op::function(
    "_corem",
    "sympy_bela._runtime.co2.core.expr._corem",
    &[pos("eq", Ty::Any), pos("c", Ty::Any)],
    Ty::Any,
    |c, a| corem(c, &a.value(0), &a.value(1)),
)
.borrow_objects();

#[inline]
pub fn leaf_name(name: &str) -> &str {
    name.rsplit('.').next().unwrap_or_default()
}
#[inline]
pub fn mexpand(expression: &Expr, recursive: bool) -> bela_core::Result<Expr> {
    expression.context().mexpand_api(expression, recursive)
}
/// The dependency-free built-in-function hot path calls this typed entry
/// directly: no table binding, Value allocation or adapter round trip.
#[inline]
pub fn defined_apply(
    core: &bela_core::Context,
    function: Func,
    args: &[Expr],
) -> bela_core::Result<Expr> {
    core.func(function, args)
}
fn add(c: &Ctx<'_>, terms: Vec<Value>) -> Result<Value> {
    if c.host.exports_containers() {
        let class = c
            .host
            .module_value("sympy.core.add", "Add", Value::Builtin("Add"))?;
        return c.host.call_kw_preserving(&class, terms, vec![]);
    }
    let terms = terms
        .iter()
        .map(|v| c.convert(v))
        .collect::<Result<Vec<_>>>()?;
    Ok(Value::Expr(c.core.add(terms)?))
}
fn corem(c: &Ctx<'_>, expression: &Value, coefficient: &Value) -> Result<Value> {
    let class = c
        .host
        .module_value("sympy.core.add", "Add", Value::Class("Add".into()))?;
    let terms = if c.host.instance_of(expression, &class)? {
        let args = c.host.borrow_attr(expression, "args")?;
        super::slim_co2_assumptions::items(c, &args)?
    } else {
        vec![expression.clone()]
    };
    let (mut co, mut non) = (vec![], vec![]);
    for term in terms {
        let value = crate::object::attr::call(c, &term, "coeff", vec![coefficient.clone()])?;
        if c.truthy(&value)? {
            co.push(value);
        } else {
            non.push(term);
        }
    }
    Ok(Value::Tuple(vec![add(c, co)?, add(c, non)?]))
}

/// Shared with the class-creation adapter, without binding a class-time call.
#[inline]
pub fn canonical_counts(mut counts: Vec<usize>) -> Vec<usize> {
    counts.sort_unstable();
    counts.dedup();
    counts
}
pub static NARGS: Op = Op::function("_core_function_nargs", "sympy_bela._runtime.co2.core.function.FunctionClass.nargs", &[pos("nargs", Ty::Any)], Ty::Any, |c, a| {
    use num_traits::ToPrimitive;
    let input = a.value(0);
    if nil(c, &input) { return Ok(Value::None); }
    let sequence = c.host.is_sequence(&input)? && c.string_value(&input).is_none();
    let set = matches!(&input, Value::Set(_) | Value::FrozenSet(_)) || crate::object::set::of(&input).is_some() || c.host.instance_of(&input, &Value::Builtin("set"))? || c.host.instance_of(&input, &Value::Builtin("frozenset"))?;
    let values = if sequence || set {
        super::slim_co2_assumptions::items(c, &input)?
    } else { vec![input.clone()] };
    if sequence && values.is_empty() { return Err(Error::InvalidArgument(format!("Incorrectly specified nargs as {}: if there are no arguments, it should be `nargs = 0`; if there are any number of arguments, it should be `nargs = None`", c.host.to_str(&input)?)).into()); }
    let mut counts = Vec::new();
    for value in values {
        let as_int = c.host.module_value("sympy.utilities.misc", "as_int", Value::Builtin("as_int"))?;
        let integer = c.host.call_object(&as_int, vec![value])?;
        let integer = c.host.index_integer(&integer)?;
        let count = integer.to_big().to_usize().ok_or_else(|| Error::Overflow(if integer.is_negative() { "can't convert negative int to unsigned".into() } else { "Python int too large to convert to C unsigned long".into() }))?;
        counts.push(count);
    }
    Ok(Value::Tuple(canonical_counts(counts).into_iter().map(|n| Value::int_u64(n as u64)).collect()))
}).borrow_objects();

// Legacy adapter metadata; share the registered kernel and protocol flags.
pub static AR3_ADAPTER_COREM: Op = {
    let mut op = Op::function_alias(
        &COREM,
        "_adapter.ar3._corem",
        "sympy_bela._runtime.adapter.ar3._corem",
    )
    .source_documentation(Some(
        "`(Add(*coefficients of c), Add(*other terms))` of the terms of `eq`.",
    ));
    op.bind_policy.diagnostic_name = Some("_corem");
    op
};
