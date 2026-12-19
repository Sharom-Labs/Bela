//! State-space time responses composed from existing matrix and ODE operations.
use crate::object::{attr, base, iter, set, slot};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Arith, Ctx, Result, Value, raw_ops};
use std::sync::Arc;
use bela_core::Error;
use bela_core::matrix_data::Matrix;
use bela_core::matrix_data::MatrixError;
#[allow(unused_imports)]
use bela_matrix::prelude::*;
#[allow(unused_imports)]
use bela_native_matrix_support as matrix_owner;
#[allow(unused_imports)]
use bela_native_matrix_support::MatrixHost as _;
const HOME: &str = "sympy.physics.control.lti";
/// Existing primitive matrices, not a new mutable owner or matrix framework.
fn matrix(value: Matrix) -> Value {
    matrix_owner::values::from_arc(Arc::new((value, crate::MatrixClass::MutableDense)))
}
/// Private canonical state-space fields, otherwise actual runtime attributes.
fn field(c: &Ctx<'_>, this: &Value, name: &str) -> Result<Value> {
    if !c.host.exports_containers()
        && let Value::Expr(node) = this
        && matches!(
            node.node(),
            bela_core::Node::Compound(bela_physics::control::head::STATE_SPACE, _)
        )
    {
        let index = match name {
            "_A" => 0,
            "_B" => 1,
            "_C" => 2,
            "_D" => 3,
            _ => unreachable!(),
        };
        return Ok(Value::Expr(node.args()[index].clone()));
    }
    attr::get(c, this, name)
}
/// Keep runtime numeric dispatch; primitive C matrices use existing builders.
fn binary(c: &Ctx<'_>, op: Arith, a: &Value, b: &Value) -> Result<Value> {
    if !c.host.exports_containers() {
        let left = c.host.matrix(a)?;
        let right = c.host.matrix(b)?;
        return match op {
            Arith::Mul if left.cols == right.rows => {
                Ok(matrix(c.core.matrix_multiply(&left, &right, None)))
            }
            Arith::Add if left.rows == right.rows && left.cols == right.cols => {
                Ok(matrix(c.core.matrix_add(&left, &right)))
            }
            _ => Err(crate::error::transport(MatrixError::Shape(
                "Matrix size mismatch".into(),
            ))),
        };
    }
    raw_ops::binary(c, op, a, b)
}
/// Read the dimension only when its source branch evaluates it.
fn dimension(c: &Ctx<'_>, this: &Value, name: &str, index: i64) -> Result<Value> {
    let value = field(c, this, name)?;
    slot::get_item(c, &attr::get(c, &value, "shape")?, &Value::int(index))
}
/// Capture zeros before evaluating its dimension argument.
fn zeros(c: &Ctx<'_>, this: &Value, name: &str, index: i64) -> Result<Value> {
    let function = base::global_value(c, HOME, "zeros", Value::Builtin("_state_zeros61"))?;
    let size = dimension(c, this, name, index)?;
    if matches!(function, Value::Builtin("_state_zeros61")) {
        let op = crate::find("zeros").expect("registered N17 operation");
        op.run(
            c,
            &crate::bind(op, vec![size, Value::int(1)], Vec::<(String, Value)>::new())?,
        )
    } else {
        base::construct(c, &function, vec![size, Value::int(1)], vec![])
    }
}
/// Source matrix method, using its existing table operation for C primitives.
fn replace(c: &Ctx<'_>, value: Value, query: Value, replacement: Value) -> Result<Value> {
    if !c.host.exports_containers() {
        return crate::matrix_support::call_method(
            c,
            crate::find("MatrixBase.replace").expect("registered N17 operation"),
            value,
            vec![query, replacement],
            vec![],
        );
    }
    attr::call(c, &value, "replace", vec![query, replacement])
}
/// Free symbols of an explicit matrix or the runtime's unmodified field result.
fn free(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    if c.host.exports_containers() {
        return attr::get(c, value, "free_symbols");
    }
    let state = set::new(c, set::Flavor::Set)?;
    for entry in c.host.matrix(value)?.data {
        for symbol in c.core.free_symbols(&entry) {
            set::add(c, &state, Value::Expr(symbol))?;
        }
    }
    Ok(Value::Shared(state.object()))
}
/// Source set operators, using the existing standard-library runtime slots.
fn sets(c: &Ctx<'_>, a: Value, b: Value, union: bool) -> Result<Value> {
    if c.host.exports_containers() {
        return c
            .host
            .binary_object(if union { "|" } else { "-" }, &a, &b)?
            .ok_or_else(|| Error::Unsupported("runtime set operator".into()).into());
    }
    set::combine(
        c,
        &set::of(&a).expect("native free-symbol set"),
        if union { "union" } else { "difference" },
        &[b],
    )
}
/// Capture each source iterable without changing its iteration order.
fn collect(c: &Ctx<'_>, value: &Value) -> Result<Vec<Value>> {
    let it = iter::of(c, value)?;
    let mut out = vec![];
    while let Some(value) = c.host.next_item(&it)? {
        out.push(value);
    }
    Ok(out)
}
/// Native matrix constructor default; live module replacements are still called.
fn column(c: &Ctx<'_>, value: Value) -> Result<Value> {
    base::call_global(c, HOME, "Matrix", vec![value], vec![], |c, args| {
        let values = collect(c, &args[0])?;
        let data = values
            .iter()
            .map(|v| c.sympify_expr(v))
            .collect::<Result<Vec<_>>>()?;
        Ok(matrix(Matrix::new(
            data.len(),
            usize::from(!data.is_empty()),
            data,
        )))
    })
}
fn solve(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    // As with other captured symbolic defaults, the C host owns its native
    // Symbol rather than using a Python object retained by the signature store.
    let var = if !c.host.exports_containers() && a.given(3).is_none() {
        Value::Expr(c.core.symbol("t"))
    } else {
        a.value(3)
    };
    let symbol = base::global_value(c, HOME, "Symbol", Value::Class("Symbol".into()))?;
    if !c.host.instance_of(&var, &symbol)? {
        return Err(Error::InvalidArgument(
            "Variable for representing time must be a Symbol.".into(),
        )
        .into());
    }
    let mut initial = a.value(1);
    if !c.host.truthy(&initial)? {
        initial = zeros(c, &this, "_A", 0)?;
    } else {
        let shape = attr::get(c, &initial, "shape")?;
        let rows = dimension(c, &this, "_A", 0)?;
        if c.host.truthy(&c.host.rich_compare(
            "!=",
            &shape,
            &Value::Tuple(vec![rows, Value::int(1)]),
        )?)? {
            return Err(Error::Shape(
                "Initial condition vector should have the same number of rows as the state matrix."
                    .into(),
            )
            .into());
        }
    }
    let mut input = a.value(2);
    if !c.host.truthy(&input)? {
        input = zeros(c, &this, "_B", 1)?;
    } else {
        let shape = attr::get(c, &input, "shape")?;
        let cols = dimension(c, &this, "_B", 1)?;
        if c.host.truthy(&c.host.rich_compare(
            "!=",
            &shape,
            &Value::Tuple(vec![cols, Value::int(1)]),
        )?)? {
            return Err(Error::Shape(
                "Input vector should have the same number of columns as the input matrix.".into(),
            )
            .into());
        }
    }
    let linode = base::global_value(c, HOME, "linodesolve", Value::Builtin("_state_linode61"))?;
    let state = field(c, &this, "_A")?;
    let b = binary(c, Arith::Mul, &field(c, &this, "_B")?, &input)?;
    let kwargs = vec![
        ("A".into(), state),
        ("t".into(), var.clone()),
        ("b".into(), b),
        ("type".into(), Value::str("type2")),
        ("doit".into(), Value::Bool(true)),
    ];
    let solution = if matches!(linode, Value::Builtin("_state_linode61")) {
        let op = &super::solver_systems::LINODESOLVE;
        op.run(c, &crate::bind(op, vec![], kwargs)?)?
    } else {
        base::construct(c, &linode, vec![], kwargs)?
    };
    let mut mat = column(c, solution)?;
    let at_zero = replace(c, mat.clone(), var.clone(), Value::int(0))?;
    let free1 = sets(
        c,
        free(c, &field(c, &this, "_A")?)?,
        free(c, &field(c, &this, "_B")?)?,
        true,
    )?;
    let free1 = sets(c, free1, free(c, &input)?, true)?;
    let free2 = free(c, &at_zero)?;
    let symbols = collect(c, &sets(c, free2, free1, false)?)?;
    let linear = base::global_value(
        c,
        HOME,
        "linear_eq_to_matrix",
        Value::Builtin("_state_linear61"),
    )?;
    let args = vec![at_zero, Value::List(symbols.clone())];
    let pair = if matches!(linear, Value::Builtin("_state_linear61")) {
        let op = &super::solver_helpers::LINEAR_EQ_TO_MATRIX;
        op.run(c, &crate::bind(op, args, Vec::<(String, Value)>::new())?)?
    } else {
        base::construct(c, &linear, args, vec![])?
    };
    let lhs = slot::get_item(c, &pair, &Value::int(0))?;
    let rhs = slot::get_item(c, &pair, &Value::int(1))?;
    let system = Value::Tuple(vec![lhs, binary(c, Arith::Add, &initial, &rhs)?]);
    let linsolve = base::global_value(c, HOME, "linsolve", Value::Builtin("_state_linsolve61"))?;
    let solved = if matches!(linsolve, Value::Builtin("_state_linsolve61")) {
        let op = &super::linsolve::LINSOLVE;
        op.run(
            c,
            &crate::bind(op, vec![system], Vec::<(String, Value)>::new())?,
        )?
    } else {
        base::construct(c, &linsolve, vec![system], vec![])?
    };
    let it = iter::of(c, &solved)?;
    let tuple = c.host.next_item(&it)?.ok_or(Error::StopIteration)?;
    for (i, value) in collect(c, &tuple)?.into_iter().enumerate() {
        mat = replace(
            c,
            mat,
            slot::get_item(c, &Value::List(symbols.clone()), &Value::int(i as i64))?,
            value,
        )?;
    }
    let lhs = binary(c, Arith::Mul, &field(c, &this, "_C")?, &mat)?;
    let rhs = binary(c, Arith::Mul, &field(c, &this, "_D")?, &input)?;
    binary(c, Arith::Add, &lhs, &rhs)
}
pub static SOLVE: Op = Op::method(
    "StateSpace.dsolve",
    "sympy.physics.control.lti.StateSpace.dsolve",
    "StateSpace",
    &[
        pos("self", Ty::Any),
        opt("initial_conditions", Ty::Any, Lit::None),
        opt("input_vector", Ty::Any, Lit::None),
        opt("var", Ty::Any, Lit::Captured(HOME, "t")),
    ],
    Ty::Any,
    solve,
)
.borrow_objects();
crate::register_ops! {SOLVE}
