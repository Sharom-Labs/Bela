//! Callback-aware raw scalar and sequence arithmetic. No default runtime math.
use crate::{Ctx, Result, Value};

/// PRIVATE_FUNCTIONS: canonical engine leaves use their actual shared-table
/// descriptors. General instances retain the object model's numeric slots;
/// hosted values retain the runtime's protocol, never a default frontend body.
fn native_descriptor(
    c: &Ctx<'_>,
    value: &Value,
    name: &str,
    arguments: Vec<Value>,
) -> Result<Option<Value>> {
    if c.host.exports_containers()
        || crate::object::instance::of(value).is_some()
        || matches!(
            value,
            Value::Bool(_)
                | Value::Int(_)
                | Value::Float(_)
                | Value::Expr(_)
                | Value::Str(_)
                | Value::List(_)
                | Value::Tuple(_)
        )
    {
        return Ok(None);
    }
    let Some(method) = numeric_attribute(c, value, name)? else {
        return Ok(None);
    };
    let Some((receiver, operation)) = crate::object::callable::of(&method) else {
        return Ok(None);
    };
    crate::method_dispatch::invoke(c, operation, receiver, arguments).map(Some)
}

/// PRIVATE_FUNCTIONS: declared canonical class methods supplement legacy
/// carrier metadata; their existing source kernels own the arithmetic.
fn numeric_attribute(c: &Ctx<'_>, value: &Value, name: &str) -> Result<Option<Value>> {
    if let Some(method) = crate::object::value::attribute(c, value, name)? {
        return Ok(Some(method));
    }
    Ok(crate::context::native_node_class(value)
        .and_then(|spec| crate::object::class::find_method(spec, name))
        .map(|op| crate::object::callable::bound(value.clone(), op)))
}

/// PRIVATE_FUNCTIONS: canonical nominal MRO, never a coefficient-shape profile.
fn numeric_mro(value: &Value) -> Vec<&'static str> {
    if let Some(spec) = crate::context::native_node_class(value) {
        crate::object::class::mro(spec)
            .map(|spec| spec.name)
            .collect()
    } else {
        crate::object::value::mro(value)
    }
}

/// PRIVATE_FUNCTIONS: native canonical-value numeric dispatch in source slot
/// order, including reflected-subclass priority and NotImplemented. It uses
/// nominal MRO metadata, not value shapes, polynomial snapshots or type names
/// inferred from printed expressions.
fn native_binary(c: &Ctx<'_>, symbol: &str, a: &Value, b: &Value) -> Result<Option<Value>> {
    if c.host.exports_containers()
        || crate::object::instance::of(a).is_some()
        || crate::object::instance::of(b).is_some()
    {
        return Ok(None);
    }
    let (direct, reflected) = match symbol {
        "+" => ("__add__", "__radd__"),
        "-" => ("__sub__", "__rsub__"),
        "*" => ("__mul__", "__rmul__"),
        "**" => ("__pow__", "__rpow__"),
        "/" => ("__truediv__", "__rtruediv__"),
        _ => return Ok(None),
    };
    let left = numeric_mro(a);
    let right = numeric_mro(b);
    let same_type = !left.is_empty() && left.first() == right.first();
    let reflected_operation = |value: &Value| -> Result<Option<&'static crate::op::Op>> {
        Ok(numeric_attribute(c, value, reflected)?
            .as_ref()
            .and_then(crate::object::callable::of)
            .map(|(_, operation)| operation))
    };
    let right_operation = reflected_operation(b)?;
    let left_operation = reflected_operation(a)?;
    let overridden = match (right_operation, left_operation) {
        (Some(right), Some(left)) => !std::ptr::eq(right, left),
        (Some(_), None) => true,
        _ => false,
    };
    let right_first =
        !same_type && overridden && left.first().is_some_and(|class| right.contains(class));
    if right_first
        && let Some(result) = native_descriptor(c, b, reflected, vec![a.clone()])?
        && !matches!(result, Value::NotImplemented)
    {
        return Ok(Some(result));
    }
    if let Some(result) = native_descriptor(c, a, direct, vec![b.clone()])?
        && !matches!(result, Value::NotImplemented)
    {
        return Ok(Some(result));
    }
    if !same_type
        && !right_first
        && let Some(result) = native_descriptor(c, b, reflected, vec![a.clone()])?
        && !matches!(result, Value::NotImplemented)
    {
        return Ok(Some(result));
    }
    Ok(None)
}

