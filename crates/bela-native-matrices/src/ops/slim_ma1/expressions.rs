//! Matrix-expression policies; algorithms stay in the existing matrices engine.
use super::protocol::{exprs, global, items};
use crate::object::{attr, slot};
use crate::{Ctx, Result, Value};
use bela_core::{Error, Expr};
use bela_matrices::expressions::{self as mx, MatClass, doit, matexpr, ops, slice};

pub fn class(name: &str) -> Result<MatClass> {
    MatClass::from_name(name)
        .ok_or_else(|| Error::InvalidArgument(format!("not a matrix class: {name}")).into())
}

pub fn construct(
    c: &Ctx<'_>,
    name: &str,
    args: &Value,
    evaluate: bool,
    check: bool,
) -> Result<Expr> {
    // Class validation preceded per-entry conversion in the old binding.
    let class = class(name)?;
    Ok(mx::new::construct(
        c.core,
        class,
        exprs(c, args)?,
        mx::new::Options { evaluate, check },
    )?)
}

pub fn assumptions(c: &Ctx<'_>) -> Result<Vec<Expr>> {
    let value = global(
        c,
        "sympy.assumptions.assume",
        "global_assumptions",
        Value::Set(vec![]),
    )?;
    if slot::len(c, &value)? == 0 {
        return Ok(vec![]);
    }
    exprs(c, &value)
}

pub fn method(c: &Ctx<'_>, name: &str, value: &Value) -> Result<Option<Expr>> {
    let global = assumptions(c)?;
    let expression = c.convert(value)?;
    let e = &expression;
    mx::blockcollapse::with_global(&global, || {
        let result = match name {
            "transpose" => doit::transpose(e).map(Some),
            "adjoint" => doit::adjoint(e).map(Some),
            "conjugate" => doit::conjugate(e).map(Some),
            "inverse" => doit::inverse(e).map(Some),
            "trace" => mx::trace::trace(e).map(Some),
            "det" => mx::determinant::det(e).map(Some),
            "as_explicit" => matexpr::as_explicit(e).map(Some),
            "_eval_transpose" => doit::eval_transpose(e),
            "_eval_adjoint" => doit::eval_adjoint(e).map(Some),
            "_eval_conjugate" => doit::eval_conjugate(e).map(Some),
            "_eval_inverse" => doit::eval_inverse(e).map(Some),
            "_eval_trace" => doit::eval_trace(e),
            "_eval_determinant" => doit::eval_determinant(e),
            "neg" => ops::neg(e).map(Some),
            "dotproduct_doit" => mx::dotproduct_doit(e).map(Some),
            "diagonal_length" => mx::diagonal::length(e),
            "trace_rewrite_sum" => mx::trace::rewrite_as_sum(e).map(Some),
            "permutation_rewrite_block_diag" => mx::permutation::rewrite_as_block_diag(e).map(Some),
            "permute_rewrite_matmul" => mx::permutation::permute_rewrite_as_matmul(e).map(Some),
            "trace_normalize" => mx::trace::normalize(e).map(Some),
            "is_shape_symbolic" => {
                return Ok(Some(if matexpr::is_shape_symbolic(e)? {
                    c.core.one()
                } else {
                    c.core.zero()
                }));
            }
            _ => {
                return Err(Error::InvalidArgument(format!("unknown matrix method {name}")).into());
            }
        };
        Ok(result?)
    })
}

pub fn evaluate(
    c: &Ctx<'_>,
    value: &Value,
    deep: bool,
    inv_expand: Option<&Value>,
) -> Result<Expr> {
    let global = assumptions(c)?;
    let expand = match inv_expand {
        Some(v) => !c.host.eq(v, &Value::Bool(false))?,
        None => true,
    };
    let e = c.convert(value)?;
    Ok(doit::with_inv_expand(expand, || {
        mx::blockcollapse::with_global(&global, || doit::doit(&e, deep))
    })?)
}

