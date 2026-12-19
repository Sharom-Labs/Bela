//! T1 predicate selection, relation metadata and unknown-fact policy.
use crate::Value;
use crate::op::{Op, Ty, pos};
use bela_assumptions::slim_t1 as policy;

pub static PREDICATE: Op = Op::function(
    "slim_t1_predicate",
    "sympy_bela._runtime.slim_t1_predicate",
    &[pos("name", Ty::Str)],
    Ty::Expr,
    |c, a| {
        Ok(Value::Expr(c.core.predicate(policy::predicate(
            &c.string(&a.value(0), "name")?,
        )?)))
    },
);
pub static RELATION_INFO: Op = Op::function(
    "slim_t1_relation_info",
    "sympy_bela._runtime.slim_t1_relation_info",
    &[pos("name", Ty::Str)],
    Ty::Any,
    |c, a| {
        let (reflexive, symmetric, reversed, negated) =
            policy::relation_info(&c.string(&a.value(0), "name")?)?;
        let boolean = |v: Option<bool>| v.map(Value::Bool).unwrap_or(Value::None);
        let name = |v: Option<&str>| v.map(Value::str).unwrap_or(Value::None);
        Ok(Value::Tuple(vec![
            boolean(reflexive),
            boolean(symmetric),
            name(reversed),
            name(negated),
        ]))
    },
);
pub static WRAPPED_FACT: Op = Op::function(
    "slim_t1_wrapped_fact",
    "sympy_bela._runtime.slim_t1_wrapped_fact",
    &[
        pos("e", Ty::Basic),
        pos("fact", Ty::Str),
        pos("assumptions", Ty::Basic),
        pos("global_", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        let e = a.expr(c, 0)?;
        let fact = c.string(&a.value(1), "fact")?;
        let assumptions = a.expr(c, 2)?;
        let global = crate::object::iter::items(c, &a.value(3))?
            .iter()
            .map(|v| c.convert(v))
            .collect::<crate::Result<Vec<_>>>()?;
        use bela_assumptions::prelude::RelationalContext as _;
        let value = policy::fact_named(&fact)
            .map(|fact| c.core.wrapped_fact(&e, fact, Some(&assumptions), &global))
            .transpose()?
            .flatten();
        Ok(value.map(Value::Bool).unwrap_or(Value::None))
    },
);
pub static COMPARE: Op = Op::function(
    "slim_t1_compare_assuming",
    "sympy_bela._runtime.slim_t1_compare_assuming",
    &[
        pos("ge", Ty::Any),
        pos("lhs", Ty::Basic),
        pos("rhs", Ty::Basic),
        pos("assumptions", Ty::Basic),
        pos("global_", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        let ge = c.host.strict_bool(&a.value(0), "ge")?;
        let lhs = a.expr(c, 1)?;
        let rhs = a.expr(c, 2)?;
        let assumptions = a.opt_expr(c, 3)?;
        let global = crate::object::iter::items(c, &a.value(4))?
            .iter()
            .map(|v| c.convert(v))
            .collect::<crate::Result<Vec<_>>>()?;
        Ok(
            policy::compare(c.core, ge, &lhs, &rhs, assumptions.as_ref(), &global)?
                .map(Value::Bool)
                .unwrap_or(Value::None),
        )
    },
);
crate::register_ops! { PREDICATE, RELATION_INFO, WRAPPED_FACT, COMPARE }