pub fn operand(c: &Ctx<'_>, value: &Value, slot: &str) -> Result<Option<Value>> {
    // Sealed builtin values have no overridable runtime numeric slots. A host
    // Basic projection must not turn their intermediate floats into Float.
    if matches!(value, Value::Int(_) | Value::Bool(_) | Value::Float(_)) {
        return Ok(Some(value.clone()));
    }
    // Canonical lists are object operands, not scalar projections. In
    // particular a raw list plus a shared list must run the list protocol,
    // rather than mistaking the retained list owner for a non-list scalar.
    if crate::object::list::of(value).is_some() {
        return Ok(None);
    }
    if let Some(value) = c.host.primitive_arithmetic_value(value)? {
        return Ok(Some(value));
    }
    let (data, class) = if let Some(data) = c.host.numeric_payload(value)? {
        let class = if matches!(data, Value::Float(_)) {
            "builtins.float"
        } else {
            "builtins.int"
        };
        (data, class.to_owned())
    } else if let Some(expr) = c.host.basic_expr(value)? {
        let name = bela_core::order::class_name(&expr);
        let canonical = match name {
            "Symbol" | "Dummy" | "Integer" | "Zero" | "One" | "NegativeOne" | "Rational"
            | "Half" | "Float" | "Add" | "Mul" | "Pow" | "Infinity" | "NegativeInfinity"
            | "ComplexInfinity" | "NaN" | "ImaginaryUnit" | "Pi" | "Exp1" => name,
            _ if c.host.instance_of(value, &Value::Class("Expr".into()))? => "Expr",
            _ => "Basic",
        };
        let canonical = canonical.to_owned();
        (Value::Expr(expr), canonical)
    } else {
        return Ok(None);
    };
    let canonical = Value::Class(class.into());
    Ok(c.host
        .scalar_slot_is_default(value, &canonical, slot)?
        .then_some(data))
}

/// Source object equality with truth conversion. A runtime keeps its exact
/// rich-comparison callback; native owners use the shared object protocols
/// (including mutable container contents), not scalar-only projection.
pub fn equal_objects(c: &Ctx<'_>, a: &Value, b: &Value) -> Result<bool> {
    let result = match c.host.runtime_equal(a, b)? {
        Some(result) => result,
        None => crate::object::compare::rich_equal(c, a, b)?,
    };
    c.host.truthy(&result)
}

