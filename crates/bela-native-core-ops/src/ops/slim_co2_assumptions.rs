//! Old-assumption queries: preserve source names, raw values and query order.
use crate::object::{attr, iter};
use crate::op::{Lit, Ty, opt, pos};
use crate::{Args, Ctx, Op, Result, Value};
use bela_core::{Error, Node, assume::Fact};

crate::register_ops! { ASSUMPTIONS, COMMON, DEFINED, ADAPTER_ASSUMPTIONS, ADAPTER_COMMON, }
pub static ASSUMPTIONS: Op = Op::function(
    "assumptions",
    "sympy_bela._runtime.co2.core.assumptions.assumptions",
    &[pos("expr", Ty::Any), opt("_check", Ty::Any, Lit::None)],
    Ty::Any,
    |c, a| assumptions(c, &a.value(0), &a.value(1)),
)
.borrow_objects();
pub static COMMON: Op = Op::function(
    "common_assumptions",
    "sympy_bela._runtime.co2.core.assumptions.common_assumptions",
    &[pos("exprs", Ty::Any), opt("check", Ty::Any, Lit::None)],
    Ty::Any,
    common,
)
.borrow_objects();
pub static DEFINED: Op = Op::function(
    "core._assume_defined",
    "sympy_bela._runtime.co2.core.assumptions._assume_defined",
    &[],
    Ty::Any,
    |_, _| {
        Ok(Value::FrozenSet(
            Fact::ALL.iter().map(|f| Value::str(f.name())).collect(),
        ))
    },
);

pub fn items(c: &Ctx<'_>, value: &Value) -> Result<Vec<Value>> {
    crate::with_iter_host(c.host, || iter::items(c, value))
}
fn names(c: &Ctx<'_>, check: &Value) -> Result<Vec<String>> {
    if nil(c, &check) {
        return Ok(Fact::ALL.iter().map(|f| f.name().into()).collect());
    }
    let iterator = iter::of(c, check)?;
    let mut names = Vec::new();
    while let Some(value) = c.host.next_object(&iterator)? {
        names.push(c.string_value(&value).ok_or_else(|| {
            Error::Type(format!(
                "'{}' object cannot be converted to 'str'",
                c.host.type_name(&value)
            ))
        })?);
    }
    Ok(names)
}
fn mapping(c: &Ctx<'_>, value: &Value) -> Result<Vec<(Value, Value)>> {
    match c.items(value)? {
        Some(crate::context::Items::Mapping(values)) => Ok(values),
        _ => Err(Error::Type("expected a dict".into()).into()),
    }
}
fn symbol_assumptions(c: &Ctx<'_>, expression: &Value) -> Result<Value> {
    if let Value::Expr(e) = expression {
        if let Node::Symbol(s) = e.node() {
            let mut fields: Vec<_> = s
                .assumptions()
                .iter()
                .map(|(f, v)| (f.name().to_string(), *v))
                .collect();
            if !s.custom_assumptions().is_empty() {
                fields.extend(
                    s.custom_assumptions()
                        .iter()
                        .map(|(k, v)| (k.to_string(), *v)),
                );
                fields.sort();
            }
            return Ok(Value::Dict(
                fields
                    .into_iter()
                    .map(|(k, v)| (Value::str(&k), Value::Bool(v)))
                    .collect(),
            ));
        }
    }
    attr::get(c, expression, "assumptions0")
}
pub fn assumptions(c: &Ctx<'_>, expression: &Value, check: &Value) -> Result<Value> {
    let expression = c.host.sympify(c.core, expression)?;
    let class =
        c.host
            .module_value("sympy.core.symbol", "Symbol", Value::Class("Symbol".into()))?;
    if c.host.instance_of(&expression, &class)? {
        let values = symbol_assumptions(c, &expression)?;
        if nil(c, &check) {
            return Ok(values);
        }
        // Source constructs a set first: hash failures and consumption precede
        // traversal of assumptions0, and equality uses set membership.
        let keep = crate::object::set::from_iterable(c, crate::object::set::Flavor::Set, check)?;
        let mut result = Vec::new();
        for (key, value) in mapping(c, &values)? {
            if crate::object::set::contains(c, &keep, &key)? {
                result.push((key, value));
            }
        }
        return Ok(Value::Dict(result));
    }
    let mut result = Vec::new();
    for name in names(c, check)? {
        let value = super::assumptions_more7::fact(c, &expression, &name)?;
        if !nil(c, &value) {
            result.push((Value::str(&name), value));
        }
    }
    Ok(Value::Dict(result))
}
fn common(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let names = names(c, &a.value(1))?;
    let expressions = items(c, &a.value(0))?;
    if names.is_empty() || expressions.is_empty() {
        return Ok(Value::Dict(vec![]));
    }
    let check = Value::List(names.iter().map(|n| Value::str(n)).collect());
    let all = expressions
        .iter()
        .map(|e| mapping(c, &assumptions(c, e, &check)?))
        .collect::<Result<Vec<_>>>()?;
    let mut result = Vec::new();
    for name in names {
        let key = Value::str(&name);
        let Some((_, value)) = all[0]
            .iter()
            .find(|(k, _)| c.string_value(k).as_deref() == Some(name.as_str()))
        else {
            continue;
        };
        let mut same = true;
        for fields in &all[1..] {
            match fields
                .iter()
                .find(|(k, _)| c.string_value(k).as_deref() == Some(name.as_str()))
            {
                Some((_, other)) if c.host.eq(other, value)? => {}
                _ => {
                    same = false;
                    break;
                }
            }
        }
        if same {
            result.push((key, value.clone()));
        }
    }
    Ok(Value::Dict(result))
}

