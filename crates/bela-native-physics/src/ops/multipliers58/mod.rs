//! Lagrange multipliers through live matrix and operating-point protocols.
use crate::object::{attr, base, dict, iter, slot};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Ctx, Result, Value, raw_ops};
use std::sync::Arc;
use bela_core::Error;
use bela_core::hash::ExprMap;
use bela_core::matrix_data::Matrix;
#[allow(unused_imports)]
use bela_native_matrix_support as matrix_owner;
#[allow(unused_imports)]
use bela_native_matrix_support::MatrixHost as _;
use bela_physics::mechanics::msubs_native;
const HOME: &str = "sympy.physics.mechanics.lagrange";
/// Keep primitive C matrix results in the protocol-bearing matrix representation.
fn matrix_value(matrix: Matrix) -> Value {
    matrix_owner::values::from_arc(Arc::new((matrix, crate::MatrixClass::MutableDense)))
}
/// Negate primitive C matrices without creating a scalar Mul of a matrix.
fn negative(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    if !c.host.exports_containers()
        && let Ok(m) = c.host.matrix(value)
    {
        return Ok(matrix_value(c.core.matrix_scalar_mul(
            &m,
            &c.core.integer(-1),
            false,
        )));
    }
    raw_ops::negate(c, value)
}
/// Resolve the source operating-point branches and retain a caller's dict.
fn operating_point(c: &Ctx<'_>, value: Value) -> Result<Value> {
    if c.host.instance_of(&value, &Value::Class("dict".into()))? {
        return Ok(value);
    }
    let iterable = base::global_value(
        c,
        HOME,
        "iterable",
        Value::Builtin("_multipliers_iterable58"),
    )?;
    let is_iterable = if matches!(iterable, Value::Builtin("_multipliers_iterable58")) {
        c.host.iterable(&value)?
    } else {
        let test = base::construct(c, &iterable, vec![value.clone()], vec![])?;
        c.host.truthy(&test)?
    };
    let result = if c.host.exports_containers() {
        c.host.dictionary(vec![])?
    } else {
        Value::Shared(dict::new(dict::Flavor::Dict).object())
    };
    if is_iterable {
        let it = iter::of(c, &value)?;
        while let Some(item) = c.host.next_item(&it)? {
            attr::call(c, &result, "update", vec![item])?;
        }
    } else if !c.host.same_object(&value, &Value::None) {
        return Err(Error::Type(
            "op_point must be either a dictionary or an iterable of dictionaries.".into(),
        )
        .into());
    }
    Ok(result)
}
/// Use existing mechanics substitution for C matrices, live msubs otherwise.
fn substitute(c: &Ctx<'_>, value: Value, point: &Value) -> Result<Value> {
    let msubs = base::global_value(c, HOME, "msubs", Value::Builtin("_multipliers_msubs58"))?;
    if !matches!(msubs, Value::Builtin("_multipliers_msubs58")) {
        return base::construct(c, &msubs, vec![value, point.clone()], vec![]);
    }
    let pairs = if let Value::Dict(pairs) = point {
        pairs.clone()
    } else if let Some(state) = dict::of(point) {
        dict::items(c, &state)?
    } else {
        return Err(Error::Type("Expected an operating-point dictionary".into()).into());
    };
    let mut map = ExprMap::default();
    for (key, value) in pairs {
        map.insert(c.sympify_expr(&key)?, c.sympify_expr(&value)?);
    }
    let matrix = c.host.matrix(&value)?;
    let data = matrix
        .data
        .iter()
        .map(|entry| msubs_native(entry, &map))
        .collect::<bela_core::Result<Vec<_>>>()?;
    Ok(matrix_value(Matrix::new(matrix.rows, matrix.cols, data)))
}
fn solve(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let k = slot::len(c, &attr::get(c, &this, "lam_vec")?)?;
    if k == 0 {
        return Err(Error::InvalidArgument(
            "System has no lagrange multipliers to solve for.".into(),
        )
        .into());
    }
    let point = operating_point(c, a.value(1))?;
    let mass = attr::get(c, &this, "mass_matrix")?;
    let join = attr::get(c, &mass, "col_join")?;
    let coeffs = attr::get(c, &this, "lam_coeffs")?;
    let row_join = attr::get(c, &coeffs, "row_join")?;
    let zeros = base::global_value(c, HOME, "zeros", Value::Builtin("_multipliers_zeros58"))?;
    let zeros = if matches!(zeros, Value::Builtin("_multipliers_zeros58")) {
        matrix_owner::values::from_arc(Arc::new((
            Matrix::zeros(c.core, k, k),
            crate::MatrixClass::MutableDense,
        )))
    } else {
        base::construct(
            c,
            &zeros,
            vec![Value::int(k as i64), Value::int(k as i64)],
            vec![],
        )?
    };
    let bottom = base::construct(c, &row_join, vec![zeros], vec![])?;
    let mass = base::construct(c, &join, vec![negative(c, &bottom)?], vec![])?;
    let forcing = attr::get(c, &this, "forcing")?;
    let join = attr::get(c, &forcing, "col_join")?;
    let constraint = attr::get(c, &this, "_f_cd")?;
    let forcing = base::construct(c, &join, vec![constraint], vec![])?;
    let mass = substitute(c, mass, &point)?;
    let forcing = substitute(c, forcing, &point)?;
    let solution = if !c.host.exports_containers() {
        crate::matrix_support::call_method(
            c,
            crate::find("MatrixBase.LUsolve").expect("registered N17 operation"),
            mass,
            vec![negative(c, &forcing)?],
            vec![],
        )?
    } else {
        let lu = attr::get(c, &mass, "LUsolve")?;
        base::construct(c, &lu, vec![negative(c, &forcing)?], vec![])?
    };
    let solution = if !c.host.exports_containers() {
        let matrix = c.host.matrix(&solution)?;
        let start = matrix.data.len().saturating_sub(k);
        Value::List(
            matrix.data[start..]
                .iter()
                .cloned()
                .map(Value::Expr)
                .collect(),
        )
    } else {
        slot::get_item(
            c,
            &solution,
            &Value::Slice(Arc::new(crate::slice::Slice {
                start: Value::int(-(k as i64)),
                stop: Value::None,
                step: Value::None,
                original: None,
            })),
        )?
    };
    let kind = a.value(2);
    if c.host.eq(&kind, &Value::str("dict"))? {
        let multipliers = attr::get(c, &this, "lam_vec")?;
        let keys = iter::of(c, &multipliers)?;
        let values = iter::of(c, &solution)?;
        let mut pairs = vec![];
        while let Some(key) = c.host.next_item(&keys)? {
            let Some(value) = c.host.next_item(&values)? else {
                break;
            };
            pairs.push((key, value));
        }
        c.host.dictionary(pairs)
    } else if c.host.eq(&kind, &Value::str("Matrix"))? {
        let matrix =
            base::global_value(c, HOME, "Matrix", Value::Builtin("_multipliers_matrix58"))?;
        if matches!(matrix, Value::Builtin("_multipliers_matrix58")) {
            let it = iter::of(c, &solution)?;
            let mut data = vec![];
            while let Some(value) = c.host.next_item(&it)? {
                data.push(c.sympify_expr(&value)?);
            }
            Ok(matrix_owner::values::from_arc(Arc::new((
                Matrix::new(data.len(), 1, data),
                crate::MatrixClass::MutableDense,
            ))))
        } else {
            base::construct(c, &matrix, vec![solution], vec![])
        }
    } else {
        let formatted = if c.host.exports_containers() {
            let value = attr::call(c, &kind, "__format__", vec![Value::str("")])?;
            c.host.format_object(&value)?
        } else {
            c.host.format_object(&kind)?
        };
        Err(Error::InvalidArgument(format!("Unknown sol_type {formatted}.")).into())
    }
}
pub static SOLVE: Op = Op::method(
    "LagrangesMethod.solve_multipliers",
    "sympy.physics.mechanics.lagrange.LagrangesMethod.solve_multipliers",
    "LagrangesMethod",
    &[
        pos("self", Ty::Any),
        opt("op_point", Ty::Any, Lit::None),
        opt("sol_type", Ty::Any, Lit::Str("dict")),
    ],
    Ty::Any,
    solve,
)
.borrow_objects();
crate::register_ops! {SOLVE}