pub fn binary(c: &Ctx<'_>, op: crate::Arith, a: &Value, b: &Value) -> Result<Value> {
    let (left, right) = match op {
        crate::Arith::Add => ("__add__", "__radd__"),
        crate::Arith::Sub => ("__sub__", "__rsub__"),
        crate::Arith::Mul => ("__mul__", "__rmul__"),
    };
    if let Some(result) = native_binary(c, op.symbol(), a, b)? {
        return Ok(result);
    }
    let (x, y) = (operand(c, a, left)?, operand(c, b, right)?);
    let (Some(mut x), Some(mut y)) = (x, y) else {
        return c.host.binary_object(op.symbol(), a, b)?.ok_or_else(|| {
            bela_core::Error::Unsupported("runtime raw-value arithmetic".into()).into()
        });
    };
    // Primitive float operations stay builtin floats, rather than becoming
    // symbolic Float nodes between source algorithm steps.
    let primitive = |v: &Value| matches!(v, Value::Int(_) | Value::Bool(_) | Value::Float(_));
    if primitive(&x)
        && primitive(&y)
        && (matches!(x, Value::Float(_)) || matches!(y, Value::Float(_)))
    {
        use bela_core::number::python_float::{self, Operation, Output};
        let number = |v: &Value| -> Result<f64> {
            Ok(match v {
                Value::Float(n) => *n,
                Value::Int(n) => python_float::from_integer(&n.to_big())?,
                Value::Bool(n) => f64::from(u8::from(*n)),
                _ => unreachable!("checked primitive"),
            })
        };
        let operation = match op {
            crate::Arith::Add => Operation::Add,
            crate::Arith::Sub => Operation::Sub,
            crate::Arith::Mul => Operation::Mul,
        };
        let Output::Scalar(value) = python_float::binary(operation, number(&x)?, number(&y)?)?
        else {
            unreachable!("scalar arithmetic")
        };
        return Ok(Value::Float(value));
    }
    // Python bool participates in Integer arithmetic, but other Basic numeric
    // and symbolic operands reject it rather than constructing Boolean terms.
    let boolean_basic = match (&x, &y) {
        (Value::Bool(_), Value::Expr(e)) | (Value::Expr(e), Value::Bool(_)) => Some(e),
        _ => None,
    };
    if let Some(e) = boolean_basic {
        if matches!(e.as_number(), Some(bela_core::number::Number::Integer(_))) {
            if let Value::Bool(v) = x {
                x = Value::int(i64::from(v));
            }
            if let Value::Bool(v) = y {
                y = Value::int(i64::from(v));
            }
        } else {
            let message = if matches!(
                bela_core::order::class_name(e),
                "BooleanTrue" | "BooleanFalse"
            ) {
                "BooleanAtom not allowed in this context.".into()
            } else {
                format!(
                    "unsupported operand type(s) for {}: '{}' and '{}'",
                    op.symbol(),
                    c.host.type_name(a),
                    c.host.type_name(b)
                )
            };
            return Err(bela_core::Error::Type(message).into());
        }
    }
    let small = |v: &Value| match v {
        Value::Int(bela_core::Integer::Small(n)) => Some(*n),
        Value::Bool(n) => Some(i64::from(*n)),
        _ => None,
    };
    if let (Some(x), Some(y)) = (small(&x), small(&y)) {
        let value = match op {
            crate::Arith::Add => x.checked_add(y),
            crate::Arith::Sub => x.checked_sub(y),
            crate::Arith::Mul => x.checked_mul(y),
        };
        if let Some(value) = value {
            return Ok(Value::int(value));
        }
    }
    if op == crate::Arith::Add {
        match (&x, &y) {
            (Value::Str(a), Value::Str(b)) => return Ok(Value::str(&format!("{a}{b}"))),
            (Value::List(a), Value::List(b)) => {
                return Ok(Value::List(a.iter().chain(b).cloned().collect()));
            }
            (Value::Tuple(a), Value::Tuple(b)) => {
                return Ok(Value::Tuple(a.iter().chain(b).cloned().collect()));
            }
            _ => {}
        }
        let kind = match &x {
            Value::Str(_) => Some("str"),
            Value::List(_) => Some("list"),
            Value::Tuple(_) => Some("tuple"),
            _ => None,
        };
        if let Some(kind) = kind {
            return Err(bela_core::Error::Type(format!(
                "can only concatenate {kind} (not \"{}\") to {kind}",
                crate::Host::type_name(&crate::NativeHost, &y)
            ))
            .into());
        }
    }
    if op == crate::Arith::Mul {
        let repeated = |sequence: &Value, count: &Value| -> Option<Value> {
            let count = match count {
                Value::Int(n) => n.to_i64()?,
                Value::Bool(n) => i64::from(*n),
                _ => return None,
            };
            // These formulas repeat only by the literal 2. Other numeric
            // operands go through the scalar arithmetic kernel below.
            if count != 2 {
                return None;
            }
            Some(match sequence {
                Value::Str(s) => Value::str(&s.repeat(2)),
                Value::List(v) => Value::List(v.iter().chain(v).cloned().collect()),
                Value::Tuple(v) => Value::Tuple(v.iter().chain(v).cloned().collect()),
                _ => return None,
            })
        };
        if let Some(value) = repeated(&x, &y).or_else(|| repeated(&y, &x)) {
            return Ok(value);
        }
    }
    scalar_binary(&Ctx::new(c.core, &crate::NativeHost), op, &x, &y)
}

