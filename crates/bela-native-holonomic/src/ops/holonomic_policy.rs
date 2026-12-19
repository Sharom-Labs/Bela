//! Residual constructor, positional and scalar/path policies over HO1 owners.
use super::{slim_ho1_numeric as numeric, slim_ho1_series as series};
use crate::object::{attr, iter, slot};
use crate::{Ctx, Result, Value};
use bela_core::Expr;
use bela_holonomic::series::{Limits, SeriesHost};
use bela_holonomic::{Hf, Ics};

pub fn generator(
    c: &Ctx<'_>,
    value: &Value,
    shift: bool,
    display_string: &dyn Fn(&Value) -> Result<String>,
) -> Result<Expr> {
    let name = if value.is_none() || c.host.same_object(value, &Value::None) {
        (if shift { "Sn" } else { "Dx" }).to_string()
    } else if c.host.builtin_type_is(value, "str", false)? {
        // PyString's Rust Display codec can call a str-subclass hook and
        // report an unraisable exception; that runtime codec stays outside.
        display_string(value)?
    } else {
        return c.sympify_expr(value);
    };
    series::Runtime(c)
        .symbol(&name, &[("commutative", false)])
        .map_err(series::engine_error)
}

pub fn function_initial(
    c: &Ctx<'_>,
    point: Option<&Value>,
    values: Option<&Value>,
) -> Result<(Expr, Ics)> {
    let point = match point {
        Some(value) => c.sympify_expr(value)?,
        None => bela_holonomic::util::int(0),
    };
    let values = match values {
        Some(value) => series::initial_conditions(c, value)?,
        None => Ics::None,
    };
    Ok((point, values))
}

pub fn sequence_initial(c: &Ctx<'_>, value: Option<&Value>) -> Result<Vec<Expr>> {
    match value {
        None => Ok(vec![]),
        Some(value) if c.host.builtin_type_is(value, "list", false)? => {
            let iterator = iter::of(c, value)?;
            let mut expressions = vec![];
            while let Some(value) = c.host.next_item(&iterator)? {
                expressions.push(c.sympify_expr(&value)?);
            }
            Ok(expressions)
        }
        Some(value) => Ok(vec![c.sympify_expr(value)?]),
    }
}

pub fn limits(c: &Ctx<'_>, value: &Value) -> Result<Limits> {
    if attr::has(c, value, "__iter__")? {
        // Iterate/sympify alternately, not eager collection before coercion.
        let iterator = iter::of(c, value)?;
        let mut points = vec![];
        while let Some(value) = c.host.next_item(&iterator)? {
            points.push(c.sympify_expr(&value)?);
        }
        Ok(Limits::Tuple(points))
    } else {
        c.sympify_expr(value)?;
        Ok(Limits::Var)
    }
}

pub fn composition(
    c: &Ctx<'_>,
    function: &Hf,
    expression: &Value,
    arguments: &Value,
) -> bela_holonomic::Result<Hf> {
    let initial: Option<(Expr, Ics)> = if slot::len(c, arguments).map_err(series::host_error)? == 0
    {
        None
    } else {
        let point = slot::get_item(c, arguments, &Value::int(0)).map_err(series::host_error)?;
        let point = c.sympify_expr(&point).map_err(series::host_error)?;
        // One positional argument must fail here, AFTER sympifying point.
        let values = slot::get_item(c, arguments, &Value::int(1)).map_err(series::host_error)?;
        Some((
            point,
            series::initial_conditions(c, &values).map_err(series::host_error)?,
        ))
    };
    let expression = c.sympify_expr(expression).map_err(series::host_error)?;
    function.composition(&expression, initial)
}

pub fn evalf(
    c: &Ctx<'_>,
    function: &Hf,
    points: &Value,
    method: &str,
    h: f64,
    derivatives: bool,
) -> bela_holonomic::Result<Value> {
    if !attr::has(c, points, "__iter__").map_err(series::host_error)? {
        let point = c.sympify_expr(points).map_err(series::host_error)?;
        numeric::single(c, function, &point, method, h, derivatives)
    } else {
        // Path collection is eager, unlike integrate's per-item coercion.
        let points = iter::items(c, points).map_err(series::host_error)?;
        numeric::function_path(c, function, &points, derivatives, method).map(Value::List)
    }
}