pub fn binary(c: &Ctx<'_>, name: &str, a: &Value, b: &Value) -> Result<Option<Expr>> {
    let op = ops::Op::from_name(name)
        .ok_or_else(|| Error::InvalidArgument(format!("unknown operator {name}")))?;
    let (Some(a), Some(b)) = (
        c.host.operand_expression(c.core, a)?,
        c.host.operand_expression(c.core, b)?,
    ) else {
        return Ok(None);
    };
    Ok(ops::binary(op, &a, &b)?)
}

fn bound(c: &Ctx<'_>, value: &Value) -> Result<Option<Expr>> {
    if c.host.same_object(value, &Value::None) {
        Ok(None)
    } else {
        c.convert(value).map(Some)
    }
}

pub fn index(c: &Ctx<'_>, values: &Value) -> Result<slice::Index> {
    Ok(match items(c, values)?.as_slice() {
        [i] => slice::Index::Single(c.convert(i)?),
        [a, b, step] => slice::Index::Slice(bound(c, a)?, bound(c, b)?, bound(c, step)?),
        [a, b] => slice::Index::Slice(bound(c, a)?, bound(c, b)?, None),
        _ => return Err(Error::InvalidArgument("bad slice".into()).into()),
    })
}

pub fn associative(c: &Ctx<'_>, args: &Value, evaluate: bool, mul: bool) -> Result<Expr> {
    // Registered immutable layouts avoid boxing each scalar constructor operand.
    // Subclasses and custom iterators never enter this metadata-only profile.
    if let Some(values) = c.host.exact_expr_sequence(args, "Symbol", None)? {
        let xs = values
            .iter()
            .map(|v| c.convert(v))
            .collect::<Result<Vec<_>>>()?;
        return Ok(ops::associative(c.core, xs, false, evaluate, mul)?);
    }
    let values = items(c, args)?;
    let legacy = values.len() == 1
        && c.host
            .operand_expression(c.core, &values[0])
            .is_ok_and(|e| e.is_none())
        && !attr::has(c, &values[0], "is_Matrix").unwrap_or(false);
    let values = if legacy {
        items(c, &values[0])?
    } else {
        values
    };
    let xs = values
        .iter()
        .map(|v| c.host.basic(c.core, v))
        .collect::<Result<Vec<_>>>()?;
    Ok(ops::associative(c.core, xs, legacy, evaluate, mul)?)
}

