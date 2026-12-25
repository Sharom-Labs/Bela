//! Explicit entry equality for symbolic matrix expressions (SymPy 1.14).
use crate::object::{base, iter, slot};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Ctx, Result, Value};
#[allow(unused_imports)]
use bela_native_matrix_support as matrix_owner;
#[allow(unused_imports)]
use bela_native_matrix_support::MatrixHost as _;
use num_traits::ToPrimitive;

pub static MATRIXEXPR_EQUALS: Op = Op::method(
    "MatrixExpr.equals",
    "sympy.matrices.expressions.matexpr.MatrixExpr.equals",
    "MatrixExpr",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    equals,
)
.borrow_objects();

fn equals(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    // Retained dispatch runs the existing native as_explicit kernel, or the
    // actual user's replacement. Explicitization precedes even shape rejection.
    let explicit = crate::method_dispatch::call(c, &a.value(0), "as_explicit", vec![])?;
    let other = a.value(1);
    if c.host.overrides(&explicit, "equals") {
        let method = c.host.get_attr(&explicit, "equals")?;
        let name = c.host.optional_attribute(&method, "__qualname__")?;
        let default = match name {
            Some(name) => matches!(
                c.host.to_str(&name)?.as_str(),
                "MatrixBase.equals" | "RepMatrix.equals"
            ),
            None => false,
        };
        if !default {
            return c.host.call(&method, vec![other]);
        }
    }
    matrix_equals(c, &explicit, &other, Value::Bool(false))
}

/// Source RepMatrix.equals: retain the first indeterminate answer, but a
/// subsequent literal False wins. The flag is passed through, not pre-tested.
fn matrix_equals(c: &Ctx<'_>, this: &Value, other: &Value, failing: Value) -> Result<Value> {
    let shape = c.host.get_attr(this, "shape")?;
    let other_shape = c
        .host
        .optional_attribute(&other, "shape")?
        .unwrap_or(Value::None);
    if c.truthy(&c.host.rich_compare("!=", &shape, &other_shape)?)? {
        return Ok(Value::Bool(false));
    }
    let rows = indices(c, &c.host.get_attr(this, "rows")?)?;
    let mut result = Value::Bool(true);
    while let Some(i) = c.host.next_object(&rows)? {
        // Source reads cols anew for each row: a coefficient callback may
        // mutate the matrix between rows, or replace the module's range.
        let cols = indices(c, &c.host.get_attr(this, "cols")?)?;
        while let Some(j) = c.host.next_object(&cols)? {
            let left = cell(c, this, &i, &j)?;
            // Resolve the callable before evaluating other[i,j], as the
            // source call expression does (even for a failing attribute).
            let function = c.host.borrow_attr(&left, "equals")?;
            let right = cell(c, other, &i, &j)?;
            let native = if let Some((receiver, op)) = crate::object::callable::of(&function) {
                (op.name == "Expr.equals").then_some(receiver)
            } else {
                c.host
                    .native_bound_operation(&function)?
                    .and_then(|(name, receiver)| (name == "Expr.equals").then_some(receiver))
            };
            let answer = if let Some(receiver) = native {
                // Ask for a failure candidate without coercing the user's
                // flag. Expr.equals only tests it when a diff is returned.
                let candidate = crate::method_dispatch::invoke(
                    c,
                    &crate::ops::expr_equals::COMPONENT_EQUALS,
                    receiver,
                    vec![right, Value::Bool(true)],
                )?;
                if matches!(candidate, Value::Expr(_)) && !c.truthy(&failing)? {
                    Value::None
                } else {
                    candidate
                }
            } else {
                base::construct(c, &function, vec![right, failing.clone()], vec![])?
            };
            if c.host.same_object(&answer, &Value::Bool(false)) {
                return Ok(answer);
            }
            if !c.host.same_object(&answer, &Value::Bool(true))
                && c.host.same_object(&result, &Value::Bool(true))
            {
                result = answer;
            }
        }
    }
    Ok(result)
}

/// Source range conversion is lazy, including arbitrary-sized native stops.
fn indices(c: &Ctx<'_>, stop: &Value) -> Result<Value> {
    if c.host.exports_containers() {
        let range = base::global_value(
            c,
            "sympy.matrices.repmatrix",
            "range",
            Value::Builtin("range"),
        )?;
        return iter::of(c, &c.host.call_object(&range, vec![stop.clone()])?);
    }
    let stop = c.host.index_integer(stop)?.to_big();
    let mut i = num_bigint::BigInt::from(0);
    Ok(Value::iter(move || {
        if i >= stop {
            return Ok(None);
        }
        let value = Value::Int(i.clone().into());
        i += 1;
        Ok(Some(value))
    }))
}

