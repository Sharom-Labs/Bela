//! Dense binding policies, keeping all arithmetic in bela-matrix.
use super::protocol::{flat, flat_value, matrix_error, string};
use crate::op::{Lit, opt, pos};
use crate::{Ctx, Op, Result, Ty, Value, matrix_support};
use bela_core::matrix_data::{EntryDomain, Matrix, MatrixStorage};
use bela_core::{Error, Integer, Node};
use bela_matrix::prelude::*;
use bela_matrix::{EigenPart, PowMethod};

pub static ADD: Op = Op::function(
    "_slim_ma1_add",
    "sympy_bela._runtime._mat_add",
    &[pos("a", Ty::Any), pos("b", Ty::Any)],
    Ty::Any,
    |c, args| {
        let (a, b) = (args.value(0), args.value(1));
        if matrix_support::is_matrix_base(c, &a) && matrix_support::is_matrix_base(c, &b) {
            return add_storage(c, &a, &b);
        }
        Ok(flat_value(c.core.matrix_add(&flat(c, &a)?, &flat(c, &b)?)))
    },
);
// Built-in mutable dense matrices can keep numeric entries on the engine
// side. Snapshot under the locks, then add without holding any lock. In
// particular self-addition must not acquire the same storage lock twice.
fn add_storage(c: &Ctx<'_>, a: &Value, b: &Value) -> Result<Value> {
    let snapshot = |value: &Value| -> Result<Option<Matrix>> {
        let matrix = matrix_support::matrix_of(c, value)?;
        Ok((EntryDomain::for_matrix(&matrix) != EntryDomain::Expression).then_some(matrix))
    };
    let Some(left) = snapshot(a)? else {
        return Ok(Value::None);
    };
    let right = if c.host.same_object(a, b) {
        None
    } else {
        let Some(matrix) = snapshot(b)? else {
            return Ok(Value::None);
        };
        Some(matrix)
    };
    let right = right.as_ref().unwrap_or(&left);
    if (left.rows, left.cols) != (right.rows, right.cols) {
        return Err(Error::Shape(format!(
            "Matrix size mismatch: ({}, {}) + ({}, {}).",
            left.rows, left.cols, right.rows, right.cols
        ))
        .into());
    }
    let sum = c.core.matrix_add(&left, right);
    Ok(Value::Shared(
        crate::shared::Shared::new("MutableDenseMatrix", MatrixStorage::new(sum, true)).object(),
    ))
}