use crate::op::{Lit, opt, pos};
use crate::{Op, Ty};
pub static NEW: Op = Op::function(
    "_slim_ma1_new",
    "sympy_bela._runtime._mat_new",
    &[
        pos("name", Ty::Str),
        pos("args", Ty::Any),
        opt("evaluate", Ty::Any, Lit::Bool(false)),
        opt("check", Ty::Any, Lit::Bool(true)),
    ],
    Ty::Any,
    |c, a| {
        let evaluate = c.host.strict_bool(&a.value(2), "evaluate")?;
        let check = c.host.strict_bool(&a.value(3), "check")?;
        Ok(Value::Expr(construct(
            c,
            &super::protocol::string(c, &a.value(0))?,
            &a.value(1),
            evaluate,
            check,
        )?))
    },
)
.borrow_objects();
pub static METHOD: Op = Op::function(
    "_slim_ma1_method",
    "sympy_bela._runtime._mat_method",
    &[pos("name", Ty::Str), pos("e", Ty::Any)],
    Ty::Any,
    |c, a| {
        Ok(
            method(c, &super::protocol::string(c, &a.value(0))?, &a.value(1))?
                .map_or(Value::None, Value::Expr),
        )
    },
)
.borrow_objects();
pub static DOIT: Op = Op::function(
    "_slim_ma1_doit",
    "sympy_bela._runtime._mat_doit",
    &[
        pos("e", Ty::Any),
        opt("deep", Ty::Any, Lit::Bool(true)),
        opt("inv_expand", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |c, a| {
        let deep = c.host.strict_bool(&a.value(1), "deep")?;
        let inv = a.value(2);
        Ok(Value::Expr(evaluate(
            c,
            &a.value(0),
            deep,
            (!c.host.same_object(&inv, &Value::None)).then_some(&inv),
        )?))
    },
)
.borrow_objects();
pub static BINARY: Op = Op::function(
    "_slim_ma1_binary",
    "sympy_bela._runtime._mat_binop",
    &[pos("op", Ty::Str), pos("a", Ty::Any), pos("b", Ty::Any)],
    Ty::Any,
    |c, a| {
        Ok(binary(
            c,
            &super::protocol::string(c, &a.value(0))?,
            &a.value(1),
            &a.value(2),
        )?
        .map_or(Value::None, Value::Expr))
    },
)
.borrow_objects();
pub static ASSOCIATIVE: Op = Op::function(
    "_slim_ma1_associative",
    "sympy_bela._runtime._mat_associative",
    &[
        pos("args", Ty::Any),
        pos("evaluate", Ty::Any),
        pos("mul", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        let evaluate = c.host.strict_bool(&a.value(1), "evaluate")?;
        let mul = c.host.strict_bool(&a.value(2), "mul")?;
        Ok(Value::Expr(associative(c, &a.value(0), evaluate, mul)?))
    },
)
.borrow_objects();
pub static SLICE: Op = Op::function(
    "_slim_ma1_slice",
    "sympy_bela._runtime._mat_slice",
    &[
        pos("parent", Ty::Any),
        pos("rows", Ty::Any),
        pos("cols", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        let parent = c.convert(&a.value(0))?;
        let rows = index(c, &a.value(1))?;
        let cols = index(c, &a.value(2))?;
        Ok(Value::Expr(slice::new(c.core, &parent, &rows, &cols)?))
    },
)
.borrow_objects();
pub static BLOCK_RULE: Op = Op::function(
    "_slim_ma1_block_rule",
    "sympy_bela._runtime._block_rule",
    &[
        pos("name", Ty::Str),
        pos("e", Ty::Any),
        pos("global_", Ty::Any),
        opt("other", Ty::Any, Lit::None),
        opt("mat", Ty::Str, Lit::Str("A")),
        opt("generalized", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    |c, a| {
        use bela_matrices::expressions::blockcollapse as bc;
        let generalized = c.host.strict_bool(&a.value(5), "generalized")?;
        let name = super::protocol::string(c, &a.value(0))?;
        let e = c.convert(&a.value(1))?;
        let global = exprs(c, &a.value(2))?;
        let other = a.value(3);
        let other = if c.host.same_object(&other, &Value::None) {
            None
        } else {
            Some(c.convert(&other)?)
        };
        let mat = super::protocol::string(c, &a.value(4))?;
        let result = bc::with_global(&global, || match name.as_str() {
            "block_collapse" => bc::block_collapse(&e),
            "_blockadd" => bc::blockadd(
                &e,
                other
                    .as_ref()
                    .ok_or_else(|| Error::Type("missing matrix operand".into()))?,
            ),
            "_blockmul" => bc::blockmul(
                &e,
                other
                    .as_ref()
                    .ok_or_else(|| Error::Type("missing matrix operand".into()))?,
            ),
            "schur" => bc::schur(&e, &mat, generalized),
            rule => bc::rule_by_name(rule, &e),
        })?;
        Ok(Value::Expr(result))
    },
)
.borrow_objects();
pub static ROUTE_BINARY: Op = Op::function(
    "_slim_ma1_route_binary",
    "sympy_bela._runtime._mat_route_binary",
    &[
        pos("lhs", Ty::Expr),
        pos("rhs", Ty::Expr),
        pos("reflected", Ty::Any),
        pos("name", Ty::Str),
    ],
    Ty::Any,
    |c, a| {
        let reflected = c.host.strict_bool(&a.value(2), "reflected")?;
        let result = ops::matrix_binary(
            &c.convert(&a.value(0))?,
            &c.convert(&a.value(1))?,
            reflected,
            &super::protocol::string(c, &a.value(3))?,
        )?;
        Ok(match result {
            None => Value::None,
            Some(None) => Value::NotImplemented,
            Some(Some(e)) => Value::Expr(e),
        })
    },
)
.borrow_objects();
crate::register_ops! { NEW, METHOD, DOIT, BINARY, ASSOCIATIVE, SLICE, BLOCK_RULE, ROUTE_BINARY }
