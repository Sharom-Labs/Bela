//! Remaining explicit-matrix methods composed from shared engine operations.
use bela_matrix::prelude::RootContext as _;
#[allow(unused_imports)]
use bela_matrix::prelude::*;
#[allow(unused_imports)]
use bela_native_polys::ValueExt as _;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use bela_core::Error;
use bela_core::matrix_data::MatrixError;
use bela_polys::domain::Dom;

use super::{call_method, matrix_of, of, recv, same};
use crate::{
    MatrixClass,
    bind::Args,
    context::Ctx,
    error::{NativeError, Result},
    op::{Lit, Op, Ty, opt, pos},
    value::Value,
};

macro_rules! method {
    ($stat:ident, $class:literal, $module:literal, $name:literal, $params:expr, $kernel:expr) => {
        pub static $stat: Op = Op::method(
            concat!($class, ".", $name),
            concat!("sympy.matrices.", $module, ".", $class, ".", $name),
            $class,
            $params,
            Ty::Any,
            $kernel,
        )
        .borrow_objects();
    };
}
const SELF: crate::op::Param = pos("self", Ty::Matrix);
const DELTA: crate::op::Param = opt("delta", Ty::Any, Lit::Float(0.75));
const SOLVE: &[crate::op::Param] = &[
    SELF,
    pos("rhs", Ty::Any),
    opt("method", Ty::Any, Lit::Str("LDL")),
];

method!(
    REP_LLL,
    "RepMatrix",
    "repmatrix",
    "lll",
    &[SELF, DELTA],
    |ctx, a| lll(ctx, a, false)
);
method!(
    REP_LLL_TRANSFORM,
    "RepMatrix",
    "repmatrix",
    "lll_transform",
    &[SELF, DELTA],
    |ctx, a| lll(ctx, a, true)
);
method!(
    SPARSE_SOLVE,
    "SparseRepMatrix",
    "sparse",
    "solve",
    SOLVE,
    solve
);
method!(
    SPARSE_SOLVE_LEAST_SQUARES,
    "SparseRepMatrix",
    "sparse",
    "solve_least_squares",
    SOLVE,
    least_squares
);
method!(
    SPARSE_SCALAR_MULTIPLY,
    "SparseRepMatrix",
    "sparse",
    "scalar_multiply",
    &[SELF, pos("scalar", Ty::Any)],
    scalar_multiply
);
method!(
    MATRIX_ADD,
    "MatrixBase",
    "matrixbase",
    "add",
    &[SELF, pos("b", Ty::Any)],
    add
);