pub static SUB: Op = Op::function(
    "_slim_ma1_sub",
    "sympy_bela._runtime._mat_sub",
    &[pos("a", Ty::Any), pos("b", Ty::Any)],
    Ty::Any,
    |c, a| {
        Ok(flat_value(c.core.matrix_sub(
            &flat(c, &a.value(0))?,
            &flat(c, &a.value(1))?,
        )))
    },
);
pub static MUL: Op = Op::function(
    "_slim_ma1_mul",
    "sympy_bela._runtime._mat_mul",
    &[
        pos("a", Ty::Any),
        pos("b", Ty::Any),
        opt("dotprodsimp", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |c, a| {
        let flag = a.value(2);
        let flag = if c.host.same_object(&flag, &Value::None) {
            None
        } else {
            Some(c.host.strict_bool(&flag, "dotprodsimp")?)
        };
        let (left, right) = (flat(c, &a.value(0))?, flat(c, &a.value(1))?);
        let core = c.core;
        Ok(flat_value(
            c.detached_value(|| core.matrix_multiply(&left, &right, flag))?,
        ))
    },
)
.borrow_objects();
pub static SCALAR: Op = Op::function(
    "_slim_ma1_scalar_mul",
    "sympy_bela._runtime._mat_scalar_mul",
    &[
        pos("a", Ty::Any),
        pos("s", Ty::Any),
        pos("reverse", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        let reverse = c.host.strict_bool(&a.value(2), "reverse")?;
        let matrix = flat(c, &a.value(0))?;
        let scalar = c.convert(&a.value(1))?;
        if !matrix.data.is_empty() && matches!(scalar.node(),Node::Special(v) if v.is_boolean()) {
            return Err(Error::Type("BooleanAtom not allowed in this context.".into()).into());
        }
        Ok(flat_value(
            c.core.matrix_scalar_mul(&matrix, &scalar, reverse),
        ))
    },
)
.borrow_objects();
pub static POW: Op = Op::function(
    "_slim_ma1_pow",
    "sympy_bela._runtime._mat_pow",
    &[pos("a", Ty::Any), pos("n", Ty::Int), pos("method", Ty::Str)],
    Ty::Any,
    |c, a| {
        let matrix = flat(c, &a.value(0))?;
        let n = Integer::from_big(c.index_big(&a.value(1), "n")?);
        let method = match string(c, &a.value(2))?.as_str() {
            "multiply" => PowMethod::Multiply,
            "mulsimp" => PowMethod::MulSimp,
            _ => PowMethod::Auto,
        };
        let core = c.core;
        Ok(flat_value(
            c.detached(|| core.matrix_pow(&matrix, &n, method))
                .map_err(matrix_error)?,
        ))
    },
);
pub static EIGEN: Op = Op::function(
    "_slim_ma1_eigenvects_dom",
    "sympy_bela._runtime._mat_eigenvects_dom",
    &[pos("a", Ty::Any)],
    Ty::Any,
    |c, a| {
        let matrix = flat(c, &a.value(0))?;
        let core = c.core;
        let parts = c
            .detached(|| core.matrix_eigenvects_dom(&matrix))
            .map_err(matrix_error)?
            .ok_or_else(|| Error::Unsupported("eigenvects over EX".into()))?;
        Ok(Value::List(
            parts
                .into_iter()
                .map(|part| {
                    let (rational, value, symbol, multiplicity, basis) = match part {
                        EigenPart::Rational {
                            value,
                            multiplicity,
                            basis,
                        } => (true, value, Value::None, multiplicity, basis),
                        EigenPart::Algebraic {
                            minpoly,
                            symbol,
                            multiplicity,
                            basis,
                            ..
                        } => (false, minpoly, Value::Expr(symbol), multiplicity, basis),
                    };
                    Value::Tuple(vec![
                        Value::Bool(rational),
                        Value::Expr(value),
                        symbol,
                        Value::int_u64(multiplicity as u64),
                        Value::List(
                            basis
                                .into_iter()
                                .map(|row| Value::List(row.into_iter().map(Value::Expr).collect()))
                                .collect(),
                        ),
                    ])
                })
                .collect(),
        ))
    },
);
pub static DOTPRODSIMP: Op = Op::function(
    "_slim_ma1_dotprodsimp",
    "sympy_bela._runtime._dotprodsimp",
    &[
        pos("x", Ty::Any),
        opt("withsimp", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    |c, a| {
        let with = c.host.strict_bool(&a.value(1), "withsimp")?;
        let (e, simplified) = c.core.dotprodsimp_with(&c.convert(&a.value(0))?);
        let e = Value::Expr(e);
        Ok(if with {
            Value::Tuple(vec![e, Value::Bool(simplified)])
        } else {
            e
        })
    },
)
.borrow_objects();
pub static EXPAND_ZERO: Op = Op::function(
    "_slim_ma1_expand_zero",
    "sympy_bela._runtime._mat_expand_zero",
    &[pos("x", Ty::Any)],
    Ty::Any,
    |c, a| {
        Ok(Value::Bool(
            c.core.zero_test(
                bela_core::matrix_data::ZeroTest::ExpandMul,
                &c.convert(&a.value(0))?,
            ) == Some(true),
        ))
    },
)
.borrow_objects();
pub static GET_STATE: Op = Op::function(
    "_slim_ma1_get_dotprodsimp",
    "sympy_bela._runtime._get_dotprodsimp",
    &[],
    Ty::Any,
    |_, _| Ok(bela_matrix::dotprodsimp_state().map_or(Value::None, Value::Bool)),
);
pub static SET_STATE: Op = Op::function(
    "_slim_ma1_set_dotprodsimp",
    "sympy_bela._runtime._set_dotprodsimp",
    &[pos("state", Ty::Any)],
    Ty::Any,
    |c, a| {
        let value = a.value(0);
        let state = if c.host.same_object(&value, &Value::None) {
            None
        } else {
            Some(c.host.strict_bool(&value, "state")?)
        };
        bela_matrix::set_dotprodsimp_state(state);
        Ok(Value::None)
    },
)
.borrow_objects();
crate::register_ops! { ADD,SUB,MUL,SCALAR,POW,EIGEN,DOTPRODSIMP,EXPAND_ZERO,GET_STATE,SET_STATE }
