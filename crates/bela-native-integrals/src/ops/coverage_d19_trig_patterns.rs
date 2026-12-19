//! Manual-integration Wild predicates and cached trig pattern factories.
//! Runtime predicate identities belong to the Python compatibility dialect.
use std::sync::Arc;

use crate::object::{base, callable};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use bela_core::{Error, Expr, Func, Number, WildProperty};

const MODULE: &str = "sympy.integrals.manualintegrate";
fn global(c: &Ctx<'_>, name: &'static str, fallback: Value) -> Result<Value> {
    c.host.module_value(MODULE, name, fallback)
}
fn call(c: &Ctx<'_>, function: &Value, args: Vec<Value>) -> Result<Value> {
    base::construct(c, function, args, vec![])
}
static INTEGER_PROPERTY: Op = Op::function(
    "manual_integer_property",
    "sympy_bela._runtime.manual_integer_property",
    &[pos("_captures", Ty::Any), pos("n", Ty::Any)],
    Ty::Any,
    |c, a| {
        let predicate = global(c, "isinstance", Value::Builtin("isinstance"))?;
        let integer = global(c, "Integer", Value::Class("Integer".into()))?;
        call(c, &predicate, vec![a.value(1), integer])
    },
)
.borrow_objects();
fn property() -> Value {
    callable::function(callable::Function {
        op: &INTEGER_PROPERTY,
        captures: Value::Tuple(vec![]),
        capture_names: &[],
        defaults: vec![],
        name: "<lambda>",
        qualname: "make_wilds.<locals>.<lambda>",
        module: MODULE,
    })
}
#[derive(Debug)]
struct IntegerExponent;

impl WildProperty for IntegerExponent {
    fn id(&self) -> u64 {
        0x6d61_6e75_0000_0100
    }

    fn test(&self, candidate: &Expr) -> bool {
        matches!(candidate.as_number(), Some(Number::Integer(_)))
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

fn native_wilds(c: &Ctx<'_>, symbol: &Expr) -> Result<[Expr; 4]> {
    let integer = Arc::new(IntegerExponent);
    let wild = |name, properties| c.core.wild(name, &[], vec![symbol.clone()], properties);
    Ok([
        wild("a", vec![])?,
        wild("b", vec![])?,
        wild("m", vec![integer.clone()])?,
        wild("n", vec![integer])?,
    ])
}

fn native_pattern(c: &Ctx<'_>, symbol: &Expr, left: Func, right: Func) -> Result<Value> {
    let [a, b, m, n] = native_wilds(c, symbol)?;
    let power = |head, scale: &Expr, exponent| {
        let arg = c.core.mul([scale.clone(), symbol.clone()])?;
        c.core.pow(&c.core.func(head, &[arg])?, exponent)
    };
    let pattern = c.core.mul([power(left, &a, &m)?, power(right, &b, &n)?])?;
    Ok(Value::Tuple([pattern, a, b, m, n].map(Value::Expr).into()))
}

fn wild(
    c: &Ctx<'_>,
    constructor: &Value,
    symbol: &Value,
    name: &'static str,
    integer: bool,
) -> Result<Value> {
    let mut kwargs = vec![("exclude".into(), Value::List(vec![symbol.clone()]))];
    if integer {
        kwargs.push(("properties".into(), Value::List(vec![property()])));
    }
    base::construct(c, constructor, vec![Value::str(name)], kwargs)
}
pub static MAKE_WILDS: Op = Op::function(
    "make_wilds",
    "sympy.integrals.manualintegrate.make_wilds",
    &[pos("symbol", Ty::Any)],
    Ty::Any,
    |c, a| {
        let symbol = a.value(0);
        let constructor = global(c, "Wild", Value::Class("Wild".into()))?;
        if matches!(&constructor, Value::Class(name) if name.as_ref() == "Wild") {
            return Ok(Value::Tuple(
                native_wilds(c, &c.basic(&symbol)?)?.map(Value::Expr).into(),
            ));
        }
        Ok(Value::Tuple(vec![
            wild(c, &constructor, &symbol, "a", false)?,
            wild(c, &constructor, &symbol, "b", false)?,
            wild(c, &constructor, &symbol, "m", true)?,
            wild(c, &constructor, &symbol, "n", true)?,
        ]))
    },
)
.borrow_objects()
.cacheit();
fn binary(c: &Ctx<'_>, op: &str, a: &Value, b: &Value) -> Result<Value> {
    c.host
        .binary_object(op, a, b)?
        .ok_or_else(|| Error::NotImplemented("runtime Wild-pattern arithmetic".into()).into())
}
fn pattern(c: &Ctx<'_>, a: &Args, left: Func, right: Func) -> Result<Value> {
    let symbol = a.value(0);
    let factory = global(c, "make_wilds", Value::Builtin("make_wilds"))?;
    if matches!(factory, Value::Builtin("make_wilds")) {
        return native_pattern(c, &c.basic(&symbol)?, left, right);
    }
    let (left, right) = (left.name(), right.name());
    let iterator = c
        .host
        .unpack_iterator(&call(c, &factory, vec![symbol.clone()])?)?;
    let mut values = Vec::new();
    while values.len() < 5 {
        let Some(value) = c.host.next_item(&iterator)? else {
            break;
        };
        values.push(value);
    }
    if values.len() > 4 {
        return Err(Error::InvalidArgument("too many values to unpack (expected 4)".into()).into());
    }
    if values.len() < 4 {
        return Err(Error::InvalidArgument(format!(
            "not enough values to unpack (expected 4, got {})",
            values.len()
        ))
        .into());
    }
    drop(iterator);
    let f = global(c, left, Value::Builtin(left))?;
    let ax = binary(c, "*", &values[0], &symbol)?;
    let first = call(c, &f, vec![ax])?;
    let first = binary(c, "**", &first, &values[2])?;
    let f = global(c, right, Value::Builtin(right))?;
    let bx = binary(c, "*", &values[1], &symbol)?;
    let second = call(c, &f, vec![bx])?;
    let second = binary(c, "**", &second, &values[3])?;
    let pattern = binary(c, "*", &first, &second)?;
    Ok(Value::Tuple(
        std::iter::once(pattern).chain(values).collect(),
    ))
}
macro_rules! pattern_op {
    ($id:ident, $name:literal, $left:ident, $right:ident) => {
        pub static $id: Op = Op::function(
            $name,
            concat!("sympy.integrals.manualintegrate.", $name),
            &[pos("symbol", Ty::Any)],
            Ty::Any,
            |c, a| pattern(c, a, Func::$left, Func::$right),
        )
        .borrow_objects()
        .cacheit();
    };
}
pattern_op!(SINCOS, "sincos_pattern", Sin, Cos);
pattern_op!(TANSEC, "tansec_pattern", Tan, Sec);
pattern_op!(COTCSC, "cotcsc_pattern", Cot, Csc);
crate::register_ops! { MAKE_WILDS, SINCOS, TANSEC, COTCSC, INTEGER_PROPERTY, }