/// PRIVATE_FUNCTIONS: preserve canonical numeric division descriptors and
/// runtime reflected slots before the ordinary symbolic arithmetic service.
pub fn true_divide(c: &Ctx<'_>, a: &Value, b: &Value) -> Result<Value> {
    // Exact builtin list snapshots have no division slot. Do not project
    // them into mathematical expressions after both builtin slots decline.
    if matches!((a, b), (Value::List(_), Value::List(_))) {
        return Err(bela_core::Error::Type(
            "unsupported operand type(s) for /: 'list' and 'list'".into(),
        )
        .into());
    }
    if let Some(result) = native_binary(c, "/", a, b)? {
        return Ok(result);
    }
    if let Some(result) = c.host.binary_operator("/", a, b)? {
        return Ok(result);
    }
    if let Some(result) = crate::payload::binary(
        c,
        a,
        b,
        crate::payload::BinaryOp::TrueDiv,
        crate::payload::OperandSide::Left,
    ) && let crate::payload::Attempt::Handled(value) = result?
    {
        return Ok(value);
    }
    if let Some(result) = crate::payload::binary(
        c,
        b,
        a,
        crate::payload::BinaryOp::TrueDiv,
        crate::payload::OperandSide::Right,
    ) && let crate::payload::Attempt::Handled(value) = result?
    {
        return Ok(value);
    }
    c.host.div(c.core, a, b)
}

/// PRIVATE_FUNCTIONS: nonnegative power through actual numeric slots. Native
/// builtin scalar/field types use their existing arithmetic, retaining float
/// and domain-element classes rather than prematurely sympifying a point.
pub fn natural_power(c: &Ctx<'_>, value: &Value, exponent: usize) -> Result<Value> {
    let n = Value::Int(num_bigint::BigInt::from(exponent).into());
    if let Some(result) = native_binary(c, "**", value, &n)? {
        return Ok(result);
    }
    if let Some(result) = c.host.binary_operator("**", value, &n)? {
        return Ok(result);
    }
    if let Some(result) = crate::payload::binary(
        c,
        value,
        &n,
        crate::payload::BinaryOp::Pow,
        crate::payload::OperandSide::Left,
    ) && let crate::payload::Attempt::Handled(result) = result?
    {
        return Ok(result);
    }
    match value {
        Value::Bool(value) => Ok(Value::int(i64::from(*value || exponent == 0))),
        Value::Int(value) => {
            let exponent = u32::try_from(exponent)
                .map_err(|_| bela_core::Error::Overflow("exponent too large".into()))?;
            Ok(Value::Int(value.to_big().pow(exponent).into()))
        }
        Value::Float(value) => {
            let result = value.powf(exponent as f64);
            if value.is_finite() && result.is_infinite() {
                return Err(bela_core::Error::Overflow(
                    "(34, 'Numerical result out of range')".into(),
                )
                .into());
            }
            Ok(Value::Float(result))
        }

        _ => {
            let value = c.sympify_expr(value)?;
            let n = c.sympify_expr(&n)?;
            Ok(Value::Expr(c.core.pow(&value, &n)?))
        }
    }
}

/// `value ** 2`, retaining an overridden power slot rather than multiplying
/// the original object by itself (which is a different source operation).
pub fn square(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    if let Some(result) = native_binary(c, "**", value, &Value::int(2))? {
        return Ok(result);
    }
    let Some(value) = operand(c, value, "__pow__")? else {
        return c
            .host
            .binary_object("**", value, &Value::int(2))?
            .ok_or_else(|| {
                bela_core::Error::Type(format!(
                    "unsupported operand type(s) for ** or pow(): '{}' and 'int'",
                    c.host.type_name(value)
                ))
                .into()
            });
    };
    Ok(match value {
        Value::Int(n) => Value::Int(bela_core::Integer::from_big(n.to_big().pow(2))),
        Value::Bool(n) => Value::int(i64::from(n)),
        Value::Float(n) => {
            let result = n.powf(2.0);
            if n.is_finite() && result.is_infinite() {
                return Err(bela_core::Error::Overflow(
                    "(34, 'Numerical result out of range')".into(),
                )
                .into());
            }
            Value::Float(result)
        }
        Value::Expr(e) => {
            let result = if bela_core::parameters::evaluate() {
                c.core.pow(&e, &c.core.integer(2))?
            } else {
                c.core.pow_unevaluated(&e, &c.core.integer(2))?
            };
            Value::Expr(result)
        }
        value => {
            return Err(bela_core::Error::Type(format!(
                "unsupported operand type(s) for ** or pow(): '{}' and 'int'",
                c.host.type_name(&value)
            ))
            .into());
        }
    })
}