pub static DOTPRODSIMP: Op = Op::function(
    "dotprodsimp",
    "sympy.simplify.simplify.dotprodsimp",
    &[
        pos("expr", Ty::Any),
        opt("withsimp", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    |ctx, a| {
        let given = a.value(0);
        let (result, simplified) = match ctx.host.basic_expr(&given)? {
            Some(expr) => {
                let (result, simplified) = ctx.core.dotprodsimp_with(&expr);
                (
                    if result == expr {
                        given
                    } else {
                        Value::Expr(result)
                    },
                    simplified,
                )
            }
            None => (given, false),
        };
        Ok(if a.truthy(ctx, 1)? {
            Value::Tuple(vec![result, Value::Bool(simplified)])
        } else {
            result
        })
    },
)
.borrow_objects();

fn lll(ctx: &Ctx<'_>, a: &Args, transform: bool) -> Result<Value> {
    use crate::ops::polys::{dm_algos as algos, domainmatrix as dm};
    // RepMatrix uses strict sympification followed by QQ.from_sympy, not
    // DomainMatrix's more permissive QQ.convert input protocol.
    let delta = crate::elements::from_sympy(ctx, &ctx.strict_sympify(&a.value(1))?, &Dom::QQ)?;
    let delta = Value::element(&Dom::QQ, delta);
    let matrix = super::run_op(ctx, &dm::TO_DM, vec![a.value(0)], vec![])?;
    if let Some(rep) = bela_native_polys::models::transport::domain_matrix(&(&matrix))
        && matches!(rep.dom(), Dom::RR(_))
    {
        let dense = rep.to_dense();
        for c in dense.a.iter().flatten() {
            let e = ctx.core.domain_to_sympy(c, &dense.dom);
            crate::elements::from_sympy(ctx, &e, &Dom::ZZ)?;
        }
    }
    let matrix = call_method(
        ctx,
        &dm::CONVERT_TO,
        matrix,
        vec![Value::Domain(Dom::ZZ)],
        vec![],
    )?;
    let op = if transform {
        &algos::LLL_TRANSFORM
    } else {
        &algos::LLL_
    };
    let reduced = call_method(ctx, op, matrix, vec![], vec![("delta", delta)])?;
    if transform {
        let Value::Tuple(values) = reduced else {
            return Err(NativeError::Core(Error::Type(
                "expected reduced basis and transform".into(),
            )));
        };
        Ok(Value::Tuple(
            values
                .into_iter()
                .map(|v| from_rep(ctx, &a.value(0), v))
                .collect::<Result<_>>()?,
        ))
    } else {
        from_rep(ctx, &a.value(0), reduced)
    }
}

fn from_rep(ctx: &Ctx<'_>, owner: &Value, value: Value) -> Result<Value> {
    if ctx.host.has_attr(owner, "_fromrep") {
        return ctx.host.call_method(owner, "_fromrep", vec![value], vec![]);
    }
    let value = call_method(
        ctx,
        &crate::ops::polys::domainmatrix::TO_MATRIX,
        value,
        vec![],
        vec![],
    )?;
    Ok(same(matrix_of(ctx, &value)?))
}

fn product(ctx: &Ctx<'_>, left: Value, right: Value) -> Result<Value> {
    if ctx.host.overrides(&left, "multiply") {
        return ctx.host.call_method(&left, "multiply", vec![right], vec![]);
    }
    let (a, b) = (matrix_of(ctx, &left)?, matrix_of(ctx, &right)?);
    if a.cols != b.rows {
        return Err(crate::error::transport(MatrixError::Shape(format!(
            "Matrix size mismatch: ({}, {}) * ({}, {}).",
            a.rows, a.cols, b.rows, b.cols
        ))));
    }
    Ok(same(ctx.core.matrix_multiply(&a, &b, None)))
}

fn inverse(ctx: &Ctx<'_>, matrix: Value, method: Value) -> Result<Value> {
    call_method(ctx, &super::INV, matrix, vec![], vec![("method", method)])
}

fn solve(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let receiver = a.value(0);
    let (square, under) = if matches!(receiver, Value::Foreign(_)) {
        let square = ctx.truthy(&ctx.host.get_attr(&receiver, "is_square")?)?;
        let under = if square {
            false
        } else {
            let rows = ctx.index(&ctx.host.get_attr(&receiver, "rows")?, "rows")?;
            let cols = ctx.index(&ctx.host.get_attr(&receiver, "cols")?, "cols")?;
            // SymPy falls through when an overridden is_square is false
            // despite equal dimensions.
            if rows == cols {
                return Ok(Value::None);
            }
            rows < cols
        };
        (square, under)
    } else {
        let matrix = recv(ctx, a)?;
        (matrix.rows == matrix.cols, matrix.rows < matrix.cols)
    };
    if !square {
        return Err(NativeError::Core(Error::InvalidArgument(if under {
            "Under-determined system.".into()
        } else {
            "For over-determined system, M, having more rows than columns, try M.solve_least_squares(rhs).".into()
        })));
    }
    product(ctx, inverse(ctx, a.value(0), a.value(2))?, a.value(1))
}

fn operator_product(ctx: &Ctx<'_>, left: Value, right: Value) -> Result<Value> {
    if let Some(value) = ctx.host.binary_operator("*", &left, &right)? {
        return Ok(value);
    }
    product(ctx, left, right)
}

fn least_squares(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let receiver = a.value(0);
    let t = if matches!(receiver, Value::Foreign(_)) {
        ctx.host.get_attr(&receiver, "T")?
    } else {
        call_method(ctx, &super::TRANSPOSE, receiver.clone(), vec![], vec![])?
    };
    let gram = operator_product(ctx, t.clone(), receiver)?;
    let inv = inverse(ctx, gram, a.value(2))?;
    let left = operator_product(ctx, inv, t)?;
    operator_product(ctx, left, a.value(1))
}

fn scalar_multiply(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    if let Some(v) = ctx.host.binary_operator("*", &a.value(1), &a.value(0))? {
        return Ok(v);
    }
    let m = recv(ctx, a)?;
    if matches!(a.value(1), Value::Bool(_)) {
        if m.data.is_empty() {
            return Ok(same(m));
        }
        return Err(NativeError::Core(Error::Type(
            "unsupported operand type(s) for *: 'bool' and 'MutableSparseMatrix'".into(),
        )));
    }
    let scalar = a.expr(ctx, 1)?;
    if !m.data.is_empty()
        && matches!(scalar.node(), bela_core::Node::Special(value) if value.is_boolean())
    {
        return Err(NativeError::Core(Error::Type(
            "BooleanAtom not allowed in this context.".into(),
        )));
    }
    Ok(same(ctx.core.matrix_scalar_mul(&m, &scalar, true)))
}

fn add(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    if let Some(v) = ctx.host.binary_operator("+", &a.value(0), &a.value(1))? {
        return Ok(v);
    }
    let (left, right) = (recv(ctx, a)?, matrix_of(ctx, &a.value(1))?);
    if (left.rows, left.cols) != (right.rows, right.cols) {
        return Err(crate::error::transport(MatrixError::Shape(format!(
            "Matrix size mismatch: ({}, {}) + ({}, {}).",
            left.rows, left.cols, right.rows, right.cols
        ))));
    }
    Ok(of(
        ctx.core.matrix_add(&left, &right),
        MatrixClass::Receiver,
    ))
}
