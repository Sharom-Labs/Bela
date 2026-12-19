//! T1 set selectors: one owner policy for the existing typed Python codecs
//! and the portable operation table. Held construction remains held.
use crate::Value;
use crate::op::{Lit, Op, Ty, opt, pos};
use bela_sets::prelude::*;
use bela_sets::slim_t1 as policy;

pub static SINGLETON: Op = Op::function(
    "slim_t1_set_singleton",
    "sympy_bela._runtime.slim_t1_set_singleton",
    &[pos("name", Ty::Str)],
    Ty::Expr,
    |c, a| {
        Ok(Value::Expr(policy::singleton(
            c.core,
            &c.string(&a.value(0), "name")?,
        )?))
    },
);
pub static NEW: Op = Op::function(
    "slim_t1_set_new",
    "sympy_bela._runtime.slim_t1_set_new",
    &[
        pos("name", Ty::Str),
        pos("args", Ty::Any),
        opt("evaluate", Ty::Truthy, Lit::Bool(true)),
    ],
    Ty::Expr,
    |c, a| {
        let kind = policy::class(&c.string(&a.value(0), "name")?)?;
        let iterator = crate::object::iter::of(c, &a.value(1))?;
        let mut args = Vec::new();
        while let Some(value) = c.host.next_item(&iterator)? {
            args.push(c.convert(&value)?);
        }
        let evaluate = c.host.strict_bool(&a.value(2), "evaluate")?;
        Ok(Value::Expr(
            c.detached(|| c.core.set_new(kind, args, evaluate))?,
        ))
    },
);
pub static REGION_LIST: Op = Op::function(
    "slim_t1_complex_region_list",
    "sympy_bela._runtime.slim_t1_complex_region_list",
    &[pos("op", Ty::Str), pos("s", Ty::Basic)],
    Ty::Any,
    |c, a| {
        let op = c.string(&a.value(0), "op")?;
        let value = a.expr(c, 1)?;
        Ok(Value::List(
            policy::complex_region_operation(&op)?(c.core, &value)?
                .into_iter()
                .map(Value::Expr)
                .collect(),
        ))
    },
);
pub static ORDINAL_TERM: Op = Op::function(
    "slim_t1_ordinal_term",
    "sympy_bela._runtime.slim_t1_ordinal_term",
    &[pos("which", Ty::Str), pos("o", Ty::Basic)],
    Ty::Expr,
    |c, a| {
        Ok(Value::Expr(policy::ordinal_term(
            c.core,
            &c.string(&a.value(0), "which")?,
            &a.expr(c, 1)?,
        )?))
    },
);
pub static ORDINAL_IS: Op = Op::function(
    "slim_t1_ordinal_is",
    "sympy_bela._runtime.slim_t1_ordinal_is",
    &[pos("which", Ty::Str), pos("o", Ty::Basic)],
    Ty::Any,
    |c, a| {
        Ok(Value::Bool(policy::ordinal_is(
            c.core,
            &c.string(&a.value(0), "which")?,
            &a.expr(c, 1)?,
        )))
    },
);
pub static SETEXPR: Op = Op::function(
    "slim_t1_setexpr_op",
    "sympy_bela._runtime.slim_t1_setexpr_op",
    &[pos("op", Ty::Str), pos("x", Ty::Basic), pos("y", Ty::Basic)],
    Ty::Expr,
    |c, a| {
        let op = policy::set_operation(&c.string(&a.value(0), "op")?)?;
        let (x, y) = (a.expr(c, 1)?, a.expr(c, 2)?);
        Ok(Value::Expr(
            c.detached(|| c.core.setexpr_apply(op, &x, &y))?,
        ))
    },
);
pub static UNIQUE_SYMBOL: Op = Op::function(
    "slim_t1_uniquely_named_symbol",
    "sympy_bela._runtime.slim_t1_uniquely_named_symbol",
    &[pos("sym", Ty::Basic), pos("expr", Ty::Basic)],
    Ty::Expr,
    |c, a| {
        Ok(Value::Expr(policy::uniquely_named_symbol(
            c.core,
            &a.expr(c, 0)?,
            &a.expr(c, 1)?,
        )?))
    },
);
crate::register_ops! { SINGLETON, NEW, REGION_LIST, ORDINAL_TERM, ORDINAL_IS, SETEXPR, UNIQUE_SYMBOL }