/// Three-argument builtin power with literal exponent 2. A runtime performs
/// its builtin numeric protocol; C evaluates the native integer operands.
pub fn modular_square(
    c: &Ctx<'_>,
    function: &Value,
    value: &Value,
    modulus: &Value,
) -> Result<Value> {
    use num_integer::Integer as _;
    use num_traits::Zero;
    if !matches!(function, Value::Builtin("_primitive_pow")) {
        return c.host.call_kw(
            function,
            vec![value.clone(), Value::int(2), modulus.clone()],
            vec![],
        );
    }
    if matches!(modulus, Value::None) {
        return square(c, value);
    }
    if matches!(value, Value::Expr(_)) {
        // SymPy's Expr.__pow__ accepts a third argument beyond integer
        // moduli: it applies Mod to the symbolic/numeric power.
        return remainder(c, &square(c, value)?, modulus);
    }
    if matches!(value, Value::Int(_) | Value::Bool(_)) && matches!(modulus, Value::Expr(_)) {
        return Err(bela_core::Error::Type(format!(
            "unsupported operand type(s) for ** or pow(): '{}', 'int', '{}'",
            c.host.type_name(value),
            c.host.type_name(modulus),
        ))
        .into());
    }
    let integer = |v: &Value| match v {
        Value::Int(n) => Some(n.to_big()),
        Value::Bool(n) => Some(num_bigint::BigInt::from(i64::from(*n))),
        Value::Expr(e) => match e.as_number() {
            Some(bela_core::Number::Integer(n)) => Some(n.to_big()),
            _ => None,
        },
        _ => None,
    };
    let (Some(a), Some(m)) = (integer(value), integer(modulus)) else {
        return Err(bela_core::Error::Type(
            "pow() 3rd argument not allowed unless all arguments are integers".into(),
        )
        .into());
    };
    if m.is_zero() {
        return Err(
            bela_core::Error::InvalidArgument("pow() 3rd argument cannot be 0".into()).into(),
        );
    }
    let a = a.mod_floor(&m);
    let result = bela_core::Integer::from_big((&a * &a).mod_floor(&m));
    Ok(if matches!(value, Value::Expr(_)) {
        Value::Expr(c.core.integer(result))
    } else {
        Value::Int(result)
    })
}

/// Raw remainder; default native int/float results stay int/float.
pub fn remainder(c: &Ctx<'_>, a: &Value, b: &Value) -> Result<Value> {
    use num_integer::Integer as _;
    use num_traits::Zero;
    let (x, y) = (operand(c, a, "__mod__")?, operand(c, b, "__rmod__")?);
    if matches!(b, Value::None)
        && matches!(
            x,
            Some(Value::Int(_) | Value::Bool(_) | Value::Float(_) | Value::Expr(_))
        )
    {
        return Err(bela_core::Error::Type(format!(
            "unsupported operand type(s) for %: '{}' and 'NoneType'",
            c.host.type_name(a),
        ))
        .into());
    }
    let (Some(x), Some(y)) = (x, y) else {
        return c.host.rem_verbatim(c.core, a, b);
    };
    // A QQ domain element represents PythonMPQ, not a SymPy Rational.
    // PythonMPQ has no modulo slots; do not send it through expression
    // conversion (or manufacture field arithmetic for an absent protocol).
    let mpq = |v: &Value| matches!(v,Value::Payload(p) if crate::context::protocols::inexact::remainder_absent(p));
    let number =
        |v: &Value| matches!(v, Value::Int(_) | Value::Bool(_) | Value::Float(_)) || mpq(v);
    if (mpq(&x) || mpq(&y)) && number(&x) && number(&y) {
        return Err(bela_core::Error::Type(format!(
            "unsupported operand type(s) for %: '{}' and '{}'",
            c.host.type_name(a),
            c.host.type_name(b),
        ))
        .into());
    }
    let integer = |v: &Value| match v {
        Value::Int(n) => Some(n.to_big()),
        Value::Bool(n) => Some(num_bigint::BigInt::from(i64::from(*n))),
        _ => None,
    };
    if let (Some(a), Some(b)) = (integer(&x), integer(&y)) {
        if b.is_zero() {
            return Err(bela_core::Error::ZeroDivision("integer modulo by zero".into()).into());
        }
        return Ok(Value::Int(bela_core::Integer::from_big(a.mod_floor(&b))));
    }
    let float = |v: &Value| -> Result<Option<f64>> {
        Ok(match v {
            Value::Float(n) => Some(*n),
            Value::Int(n) => {
                let result = n.to_f64();
                if !result.is_finite() {
                    return Err(bela_core::Error::Overflow(
                        "int too large to convert to float".into(),
                    )
                    .into());
                }
                Some(result)
            }
            Value::Bool(n) => Some(if *n { 1.0 } else { 0.0 }),
            _ => None,
        })
    };
    if matches!(x, Value::Int(_) | Value::Bool(_) | Value::Float(_))
        && matches!(y, Value::Int(_) | Value::Bool(_) | Value::Float(_))
    {
        let (Some(x), Some(y)) = (float(&x)?, float(&y)?) else {
            unreachable!()
        };
        if y == 0.0 {
            return Err(bela_core::Error::ZeroDivision("float modulo by zero".into()).into());
        }
        let mut result = x % y;
        if result == 0.0 {
            result = 0.0_f64.copysign(y);
        } else if result.is_sign_negative() != y.is_sign_negative() {
            result += y;
        }
        return Ok(Value::Float(result));
    }
    c.host.rem_verbatim(c.core, a, b)
}

