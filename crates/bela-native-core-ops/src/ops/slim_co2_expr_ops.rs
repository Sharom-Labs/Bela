//! Expr operator policy, shared by the object table and direct scalar adapters.
use crate::object::{attr, base};
use crate::op::{Ty, pos};
use crate::{Args, Ctx, Op, Result, Value};
use bela_core::{Error, Expr};
crate::register_ops! { COMPARE, BINARY, POW_MOD, TRUNC, FORMAT, }
macro_rules! function {
    ($id:ident, $name:literal, $source:literal, $params:expr, $body:expr) => {
        pub static $id: Op = Op::function($name, $source, $params, Ty::Any, $body).borrow_objects();
    };
}
function!(
    COMPARE,
    "_core_expr_compare",
    "sympy_bela._runtime.co2.core.expr.Expr.__lt__",
    &[
        pos("self", Ty::Any),
        pos("other", Ty::Any),
        pos("op", Ty::Str)
    ],
    |c, a| {
        let Some(other) = operand(c, &a.value(1))? else {
            return Ok(Value::NotImplemented);
        };
        let expression = c.host.native_expression(&a.value(0))?;
        if let Some(e) = expression
            && e.as_number().is_some()
            && let Some(b) = c.host.native_expression(&other)?
            && let Some(result) = number_compare(c.core, &e, &b, &c.string(&a.value(2), "op")?)?
        {
            return Ok(Value::Expr(result));
        }
        compare_value(c, &a.value(0), other, &c.string(&a.value(2), "op")?)
    }
);
function!(
    BINARY,
    "_core_expr_binary",
    "sympy_bela._runtime.co2.core.expr.Expr.__mod__",
    &[
        pos("self", Ty::Any),
        pos("other", Ty::Any),
        pos("op", Ty::Str),
        pos("reflected", Ty::Any)
    ],
    binary
);
function!(
    POW_MOD,
    "_core_expr_pow_mod",
    "sympy_bela._runtime.co2.core.expr.Expr.__pow__",
    &[
        pos("self", Ty::Any),
        pos("other", Ty::Any),
        pos("mod", Ty::Any)
    ],
    pow_mod
);
function!(
    TRUNC,
    "_core_expr_trunc",
    "sympy_bela._runtime.co2.core.expr.Expr.__trunc__",
    &[pos("self", Ty::Any)],
    |c, a| {
        if !flag(c, &a.value(0), "is_number")? {
            return Err(Error::Type("Cannot truncate symbols and expressions".into()).into());
        }
        let integer = construct(c, "sympy.core.numbers", "Integer", vec![a.value(0)])?;
        if !c.host.exports_containers()
            && let Value::Expr(e) = &integer
            && let Some(bela_core::number::Number::Integer(i)) = e.as_number()
        {
            return Ok(Value::Int(i.clone()));
        }
        c.host.call_object(&Value::Builtin("int"), vec![integer])
    }
);
function!(
    FORMAT,
    "_core_expr_format",
    "sympy_bela._runtime.co2.core.expr.Expr.__format__",
    &[pos("self", Ty::Any), pos("format_spec", Ty::Str)],
    format
);
fn construct(c: &Ctx<'_>, module: &str, name: &'static str, args: Vec<Value>) -> Result<Value> {
    if !c.host.exports_containers() {
        if name == "Integer" {
            return Ok(Value::Expr(super::slim_co1_numbers::integer(c, &args[0])?));
        }
        if let Some(function) = bela_core::Func::from_name(name) {
            let values = args
                .iter()
                .map(|v| c.convert(v))
                .collect::<Result<Vec<_>>>()?;
            return Ok(Value::Expr(c.core.func(function, &values)?));
        }
        if matches!(
            name,
            "StrictLessThan" | "LessThan" | "StrictGreaterThan" | "GreaterThan"
        ) {
            let values = args
                .iter()
                .map(|v| c.convert(v))
                .collect::<Result<Vec<_>>>()?;
            return Ok(Value::Expr(super::slim_co2_relational::logic(
                c.core, name, values, true,
            )?));
        }
    }
    let class = c
        .host
        .module_value(module, name, Value::Class(name.into()))?;
    base::construct(c, &class, args, vec![])
}
fn flag(c: &Ctx<'_>, value: &Value, name: &str) -> Result<bool> {
    c.truthy(&attr::get(c, value, name)?)
}
fn operand(c: &Ctx<'_>, value: &Value) -> Result<Option<Value>> {
    let Some(value) = c.host.try_sympify(c.core, value, true)? else {
        return Ok(None);
    };
    let class = c
        .host
        .module_value("sympy.core.expr", "Expr", Value::Class("Expr".into()))?;
    Ok(c.host.instance_of(&value, &class)?.then_some(value))
}
#[inline]
pub fn number_compare(
    core: &bela_core::Context,
    a: &Expr,
    b: &Expr,
    op: &str,
) -> bela_core::Result<Option<Expr>> {
    let Some(order) = core.number_order(a, b) else {
        return Ok(None);
    };
    ordered(core, order, op).map(Some)
}
/// [`number_compare`] with a finite binary float `b` (a host `float`
/// converted as `Float(b)`), without interning the float's node: two
/// numbers compare by value (`number_order`), so the result is the same.
#[inline]
pub fn number_compare_f64(
    core: &bela_core::Context,
    a: &Expr,
    b: f64,
    op: &str,
) -> bela_core::Result<Option<Expr>> {
    let (Some(x), true) = (a.as_number(), b.is_finite()) else {
        return Ok(None);
    };
    // `Float(-0.0)` is `Float(0.0)` (`Context::float`).
    let b = if b == 0.0 { 0.0 } else { b };
    let Some(y) = bela_core::Number::float(b) else {
        return Ok(None);
    };
    ordered(core, x.cmp_value(&y), op).map(Some)
}
fn ordered(
    core: &bela_core::Context,
    order: std::cmp::Ordering,
    op: &str,
) -> bela_core::Result<Expr> {
    let yes = match op {
        "<" => order.is_lt(),
        "<=" => order.is_le(),
        ">" => order.is_gt(),
        ">=" => order.is_ge(),
        _ => return Err(Error::InvalidArgument(format!("unknown comparison {op:?}"))),
    };
    Ok(core.boolean(yes))
}
pub fn compare_value(c: &Ctx<'_>, value: &Value, other: Value, op: &str) -> Result<Value> {
    let name = match op {
        "<" => "StrictLessThan",
        "<=" => "LessThan",
        ">" => "StrictGreaterThan",
        ">=" => "GreaterThan",
        _ => return Err(Error::InvalidArgument(format!("unknown comparison {op:?}")).into()),
    };
    construct(c, "sympy.core.relational", name, vec![value.clone(), other])
}
fn priority(c: &Ctx<'_>, value: &Value) -> Option<f64> {
    attr::get(c, value, "_op_priority")
        .ok()
        .and_then(|v| c.host.float(&v).ok())
}
fn number_value(c: &Ctx<'_>, value: Value) -> Result<Value> {
    if !c
        .host
        .native_expression(&value)?
        .is_some_and(|e| matches!(e.node(), bela_core::Node::Opaque(..)))
    {
        return Ok(value);
    }
    let class = c.host.module_value(
        "sympy.core.numbers",
        "Rational",
        Value::Class("Rational".into()),
    )?;
    if !c.host.instance_of(&value, &class)? {
        return Ok(value);
    }
    let (Ok(p), Ok(q)) = (attr::get(c, &value, "p"), attr::get(c, &value, "q")) else {
        return Ok(value);
    };
    let (Ok(p), Ok(q)) = (c.host.index_integer(&p), c.host.index_integer(&q)) else {
        return Ok(value);
    };
    if q.is_zero() {
        return Ok(value);
    }
    Ok(Value::Expr(c.core.rational(p, q)?))
}
fn binary(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let value = a.value(0);
    let Some(other) = operand(c, &a.value(1))? else {
        return Ok(Value::NotImplemented);
    };
    let op = c.string(&a.value(2), "op")?;
    let reflected = c.host.strict_bool(&a.value(3), "reflected")?;
    if let (Some(theirs), Some(ours)) = (priority(c, &other), priority(c, &value))
        && theirs > ours
    {
        let name = match (op.as_str(), reflected) {
            ("%", false) => "__rmod__",
            ("%", true) => "__mod__",
            ("//", false) => "__rfloordiv__",
            ("//", true) => "__floordiv__",
            ("divmod", false) => "__rdivmod__",
            _ => "__divmod__",
        };
        if let Ok(method) = attr::get(c, &other, name) {
            return c.host.call_object(&method, vec![value]);
        }
    }
    let (left, right) = if reflected {
        (other, value)
    } else {
        (value, other)
    };
    let (left, right) = (number_value(c, left)?, number_value(c, right)?);
    let modulo = || {
        construct(
            c,
            "sympy.core.mod",
            "Mod",
            vec![left.clone(), right.clone()],
        )
    };
    let floor = || {
        construct(
            c,
            "sympy.functions.elementary.integers",
            "floor",
            vec![super::slim_co2_assumptions::binary(c, "/", &left, &right)?],
        )
    };
    match op.as_str() {
        "%" => modulo(),
        "//" => floor(),
        "divmod" => Ok(Value::Tuple(vec![floor()?, modulo()?])),
        _ => Err(Error::InvalidArgument(format!("unknown operator {op:?}")).into()),
    }
}
fn as_int(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    let error = || {
        Error::InvalidArgument(format!(
            "{} is not an integer",
            c.host.to_str(value).unwrap_or_else(|_| "?".into())
        ))
    };
    if matches!(
        c.host.primitive_arithmetic_value(value)?,
        Some(Value::Bool(_))
    ) {
        return Err(error().into());
    }
    if !c.host.exports_containers() {
        if let Value::Int(_) = value {
            return Ok(value.clone());
        }
        if let Value::Expr(e) = value
            && let Some(bela_core::number::Number::Integer(i)) = e.as_number()
        {
            return Ok(Value::Int(i.clone()));
        }
    }
    match c
        .host
        .call_function("operator", "index", vec![value.clone()], vec![])
    {
        Ok(v) => Ok(v),
        Err(e) if c.host.is_type_error(&e) => Err(error().into()),
        Err(e) => Err(e),
    }
}
fn integer_power(c: &Ctx<'_>, b: Value, x: Value, m: Value) -> Result<Value> {
    if c.host.exports_containers() {
        return c
            .host
            .call_function("builtins", "pow", vec![b, x, m], vec![]);
    }
    let (Value::Int(b), Value::Int(x), Value::Int(m)) = (b, x, m) else {
        return Err(Error::Type("expected integers".into()).into());
    };
    match bela_core::number::python_int_power::power(&b.to_big(), &x.to_big(), Some(&m.to_big()))?
    {
        bela_core::number::python_int_power::Output::Integer(i) => Ok(Value::Int(i.into())),
        bela_core::number::python_int_power::Output::Float(f) => Ok(Value::Float(f)),
    }
}
fn pow_mod(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let value = a.value(0);
    let other = a.value(1);
    let modulus = a.value(2);
    let ints = (|| {
        let (b, x, m) = (as_int(c, &value)?, as_int(c, &other)?, as_int(c, &modulus)?);
        let integer = |v| construct(c, "sympy.core.numbers", "Integer", vec![v]);
        if c.truthy(&c.host.rich_compare(">=", &x, &Value::int(0))?)? {
            return integer(integer_power(c, b, x, m)?);
        }
        let neg = super::slim_co2_assumptions::negate(c, &x)?;
        let power = integer_power(c, b, neg, m.clone())?;
        let inverse = c.host.module_value(
            "sympy.core.intfunc",
            "mod_inverse",
            Value::Builtin("mod_inverse"),
        )?;
        let inverse = if c.host.exports_containers() {
            c.host.call_object(&inverse, vec![power, m])?
        } else {
            let op = crate::ops::find("mod_inverse").expect("shared modular inverse");
            op.run(
                c,
                &crate::bind(op, vec![power, m], std::iter::empty::<(&str, Value)>())?,
            )?
        };
        integer(inverse)
    })();
    match ints {
        Err(error) if c.host.is_value_error(&error) => {
            let power = attr::call(c, &value, "__pow__", vec![other])?;
            if c.host.same_object(&power, &Value::NotImplemented) {
                return Ok(power);
            }
            match super::slim_co2_assumptions::binary(c, "%", &power, &modulus) {
                Err(e) if c.host.is_type_error(&e) => Ok(Value::NotImplemented),
                result => result,
            }
        }
        result => result,
    }
}
#[inline]
pub fn fixed_precision(spec: &str) -> Option<usize> {
    let s = spec
        .strip_prefix('+')
        .unwrap_or(spec)
        .trim_start_matches(|c: char| c.is_ascii_digit())
        .strip_prefix('.')?;
    let digits = s.len() - s.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    (digits > 0 && s[digits..].starts_with('f')).then(|| s[..digits].parse().ok())?
}
fn format(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    // Decimal.__format__ and object.__format__ are runtime codecs. Do not
    // substitute Rust/f64 formatting for their rounding or provider hooks.
    if !c.host.exports_containers() {
        return Err(Error::NotImplemented("decimal formatting requires a runtime".into()).into());
    }
    let value = a.value(0);
    let spec = c.string(&a.value(1), "format_spec")?;
    if flag(c, &value, "is_number")?
        && let Some(precision) = fixed_precision(&spec)
    {
        let rounded = attr::call(c, &value, "round", vec![Value::int_u64(precision as u64)])?;
        if flag(c, &rounded, "is_Integer")? {
            let integer = c.host.call_object(&Value::Builtin("int"), vec![rounded])?;
            return c.host.call_function(
                "builtins",
                "format",
                vec![integer, Value::str(&spec)],
                vec![],
            );
        }
        if flag(c, &rounded, "is_Float")? {
            return c.host.call_function(
                "builtins",
                "format",
                vec![rounded, Value::str(&spec)],
                vec![],
            );
        }
    }
    base::call_on_class(
        c,
        base::Base::Named("builtins", "object"),
        "__format__",
        vec![value, Value::str(&spec)],
        vec![],
    )
}
