//! Core wrappers and the summation zeta recognizer, over existing shared kernels.
use crate::{
    Value,
    bind::bind,
    error::Result,
    op::{Lit, Op, Ty, opt, pos},
};
#[allow(unused_imports)]
use bela_concrete::prelude::*;
use bela_core::Error;

static FACTORRAT: crate::operation_ref::OperationRef =
    crate::operation_ref::OperationRef::new("factorrat");

pub static RAT_FACTORS: Op = Op::method(
    "Rational.factors",
    "sympy.core.numbers.Rational.factors",
    "Rational",
    &[
        pos("self", Ty::Basic),
        opt("limit", Ty::Any, Lit::None),
        opt("use_trial", Ty::Any, Lit::Bool(true)),
        opt("use_rho", Ty::Any, Lit::Bool(false)),
        opt("use_pm1", Ty::Any, Lit::Bool(false)),
        opt("verbose", Ty::Any, Lit::Bool(false)),
        opt("visual", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    |c, a| {
        let op = &FACTORRAT;
        // SymPy intentionally ignores this wrapper's visual flag.
        op.run(
            c,
            &bind::<String>(op, (0..6).map(|i| a.value(i)).collect(), vec![])?,
        )
    },
);
pub static SUM_ZETA: Op = Op::method(
    "Sum.eval_zeta_function",
    "sympy.concrete.summations.Sum.eval_zeta_function",
    "Sum",
    &[
        pos("self", Ty::Basic),
        pos("f", Ty::Any),
        pos("limits", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        let e = a.basic(c, 0)?;
        let input = a.value(2);
        let limits = match &input {
            Value::Tuple(xs) | Value::List(xs) => xs.clone(),
            _ => c.host.iter_items(&input, false)?.ok_or_else(|| {
                Error::Type(format!(
                    "cannot unpack non-iterable {} object",
                    c.host.type_name(&input)
                ))
            })?,
        };
        if limits.len() != 3 {
            return Err(Error::InvalidArgument(if limits.len() > 3 {
                "too many values to unpack (expected 3)".into()
            } else {
                format!(
                    "not enough values to unpack (expected 3, got {})",
                    limits.len()
                )
            })
            .into());
        }
        let Value::Expr(lower) = &limits[1] else {
            return Err(Error::Attribute(format!(
                "'{}' object has no attribute 'is_comparable'",
                c.host.type_name(&limits[1])
            ))
            .into());
        };
        if bela_core::is_comparable(lower) {
            if !matches!(limits[2], Value::Expr(_)) {
                return Err(Error::Attribute(format!(
                    "'{}' object has no attribute 'is_comparable'",
                    c.host.type_name(&limits[2])
                ))
                .into());
            }
        } else if !matches!(&limits[2],Value::Expr(e) if matches!(e.node(),bela_core::Node::Special(bela_core::Special::Infinity)))
        {
            return Ok(Value::None);
        }
        if !matches!(a.value(1), Value::Expr(_)) {
            let upper_inf = matches!(&limits[2],Value::Expr(e) if matches!(e.node(),bela_core::Node::Special(bela_core::Special::Infinity)));
            let reverses_to_inf = matches!(
                lower.node(),
                bela_core::Node::Special(bela_core::Special::Infinity)
            ) && matches!(&limits[2],Value::Expr(e) if bela_core::is_comparable(e));
            if !upper_inf && !reverses_to_inf {
                return Ok(Value::None);
            }
            return Err(Error::Attribute(format!(
                "'{}' object has no attribute 'match'",
                c.host.type_name(&a.value(1))
            ))
            .into());
        }
        let args = limits
            .iter()
            .map(|v| c.sympify_expr(v))
            .collect::<Result<Vec<_>>>()?;
        Ok(c.core
            .eval_zeta_function(&e, &a.expr(c, 1)?, &args[0], &args[1], &args[2])?
            .map_or(Value::None, Value::Expr))
    },
);

pub static ONE_FACTORS: Op = Op::method(
    "One.factors",
    "sympy.core.numbers.One.factors",
    "One",
    &[
        opt("limit", Ty::Any, Lit::None),
        opt("use_trial", Ty::Any, Lit::Bool(true)),
        opt("use_rho", Ty::Any, Lit::Bool(false)),
        opt("use_pm1", Ty::Any, Lit::Bool(false)),
        opt("verbose", Ty::Any, Lit::Bool(false)),
        opt("visual", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    |c, a| {
        Ok(if a.truthy(c, 5)? {
            Value::Expr(c.core.one())
        } else {
            Value::Dict(vec![])
        })
    },
)
.staticmethod();

macro_rules! infinity_evalf {
    ($op:ident,$name:literal,$key:literal,$owner:literal) => {
        pub static $op: Op = Op::method(
            $name,
            $key,
            $owner,
            &[
                pos("self", Ty::Any),
                opt("prec", Ty::Any, Lit::None),
                crate::op::varkw("options"),
            ],
            Ty::Any,
            |_, a| Ok(a.value(0)),
        )
        .fast(crate::op::Fast::SingleArgIdentity);
    };
}
infinity_evalf!(
    INF_EVALF,
    "Infinity.evalf",
    "sympy.core.numbers.Infinity.evalf",
    "Infinity"
);
infinity_evalf!(
    NINF_EVALF,
    "NegativeInfinity.evalf",
    "sympy.core.numbers.NegativeInfinity.evalf",
    "NegativeInfinity"
);
pub static I_BASE_EXP: Op = Op::method(
    "ImaginaryUnit.as_base_exp",
    "sympy.core.numbers.ImaginaryUnit.as_base_exp",
    "ImaginaryUnit",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, _| {
        Ok(Value::Tuple(vec![
            Value::Expr(c.core.integer(-1)),
            Value::Expr(c.core.rational(1, 2)?),
        ]))
    },
);
