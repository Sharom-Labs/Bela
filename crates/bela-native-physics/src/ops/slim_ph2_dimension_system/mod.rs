//! DimensionSystem boundary policy over its existing shared state/node codec.
use bela_native_matrix_support::MatrixHost as _;
use crate::object::{attr, compare, dict, iter, slot};
use crate::op::{Ty, pos};
use crate::{Ctx, Op, Result, Value};
use bela_core::{Error, Expr};
use bela_physics::{
    prelude::*,
    units::{Dependencies, DimensionRules},
};

fn dimension(c: &Ctx<'_>, value: &Value) -> Result<Expr> {
    match c.string_value(value) {
        Some(s) => Ok(c.core.symbol(&s)),
        None => c.sympify_expr(value),
    }
}
fn each<T>(c: &Ctx<'_>, seq: &Value, mut decode: impl FnMut(Value) -> Result<T>) -> Result<Vec<T>> {
    let cursor = iter::of(c, seq)?;
    let mut out = Vec::new();
    loop {
        let next = match &cursor {
            Value::Iter(f) => (f.lock().map_err(crate::object::poisoned)?)()?,
            _ => c.host.next_object(&cursor)?,
        };
        let Some(value) = next else {
            return Ok(out);
        };
        out.push(decode(value)?);
    }
}
fn dictionary(c: &Ctx<'_>, value: &Value) -> Result<dict::State> {
    let state = dict::new(dict::Flavor::Dict);
    attr::call(
        c,
        &Value::Shared(state.object()),
        "update",
        vec![value.clone()],
    )?;
    Ok(state)
}
fn dependencies(c: &Ctx<'_>, value: &Value) -> Result<Dependencies> {
    let items = attr::call(c, value, "items", vec![])?;
    each(c, &items, |item| {
        let key = slot::get_item(c, &item, &Value::int(0))?;
        let value = slot::get_item(c, &item, &Value::int(1))?;
        Ok((dimension(c, &key)?, c.sympify_expr(&value)?))
    })
}
fn rules(c: &Ctx<'_>, value: &Value) -> Result<DimensionRules> {
    dict::items(c, &dictionary(c, value)?)?
        .into_iter()
        .map(|(k, v)| Ok((dimension(c, &k)?, dependencies(c, &v)?)))
        .collect()
}
pub static NEW: Op = Op::function(
    "_units_dimension_system",
    "sympy_bela._runtime._units_dimension_system",
    &[
        pos("base", Ty::Any),
        pos("derived", Ty::Any),
        pos("dependencies", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        let base = each(c, &a.value(0), |v| dimension(c, &v))?;
        let derived = each(c, &a.value(1), |v| dimension(c, &v))?;
        let original = dictionary(c, &a.value(2))?;
        // Out-of-band absence preserves None and a caller's KeyError, with
        // exactly one hash lookup, including after the dictionary is Hosted.
        for key in &base {
            if let Some(raw) = dict::get_optional(c, &original, &Value::Expr(key.clone()))? {
                if slot::len(c, &raw)? != 1
                    || !compare::equal(
                        c,
                        &attr::call(c, &raw, "get", vec![Value::Expr(key.clone()), Value::None])?,
                        &Value::int(1),
                    )?
                {
                    return Err(Error::Index("Repeated value in base dimensions".into()).into());
                }
            }
        }
        let mut parsed = rules(c, &Value::Shared(original.object()))?;
        for (key, values) in &mut parsed {
            if base.contains(key) {
                *values = vec![(key.clone(), c.core.one())];
            }
        }
        Ok(Value::Expr(
            c.core.unit_dimension_system(base, derived, parsed)?,
        ))
    },
)
.borrow_objects();
pub static FROM_DEPENDENCIES: Op = Op::function(
    "_units_dimension_from_dependencies",
    "sympy_bela._runtime._units_dimension_from_dependencies",
    &[pos("d", Ty::Any)],
    Ty::Any,
    |c, a| {
        let d = dependencies(c, &a.value(0))?;
        Ok(if d.is_empty() {
            Value::int(1)
        } else {
            Value::Expr(c.core.unit_dimension_from_dependencies(&d)?)
        })
    },
)
.borrow_objects();
pub static PROPERTY: Op = Op::function(
    "_units_dimension_system_property",
    "sympy_bela._runtime._units_dimension_system_property",
    &[pos("system", Ty::Any), pos("name", Ty::Str)],
    Ty::Any,
    |c, a| {
        let e = c.convert(&a.value(0))?;
        let name = c.string(&a.value(1), "name")?;
        Ok(match name.as_str() {
            "list_can_dims" => Value::Tuple(
                c.core
                    .unit_list_canonical_dimensions(&e)?
                    .into_iter()
                    .map(Value::Expr)
                    .collect(),
            ),
            "dim" => Value::int(e.args()[0].args().len() as i64),
            "is_consistent" => {
                let matrix = c.core.unit_canonical_transform(&e, true)?;
                let (rows, cols) = bela_matrices::expressions::shape(&matrix)?;
                Value::Bool(rows == cols)
            }
            "inv_can_transf_matrix" | "can_transf_matrix" => {
                let matrix = Value::Expr(
                    c.core
                        .unit_canonical_transform(&e, name == "inv_can_transf_matrix")?,
                );
                if c.host.exports_containers() {
                    attr::call(c, &matrix, "as_mutable", vec![])?
                } else {
                    bela_native_matrix_support::values::from_arc(std::sync::Arc::new((
                        c.host.matrix(&matrix)?,
                        crate::MatrixClass::MutableDense,
                    )))
                }
            }
            _ => return Err(Error::Attribute(name).into()),
        })
    },
)
.borrow_objects();
crate::register_ops! { NEW, FROM_DEPENDENCIES, PROPERTY, }