/// Preserve indices yielded by a user replacement of range without coercion.
fn cell(c: &Ctx<'_>, value: &Value, i: &Value, j: &Value) -> Result<Value> {
    if let (Value::Int(i), Value::Int(j)) = (i, j)
        && let (Some(i), Some(j)) = (i.to_big().to_usize(), j.to_big().to_usize())
    {
        return entry(c, value, i, j);
    }
    slot::get_item(c, value, &Value::Tuple(vec![i.clone(), j.clone()]))
}

/// Read a canonical engine cell, or preserve an actual replaced indexing slot.
fn entry(c: &Ctx<'_>, value: &Value, i: usize, j: usize) -> Result<Value> {
    if c.host.matrix_native_getitem(value) {
        match value {
            Value::Expr(e) if bela_core::kind::kind(e) == bela_core::kind::Kind::Matrix => {
                let row = c.core.integer(num_bigint::BigInt::from(i));
                let col = c.core.integer(num_bigint::BigInt::from(j));
                let assumptions = c.host.global_assumptions()?;
                return Ok(Value::Expr(
                    bela_matrices::expressions::blockcollapse::with_global(&assumptions, || {
                        bela_matrices::expressions::matexpr::getitem(e, &row, &col)
                    })?,
                ));
            }
            Value::Payload(__matrix) if matrix_owner::values::borrow(&__matrix).is_some() => {
                let matrix = matrix_owner::values::borrow(&__matrix).expect("matrix reader");
                return stored_cell(c, &matrix.0, i, j);
            }
            Value::Shared(object) => {
                if let Some(matrix) = bela_native_matrix_support::storage::matrix(object)? {
                    return stored_cell(c, &matrix, i, j);
                }
            }
            _ => {}
        }
    }
    let index = Value::Tuple(vec![Value::int_u64(i as u64), Value::int_u64(j as u64)]);
    slot::get_item(c, value, &index)
}

/// Retained mutable aliases can shrink during equality callbacks. Let the
/// checked engine indexer raise its normal exception instead of indexing a Vec.
fn stored_cell(
    c: &Ctx<'_>,
    matrix: &bela_core::matrix_data::Matrix,
    i: usize,
    j: usize,
) -> Result<Value> {
    if i < matrix.rows && j < matrix.cols {
        return Ok(Value::Expr(matrix.get(i, j).clone()));
    }
    let e = bela_core::matrix_node::from_matrix(c.core, matrix);
    Ok(Value::Expr(bela_matrices::expressions::matexpr::getitem(
        &e,
        &c.core.integer(num_bigint::BigInt::from(i)),
        &c.core.integer(num_bigint::BigInt::from(j)),
    )?))
}

crate::register_ops! {
    MATRIXEXPR_EQUALS,
    BLOCKMATRIX_EQUALS,
    REPMATRIX_EQUALS,
}

/// `equals(self, other)`
pub static BLOCKMATRIX_EQUALS: Op = Op::method(
    "BlockMatrix.equals",
    "sympy.matrices.expressions.blockmatrix.BlockMatrix.equals",
    "BlockMatrix",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    blockmatrix_equals,
)
.borrow_objects();

fn blockmatrix_equals(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let other = a.value(1);
    if c.truthy(&c.host.rich_compare("==", &this, &other)?)? {
        return Ok(Value::Bool(true));
    }
    let class = Value::Class("sympy.matrices.expressions.blockmatrix.BlockMatrix".into());
    if c.host.instance_of(&other, &class)? {
        let left = c.host.get_attr(&this, "blocks")?;
        let right = c.host.get_attr(&other, "blocks")?;
        if c.truthy(&c.host.rich_compare("==", &left, &right)?)? {
            return Ok(Value::Bool(true));
        }
    }
    if c.host.exports_containers() {
        return crate::object::base::call_super(
            c,
            &this,
            crate::object::base::Base::Named(
                "sympy.matrices.expressions.blockmatrix",
                "BlockMatrix",
            ),
            "equals",
            vec![other],
            vec![],
        );
    }
    if !c.host.instance_of(&this, &class)? {
        return Err(bela_core::Error::Type(format!(
            "super(type, obj): obj (instance of {}) is not an instance or subtype of type (BlockMatrix).",
            c.host.type_name(&this)
        )).into());
    }
    crate::method_dispatch::invoke(c, &MATRIXEXPR_EQUALS, this, vec![other])
}

/// `equals(self, other, failing_expression=False)`
pub static REPMATRIX_EQUALS: Op = Op::method(
    "RepMatrix.equals",
    "sympy.matrices.repmatrix.RepMatrix.equals",
    "RepMatrix",
    &[
        pos("self", Ty::Any),
        pos("other", Ty::Any),
        opt("failing_expression", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    repmatrix_equals,
)
.borrow_objects();

fn repmatrix_equals(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    matrix_equals(c, &a.value(0), &a.value(1), a.value(2))
}