/// Existing HO1 initial-condition value codec, shared with function records.
pub fn initial_value(values: &Ics) -> Value {
    let expressions =
        |values: &[Expr]| Value::List(values.iter().cloned().map(Value::Expr).collect());
    match values {
        Ics::None => Value::None,
        Ics::List(values) => expressions(values),
        Ics::Other(value) => Value::Expr(value.clone()),
        Ics::Dict(values) => Value::Dict(
            values
                .iter()
                .map(|(point, values)| (Value::Expr(point.clone()), expressions(values)))
                .collect(),
        ),
    }
}

// Optional-argument packets are primitive codec data after the adapter's
// Option extraction: () for omitted and (value,) for present.
fn optional(c: &Ctx<'_>, packet: &Value) -> Result<Option<Value>> {
    let values = c.host.tuple_items(packet)?;
    if values.len() > 1 {
        return Err(bela_core::Error::Type("expected an optional argument packet".into()).into());
    }
    Ok(values.into_iter().next())
}
use crate::op::pos;
use crate::{Op, Ty};
pub static GENERATOR: Op = Op::function(
    "_t2_holonomic_generator",
    "sympy_bela._runtime._t2_holonomic_generator",
    &[pos("value", Ty::Any), pos("shift", Ty::Any)],
    Ty::Expr,
    |c, a| {
        Ok(Value::Expr(generator(
            c,
            &a.value(0),
            c.host.strict_bool(&a.value(1), "shift")?,
            &|value| c.host.to_str(value),
        )?))
    },
)
.borrow_objects();
pub static INITIAL: Op = Op::function(
    "_t2_holonomic_initial",
    "sympy_bela._runtime._t2_holonomic_initial",
    &[pos("point_packet", Ty::Any), pos("values_packet", Ty::Any)],
    Ty::Any,
    |c, a| {
        let point = optional(c, &a.value(0))?;
        let values = optional(c, &a.value(1))?;
        let (point, values) = function_initial(c, point.as_ref(), values.as_ref())?;
        Ok(Value::Tuple(vec![
            Value::Expr(point),
            initial_value(&values),
        ]))
    },
)
.borrow_objects();
pub static SEQUENCE_INITIAL: Op = Op::function(
    "_t2_holonomic_sequence_initial",
    "sympy_bela._runtime._t2_holonomic_sequence_initial",
    &[pos("values_packet", Ty::Any)],
    Ty::Any,
    |c, a| {
        Ok(Value::List(
            sequence_initial(c, optional(c, &a.value(0))?.as_ref())?
                .into_iter()
                .map(Value::Expr)
                .collect(),
        ))
    },
)
.borrow_objects();
pub static LIMITS: Op = Op::function(
    "_t2_holonomic_limits",
    "sympy_bela._runtime._t2_holonomic_limits",
    &[pos("value", Ty::Any)],
    Ty::Any,
    |c, a| {
        Ok(match limits(c, &a.value(0))? {
            Limits::Var => Value::None,
            Limits::Tuple(values) => Value::Tuple(values.into_iter().map(Value::Expr).collect()),
        })
    },
)
.borrow_objects();
pub static COMPOSITION: Op = Op::function(
    "_t2_holonomic_composition",
    "sympy_bela._runtime._t2_holonomic_composition",
    &[
        pos("record", Ty::Any),
        pos("expression", Ty::Any),
        pos("arguments", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        composition(
            c,
            &series::decode(c, &a.value(0))?,
            &a.value(1),
            &a.value(2),
        )
        .map(|function| series::encode(&function))
        .map_err(series::engine_error)
    },
)
.borrow_objects();
pub static EVALF: Op = Op::function(
    "_t2_holonomic_evalf",
    "sympy_bela._runtime._t2_holonomic_evalf",
    &[
        pos("record", Ty::Any),
        pos("points", Ty::Any),
        pos("method", Ty::Str),
        pos("h", Ty::Any),
        pos("derivatives", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        let function = series::decode(c, &a.value(0))?;
        let method = c.string(&a.value(2), "method")?;
        let h = c.host.float(&a.value(3))?;
        let derivatives = c.host.strict_bool(&a.value(4), "derivatives")?;
        evalf(c, &function, &a.value(1), &method, h, derivatives).map_err(series::engine_error)
    },
)
.borrow_objects();
crate::register_ops! { GENERATOR, INITIAL, SEQUENCE_INITIAL, LIMITS, COMPOSITION, EVALF }