/// Raw `-v` (contract A6.5, G18+): a Native instance's class
/// `__neg__`; a default numeric layout negated as its own type (`int`,
/// `float`, a SymPy number or expression); otherwise the runtime's unary
/// slot, whose result object is retained.
pub fn negate(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    // An opaque runtime operand already has its own number slots. Do not
    // profile it as a mathematical leaf before invoking unary negation.
    if matches!(value, Value::Foreign(_)) {
        if let Some(result) = c.host.unary_operator("-", value)? {
            return Ok(result);
        }
    }
    if let Some(result) = crate::object::slot::unary(c, "-", value)? {
        return Ok(result);
    }
    let bad = || -> crate::NativeError {
        bela_core::Error::Type(format!(
            "bad operand type for unary -: '{}'",
            c.host.type_name(value)
        ))
        .into()
    };
    if let Some(result) = native_descriptor(c, value, "__neg__", vec![])? {
        return Ok(result);
    }
    let Some(x) = operand(c, value, "__neg__")? else {
        return c.host.unary_operator("-", value)?.ok_or_else(bad);
    };
    if let Some(result) = crate::payload::unary(c, &x, crate::payload::UnaryOp::Neg)
        && let crate::payload::Attempt::Handled(result) = result?
    {
        return Ok(result);
    }
    Ok(match x {
        Value::Int(n) => Value::Int((-n.to_big()).into()),
        Value::Bool(b) => Value::int(-i64::from(b)),
        Value::Float(f) => Value::Float(-f),
        Value::Expr(e) => Value::Expr(c.core.neg(&e)?),
        // A default mathematical leaf (e.g. PythonMPQ) uses its existing
        // domain kernel. `operand` has already proved the scalar slot default.
        _ => return c.host.unary_operator("-", value)?.ok_or_else(bad),
    })
}

