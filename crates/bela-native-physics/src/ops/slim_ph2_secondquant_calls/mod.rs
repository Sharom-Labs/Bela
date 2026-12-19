//! Shared secondquant methods; no Python-side algorithm or state authority.
use super::slim_ph2_secondquant::exprs;
use crate::op::{Lit, Ty, opt, pos, varargs};
use crate::{Op, Value};
use num_traits::ToPrimitive;
use bela_core::Error;
use bela_physics::{
    prelude::*,
    secondquant::{self as sq, WicksOpts},
};
fn unsigned(c: &crate::Ctx<'_>, value: &Value) -> crate::Result<usize> {
    let value = c.host.index_integer(value)?.to_big();
    value.to_usize().ok_or_else(|| {
        Error::Overflow(if value.sign() == num_bigint::Sign::Minus {
            "can't convert negative int to unsigned".into()
        } else {
            "int too big to convert".into()
        })
        .into()
    })
}

pub static DAGGER: Op = Op::function(
    "_sq_dagger_eval",
    "sympy_bela._runtime._sq_dagger_eval",
    &[pos("arg", Ty::Any)],
    Ty::Any,
    |c, a| {
        Ok(c.core
            .sq_dagger_eval(&c.sympify_expr(&a.value(0))?)?
            .map(Value::Expr)
            .unwrap_or(Value::None))
    },
);
pub static COMMUTATOR: Op = Op::function(
    "_sq_commutator_eval",
    "sympy_bela._runtime._sq_commutator_eval",
    &[pos("a", Ty::Any), pos("b", Ty::Any)],
    Ty::Any,
    |c, a| {
        Ok(c.core
            .sq_commutator_eval(
                &c.strict_sympify(&a.value(0))?,
                &c.strict_sympify(&a.value(1))?,
            )?
            .map(Value::Expr)
            .unwrap_or(Value::None))
    },
);
pub static SORT: Op = Op::function(
    "_sq_sort_anticommuting",
    "sympy_bela._runtime._sq_sort_anticommuting",
    &[pos("string1", Ty::Any), pos("by_index", Ty::Any)],
    Ty::Any,
    |c, a| {
        let by_index = c.host.strict_bool(&a.value(1), "by_index")?;
        let items = exprs(c, &a.value(0))?;
        let result = if by_index {
            sq::sort_anticommuting(&items, |e| Some(sq::index_key(e)))
        } else {
            sq::sort_anticommuting(&items, sq::operator_key)
        }?;
        Ok(Value::Tuple(vec![
            Value::List(result.0.into_iter().map(Value::Expr).collect()),
            Value::int(result.1 as i64),
        ]))
    },
);
pub static APPLY: Op = Op::function(
    "_sq_apply_operator",
    "sympy_bela._runtime._sq_apply_operator",
    &[pos("op", Ty::Any), pos("state", Ty::Any)],
    Ty::Any,
    |c, a| {
        Ok(Value::Expr(c.core.sq_apply_operator(
            &c.convert(&a.value(0))?,
            &c.sympify_expr(&a.value(1))?,
        )?))
    },
);
pub static STATE: Op = Op::function(
    "_sq_state",
    "sympy_bela._runtime._sq_state",
    &[
        pos("state", Ty::Any),
        pos("name", Ty::Str),
        pos("i", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        let state = c.convert(&a.value(0))?;
        let index = c.sympify_expr(&a.value(2))?;
        Ok(Value::Expr(match c.string(&a.value(1), "name")?.as_str() {
            "up" => c.core.sq_up(&state, &index),
            "down" => c.core.sq_down(&state, &index),
            _ => c.core.sq_state_item(&state, &index),
        }?))
    },
);
pub static TEXT: Op = Op::function(
    "_sq_text",
    "sympy_bela._runtime._sq_text",
    &[pos("e", Ty::Any), pos("repr", Ty::Any)],
    Ty::Any,
    |c, a| {
        let repr = c.host.strict_bool(&a.value(1), "repr")?;
        Ok(c.core
            .sq_text(&c.convert(&a.value(0))?, repr)?
            .map(|s| Value::str(&s))
            .unwrap_or(Value::None))
    },
);
pub static CALL: Op = Op::function(
    "_sq_call",
    "sympy_bela._runtime._sq_call",
    &[pos("name", Ty::Str), varargs("args", Ty::Any)],
    Ty::Any,
    |c, a| {
        let arg = |i: usize| {
            a.varargs
                .get(i)
                .ok_or_else(|| Error::Index("tuple index out of range".into()))
        };
        let expr = |i| c.sympify_expr(arg(i)?);
        let result = match c.string(&a.value(0), "name")?.as_str() {
            "inner_product" => c.core.sq_inner_product(&expr(0)?, &expr(1)?),
            "bra_mul" => c.core.sq_mul(&expr(0)?, &expr(1)?),
            "simplify_index_permutations" => {
                let perms = exprs(c, arg(1)?)?;
                c.core.sq_simplify_index_permutations(&expr(0)?, &perms)
            }
            "matrix_rep" => {
                let basis = exprs(c, arg(1)?)?;
                c.core.sq_matrix_rep_matrix(&expr(0)?, &basis)
            }
            "get_subNO" => {
                let i = unsigned(c, arg(1)?)?;
                c.core.sq_get_sub_no(&expr(0)?, i)
            }
            "remove_brackets" => {
                return Ok(c
                    .core
                    .sq_remove_brackets(&expr(0)?)?
                    .map(Value::Expr)
                    .unwrap_or(Value::None));
            }
            "doit" => {
                let wicks = c.truthy(arg(1)?)?;
                let remove = c.truthy(arg(2)?)?;
                c.core.sq_doit_hinted(&expr(0)?, wicks, remove)
            }
            name => return Err(Error::InvalidArgument(name.to_owned()).into()),
        }?;
        Ok(Value::Expr(result))
    },
);
pub static NO_ITER: Op = Op::function(
    "_sq_no_iter",
    "sympy_bela._runtime._sq_no_iter",
    &[pos("no", Ty::Any), pos("creators", Ty::Any)],
    Ty::Any,
    |c, a| {
        let e = c.convert(&a.value(0))?;
        let values = if c.host.strict_bool(&a.value(1), "flag")? {
            c.core.sq_iter_q_creators(&e)
        } else {
            c.core.sq_iter_q_annihilators(&e)
        };
        Ok(Value::List(
            values.into_iter().map(|i| Value::int(i as i64)).collect(),
        ))
    },
);
pub static WICKS: Op = Op::function(
    "_sq_wicks",
    "sympy_bela._runtime._sq_wicks",
    &[
        pos("e", Ty::Any),
        opt("simplify_kronecker_deltas", Ty::Any, Lit::Bool(false)),
        opt("expand", Ty::Any, Lit::Bool(true)),
        opt("simplify_dummies", Ty::Any, Lit::Bool(false)),
        opt("keep_only_fully_contracted", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    |c, a| {
        let opts = WicksOpts {
            simplify_kronecker_deltas: c.host.strict_bool(&a.value(1), "flag")?,
            expand: c.host.strict_bool(&a.value(2), "flag")?,
            simplify_dummies: c.host.strict_bool(&a.value(3), "flag")?,
            keep_only_fully_contracted: c.host.strict_bool(&a.value(4), "flag")?,
        };
        Ok(Value::Expr(
            c.core.sq_wicks(&c.sympify_expr(&a.value(0))?, opts)?,
        ))
    },
);
pub static DUMMIES: Op = Op::function(
    "_sq_ordered_dummies",
    "sympy_bela._runtime._sq_ordered_dummies",
    &[pos("mul", Ty::Any)],
    Ty::Any,
    |c, a| {
        Ok(Value::List(
            c.core
                .sq_ordered_dummies(&c.sympify_expr(&a.value(0))?)?
                .into_iter()
                .map(Value::Expr)
                .collect(),
        ))
    },
);
pub static BASIS: Op = Op::function(
    "_sq_basis",
    "sympy_bela._runtime._sq_basis",
    &[
        pos("fixed", Ty::Any),
        pos("a", Ty::Any),
        opt("b", Ty::Any, Lit::Int(0)),
    ],
    Ty::Any,
    |c, a| {
        let first = unsigned(c, &a.value(1))?;
        let second = unsigned(c, &a.value(2))?;
        let states = if c.host.strict_bool(&a.value(0), "flag")? {
            c.core.sq_fixed_bosonic_basis(first, second)
        } else {
            c.core.sq_var_bosonic_basis(first)
        };
        Ok(Value::List(states.into_iter().map(Value::Expr).collect()))
    },
);
crate::register_ops! { DAGGER, COMMUTATOR, SORT, APPLY, STATE, TEXT, CALL, NO_ITER, WICKS, DUMMIES, BASIS, }
