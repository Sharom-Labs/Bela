//! Native-only CODATA metadata, shared by Python and C callers.
use crate::Value;
use crate::op::{Lit, Op, Ty, opt, pos};
use bela_core::Error;
use bela_physics::constants::{DEFAULT_EDITION, edition, lookup};

pub static LOOKUP: Op = Op::function(
    "ext.constants.lookup",
    "sympy_bela.ext.constants.lookup",
    &[
        pos("name", Ty::Str),
        opt("edition", Ty::Str, Lit::Str(DEFAULT_EDITION)),
    ],
    Ty::Any,
    |ctx, args| {
        let name = ctx
            .string_value(&args.value(0))
            .ok_or_else(|| Error::Type("name must be a string".into()))?;
        let year = ctx
            .string_value(&args.value(1))
            .ok_or_else(|| Error::Type("edition must be a string".into()))?;
        if edition(&year).is_none() {
            return Err(Error::InvalidArgument(format!("unknown CODATA edition: {year}")).into());
        }
        let Some(entry) = lookup(&year, &name) else {
            return Ok(Value::None);
        };
        Ok(Value::Dict(vec![
            (Value::str("edition"), Value::str(&year)),
            (Value::str("name"), Value::str(entry.name)),
            (Value::str("value"), Value::str(entry.value)),
            (
                Value::str("standard_uncertainty"),
                Value::str(entry.standard_uncertainty),
            ),
            (Value::str("unit"), Value::str(entry.unit)),
            (Value::str("exact"), Value::Bool(entry.exact)),
            (Value::str("defined"), Value::Bool(entry.defined)),
            (Value::str("truncated"), Value::Bool(entry.truncated)),
        ]))
    },
);
crate::register_ops! {LOOKUP, CONVERT_EXACT}

pub static CONVERT_EXACT: Op = Op::function(
    "units.convert_to",
    "sympy_bela.ext.units.convert_to",
    &[
        pos("value", Ty::Expr),
        pos("source", Ty::Str),
        pos("target", Ty::Str),
        pos("system", Ty::Str),
    ],
    Ty::Expr,
    |ctx, args| {
        use bela_core::{Node, Number};
        use bela_physics::units::exact;
        let value = ctx.convert(&args.value(0))?;
        let Node::Number(n) = value.node() else {
            return Err(Error::Type("expected exact rational magnitude".into()).into());
        };
        let magnitude = n
            .to_big_rational()
            .ok_or_else(|| Error::Type("expected exact rational magnitude".into()))?;
        let text = |i| {
            ctx.string_value(&args.value(i))
                .ok_or_else(|| Error::Type("expected unit or system string".into()))
        };
        let result = exact::convert_to(&magnitude, &text(1)?, &text(2)?, &text(3)?)
            .map_err(|e| Error::InvalidArgument(format!("exact unit conversion: {e:?}")))?;
        Ok(Value::Expr(
            ctx.core.number(Number::from_big_rational(result)),
        ))
    },
);