/// Raw `a // b` (G18+): a Native instance's `__floordiv__` /
/// `__rfloordiv__`; Python's floor division of `int`/`float`; SymPy's
/// `Integer.__floordiv__` (an `Integer`) and `Expr.__floordiv__`
/// (`floor(a / b)`) when an operand is a SymPy expression; otherwise the
/// runtime's slot.
pub fn floor_divide(c: &Ctx<'_>, a: &Value, b: &Value) -> Result<Value> {
    let unsupported = || -> crate::NativeError {
        bela_core::Error::Type(format!(
            "unsupported operand type(s) for //: '{}' and '{}'",
            c.host.type_name(a),
            c.host.type_name(b)
        ))
        .into()
    };
    let (x, y) = (
        operand(c, a, "__floordiv__")?,
        operand(c, b, "__rfloordiv__")?,
    );
    let (Some(x), Some(y)) = (x, y) else {
        return c.host.binary_object("//", a, b)?.ok_or_else(unsupported);
    };
    let zero = |legacy: &str| -> crate::NativeError {
        let message = if c.host.cpython_minor() >= 14 {
            "division by zero"
        } else {
            legacy
        };
        bela_core::Error::ZeroDivision(message.into()).into()
    };
    let integer = |v: &Value| match v {
        Value::Int(n) => Some(n.to_big()),
        Value::Bool(n) => Some(num_bigint::BigInt::from(i64::from(*n))),
        Value::Expr(e) => match e.as_number() {
            Some(bela_core::number::Number::Integer(n)) => Some(n.to_big()),
            _ => None,
        },
        _ => None,
    };
    let sympy = matches!(x, Value::Expr(_)) || matches!(y, Value::Expr(_));
    if let (Some(p), Some(q)) = (integer(&x), integer(&y)) {
        use num_traits::Zero;
        if q.is_zero() {
            return Err(zero("integer division or modulo by zero"));
        }
        let (quotient, _) = bela_core::number::python_int::divide(
            bela_core::number::python_int::Division::Floor,
            &p,
            &q,
        )?;
        let quotient = bela_core::Integer::from_big(quotient);
        return Ok(if sympy {
            Value::Expr(c.core.integer(quotient))
        } else {
            Value::Int(quotient)
        });
    }
    if sympy {
        let expr = |v: &Value| -> Result<bela_core::Expr> {
            match v {
                Value::Expr(e) => Ok(e.clone()),
                v => c.host.convert(c.core, v),
            }
        };
        let quotient = c.core.div(&expr(&x)?, &expr(&y)?)?;
        return Ok(Value::Expr(
            c.core.func(bela_core::Func::Floor, &[quotient])?,
        ));
    }
    let float = |v: &Value| -> Result<Option<f64>> {
        Ok(match v {
            Value::Float(f) => Some(*f),
            Value::Int(n) => {
                let f = n.to_f64();
                if !f.is_finite() {
                    return Err(bela_core::Error::Overflow(
                        "int too large to convert to float".into(),
                    )
                    .into());
                }
                Some(f)
            }
            Value::Bool(n) => Some(f64::from(u8::from(*n))),
            _ => None,
        })
    };
    if let (Some(p), Some(q)) = (float(&x)?, float(&y)?) {
        if q == 0.0 {
            return Err(zero("float floor division by zero"));
        }
        use bela_core::number::python_float::{Operation, Output, binary};
        let Output::Scalar(r) = binary(Operation::FloorDiv, p, q)? else {
            unreachable!("floor division is a scalar")
        };
        return Ok(Value::Float(r));
    }
    c.host.binary_object("//", a, b)?.ok_or_else(unsupported)
}

#[cfg(test)]
#[path = "raw_ops/tests.rs"]
mod tests;

/// Immutable scalar kernel metadata; no operation or class lookup.
pub struct ScalarBinary(pub fn(&Ctx<'_>, crate::Arith, &Value, &Value) -> Result<Value>);

pub fn scalar_binary(c: &Ctx<'_>, op: crate::Arith, a: &Value, b: &Value) -> Result<Value> {
    static KERNEL: std::sync::OnceLock<
        fn(&Ctx<'_>, crate::Arith, &Value, &Value) -> Result<Value>,
    > = std::sync::OnceLock::new();
    let kernel = KERNEL.get_or_init(|| {
        let mut owners = crate::registry::services::<ScalarBinary>();
        let kernel = owners.next().expect("native scalar arithmetic provider").0;
        assert!(
            owners.next().is_none(),
            "duplicate native scalar arithmetic provider"
        );
        kernel
    });
    kernel(c, op, a, b)
}

/// Honor the host power slot, then use ordinary symbolic power.
pub fn sympified_power(c: &Ctx<'_>, a: &Value, b: &Value) -> Result<Value> {
    if let Some(value) = c.host.binary_operator("**", a, b)? {
        return Ok(value);
    }
    Ok(Value::Expr(
        c.core.pow(&c.strict_sympify(a)?, &c.strict_sympify(b)?)?,
    ))
}
