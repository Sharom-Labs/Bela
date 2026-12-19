//! Unit conversion policy shared by both adapters; live matrix/mapper hooks.
use crate::object::{attr, base, compare, iter, slot};
use crate::op::{Ty, pos};
use crate::{Ctx, Op, Result, Value};
use bela_core::{Expr, Node};
use bela_physics::{prelude::*, units::is_quantity};

pub(crate) fn for_values(
    c: &Ctx<'_>,
    seq: &Value,
    mut f: impl FnMut(Value) -> Result<bool>,
) -> Result<()> {
    let cursor = iter::of(c, seq)?;
    loop {
        let value = match &cursor {
            Value::Iter(next) => (next.lock().map_err(crate::object::poisoned)?)()?,
            _ => c.host.next_object(&cursor)?,
        };
        let Some(value) = value else {
            return Ok(());
        };
        if !f(value)? {
            return Ok(());
        }
    }
}
pub(crate) fn each(c: &Ctx<'_>, seq: &Value) -> Result<Vec<Value>> {
    let mut values = Vec::new();
    for_values(c, seq, |value| {
        values.push(value);
        Ok(true)
    })?;
    Ok(values)
}
pub(crate) fn for_items(
    c: &Ctx<'_>,
    mapping: &Value,
    mut f: impl FnMut(Value, Value) -> Result<bool>,
) -> Result<()> {
    let values = base::call_on_class(
        c,
        base::Base::Named("builtins", "dict"),
        "items",
        vec![mapping.clone()],
        vec![],
    )?;
    let cursor = iter::of(c, &values)?;
    loop {
        let pair = match &cursor {
            Value::Iter(next) => (next.lock().map_err(crate::object::poisoned)?)()?,
            _ => c.host.next_object(&cursor)?,
        };
        let Some(pair) = pair else {
            return Ok(());
        };
        if !f(
            slot::get_item(c, &pair, &Value::int(0))?,
            slot::get_item(c, &pair, &Value::int(1))?,
        )? {
            return Ok(());
        }
    }
}
pub(crate) fn get(c: &Ctx<'_>, mapping: &Value, key: &Value) -> Result<Value> {
    // dict.get is a builtin operation here, not a user-overridable method.
    base::call_on_class(
        c,
        base::Base::Named("builtins", "dict"),
        "get",
        vec![mapping.clone(), key.clone(), Value::int(0)],
        vec![],
    )
}
pub(crate) fn system(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    let cls = base::global_value(
        c,
        "sympy.physics.units",
        "UnitSystem",
        Value::ClassIdentity(crate::ops::unit_system10::CLASS.identity()),
    )?;
    attr::call(c, &cls, "get_unit_system", vec![value.clone()])
}
fn dimension(c: &Ctx<'_>, e: &Expr, system: &Value) -> Result<Value> {
    let value = attr::call(
        c,
        system,
        "get_dimensional_expr",
        vec![Value::Expr(e.clone())],
    )?;
    Ok(Value::Expr(
        c.core.unit_dimension(&c.convert(&value)?, None)?,
    ))
}
pub(crate) fn dependencies(c: &Ctx<'_>, dimension: Value, ds: &Value) -> Result<Value> {
    let method = attr::get(c, ds, "get_dimensional_dependencies")?;
    c.host.call_kw_preserving(
        &method,
        vec![dimension],
        vec![("mark_dimensionless".into(), Value::Bool(true))],
    )
}
fn new_matrix(c: &Ctx<'_>, rows: Vec<Value>, column: bool) -> Result<Value> {
    base::call_global(
        c,
        "sympy",
        "Matrix",
        vec![Value::List(rows.clone())],
        vec![],
        |c, _| {
            let n = rows.len();
            let mut data = Vec::new();
            let mut cols = if column && n != 0 { 1 } else { 0 };
            for row in rows {
                if column {
                    data.push(c.sympify_expr(&row)?);
                } else {
                    let entries = each(c, &row)?;
                    cols = entries.len();
                    data.extend(
                        entries
                            .iter()
                            .map(|v| c.sympify_expr(v))
                            .collect::<Result<Vec<_>>>()?,
                    );
                }
            }
            Ok(bela_native_matrix_support::values::from_arc(std::sync::Arc::new((
                bela_core::matrix_data::Matrix::new(n, cols, data),
                crate::MatrixClass::MutableDense,
            ))))
        },
    )
}
fn matrix(c: &Ctx<'_>, e: &Expr, targets: &[Expr], system: &Value) -> Result<Option<Value>> {
    let ds = attr::call(c, system, "get_dimension_system", vec![])?;
    let deps = dependencies(c, dimension(c, e, system)?, &ds)?;
    let target_deps = targets
        .iter()
        .map(|t| dependencies(c, dimension(c, t, system)?, &ds))
        .collect::<Result<Vec<_>>>()?;
    let mut keys = Vec::new();
    for d in &target_deps {
        for_items(c, d, |key, _| {
            if !keys
                .iter()
                .any(|k| compare::equal(c, k, &key).unwrap_or(false))
            {
                keys.push(key);
            }
            Ok(true)
        })?;
    }
    let mut compatible = true;
    for_items(c, &deps, |key, _| {
        compatible = keys
            .iter()
            .any(|k| compare::equal(c, k, &key).unwrap_or(false));
        Ok(compatible)
    })?;
    if !compatible {
        return Ok(None);
    }
    let mut rows = Vec::new();
    let mut column = Vec::new();
    for key in keys {
        rows.push(Value::List(
            target_deps
                .iter()
                .map(|d| get(c, d, &key))
                .collect::<Result<Vec<_>>>()?,
        ));
        column.push(get(c, &deps, &key)?);
    }
    // Capture the constructor only once, as the source does.
    let constructor = base::global_value(c, "sympy", "Matrix", Value::None)?;
    let (a, b) = if c.host.exports_containers() {
        (
            c.host.call_object(&constructor, vec![Value::List(rows)])?,
            c.host
                .call_object(&constructor, vec![Value::List(column)])?,
        )
    } else {
        (new_matrix(c, rows, false)?, new_matrix(c, column, true)?)
    };
    match attr::call(c, &a, "solve", vec![b]) {
        Ok(value) => Ok(Some(value)),
        Err(error) => {
            let cls = base::global_value(
                c,
                "sympy.matrices.exceptions",
                "NonInvertibleMatrixError",
                Value::Class("NonInvertibleMatrixError".into()),
            )?;
            let value = c.host.error_value(error.clone())?;
            if c.host.instance_of(&value, &cls)? {
                Ok(None)
            } else {
                Err(error)
            }
        }
    }
}
fn scale(c: &Ctx<'_>, e: &Expr, system: &Value) -> Result<Expr> {
    Ok(match e.node() {
        Node::Mul(_) => {
            let mut args = bela_core::order::sympy_args(e).into_iter();
            let mut product = scale(c, &args.next().unwrap(), system)?;
            for a in args {
                product = c.core.mul([product, scale(c, &a, system)?])?;
            }
            product
        }
        Node::Pow(_) => c.core.pow(&scale(c, &e.args()[0], system)?, &e.args()[1])?,
        _ if is_quantity(e) => c.convert(&attr::call(
            c,
            system,
            "get_quantity_scale_factor",
            vec![Value::Expr(e.clone())],
        )?)?,
        _ => e.clone(),
    })
}
fn conversion(c: &Ctx<'_>, mut e: Expr, targets: &[Expr], system: &Value) -> Result<Expr> {
    if matches!(e.node(), Node::Add(_)) {
        return Ok(c.core.add(
            bela_core::order::sympy_args(&e)
                .into_iter()
                .map(|e| conversion(c, e, targets, system))
                .collect::<Result<Vec<_>>>()?,
        )?);
    }
    if matches!(e.node(), Node::Pow(_)) && matches!(e.args()[0].node(), Node::Add(_)) {
        return Ok(c.core.pow(
            &conversion(c, e.args()[0].clone(), targets, system)?,
            &e.args()[1],
        )?);
    }
    if matches!(e.node(), Node::Func(..) | Node::Apply(..)) {
        e = c.convert(&attr::call(c, &Value::Expr(e), "together", vec![])?)?;
    }
    if !is_quantity(&e) {
        let mut replacements = bela_core::hash::ExprMap::default();
        for q in bela_core::traverse::post_order(std::slice::from_ref(&e)) {
            if is_quantity(&q) {
                replacements.insert(q.clone(), conversion(c, q, targets, system)?);
            }
        }
        e = c.core.unit_replace_quantities(&e, &replacements)?;
    }
    let Some(powers) = matrix(c, &e, targets, system)? else {
        return Ok(e);
    };
    let mut factors = Vec::new();
    for (unit, power) in targets.iter().zip(each(c, &powers)?) {
        let unit = c.core.mul([
            c.core.pow(&scale(c, unit, system)?, &c.core.integer(-1))?,
            unit.clone(),
        ])?;
        factors.push(c.core.pow(&unit, &c.convert(&power)?)?);
    }
    Ok(c.core.mul([scale(c, &e, system)?, c.core.mul(factors)?])?)
}
pub(crate) fn convert(
    c: &Ctx<'_>,
    expr: &Value,
    targets: &Value,
    selected: &Value,
) -> Result<Value> {
    let system = system(c, selected)?;
    let iterable = base::global_value(
        c,
        "collections.abc",
        "Iterable",
        Value::Class("Iterable".into()),
    )?;
    let tuple = base::global_value(c, "sympy", "Tuple", Value::Class("Tuple".into()))?;
    let targets =
        if c.host.instance_of(targets, &iterable)? || c.host.instance_of(targets, &tuple)? {
            targets.clone()
        } else {
            Value::List(vec![targets.clone()])
        };
    let e = c.sympify_expr(expr)?;
    let targets = c.sympify(&targets)?;
    let targets = each(c, &targets)?
        .iter()
        .map(|t| c.convert(t))
        .collect::<Result<Vec<_>>>()?;
    Ok(Value::Expr(conversion(c, e, &targets, &system)?))
}
pub static CONVERT: Op = Op::function(
    "_units_convert",
    "sympy_bela._runtime._units_convert",
    &[
        pos("expr", Ty::Any),
        pos("targets", Ty::Any),
        pos("system", Ty::Any),
    ],
    Ty::Any,
    |c, a| convert(c, &a.value(0), &a.value(1), &a.value(2)),
)
.borrow_objects();
pub static MATRIX: Op = Op::function(
    "_units_conversion_matrix",
    "sympy_bela._runtime._units_conversion_matrix",
    &[
        pos("expr", Ty::Any),
        pos("targets", Ty::Any),
        pos("system", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        let e = c.sympify_expr(&a.value(0))?;
        let targets = each(c, &a.value(1))?
            .iter()
            .map(|v| c.sympify_expr(v))
            .collect::<Result<Vec<_>>>()?;
        Ok(matrix(c, &e, &targets, &a.value(2))?.unwrap_or(Value::None))
    },
)
.borrow_objects();
crate::register_ops! { CONVERT, MATRIX, }