/// None as a native value or a retained runtime singleton.
pub fn nil(c: &Ctx<'_>, value: &Value) -> bool {
    value.is_none() || c.host.same_object(value, &Value::None)
}

/// Full runtime arithmetic at the codec edge, existing scalar kernels in C.
pub fn binary(c: &Ctx<'_>, op: &str, a: &Value, b: &Value) -> Result<Value> {
    if c.host.exports_containers()
        && let Some(value) = c.host.binary_operator(op, a, b)?
    {
        return Ok(value);
    }
    match op {
        "+" => crate::raw_ops::binary(c, crate::Arith::Add, a, b),
        "-" => crate::raw_ops::binary(c, crate::Arith::Sub, a, b),
        "*" => crate::raw_ops::binary(c, crate::Arith::Mul, a, b),
        "/" => crate::raw_ops::true_divide(c, a, b),
        "%" => crate::raw_ops::remainder(c, a, b),
        "**" => Ok(Value::Expr(c.core.pow(&c.convert(a)?, &c.convert(b)?)?)),
        _ => Err(bela_core::Error::Unsupported(format!("operator {op}")).into()),
    }
}
pub fn negate(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    if c.host.exports_containers()
        && let Some(result) = c.host.unary_operator("-", value)?
    {
        return Ok(result);
    }
    crate::raw_ops::negate(c, value)
}

// Legacy extension spelling: identical execution; retain its original documentation.
pub static ADAPTER_ASSUMPTIONS: Op = {
    let mut op = Op::function_alias(
        &ASSUMPTIONS,
        "_adapter.assumptions",
        "sympy_bela._runtime.adapter.assumptions",
    )
    .source_documentation(Some("return the T/F assumptions of ``expr``"));
    op.bind_policy.diagnostic_name = Some("assumptions");
    op
};

// Legacy extension spelling: identical execution; retain its original documentation.
pub static ADAPTER_COMMON: Op = {
    let mut op = Op::function_alias(
    &COMMON,
    "_adapter.common_assumptions",
    "sympy_bela._runtime.adapter.common_assumptions",
)
.source_documentation(Some("return those assumptions which have the same True or False\nvalue for all the given expressions.\n\nExamples\n========\n\n>>> from sympy.core import common_assumptions\n>>> from sympy import oo, pi, sqrt\n>>> common_assumptions([-4, 0, sqrt(2), 2, pi, oo])\n{'commutative': True, 'composite': False,\n'extended_real': True, 'imaginary': False, 'odd': False}\n\nBy default, all assumptions are tested; pass an iterable of the\nassumptions to limit those that are reported:\n\n>>> common_assumptions([0, 1, 2], ['positive', 'integer'])\n{'integer': True}\n"));
    op.bind_policy.diagnostic_name = Some("common_assumptions");
    op
};
