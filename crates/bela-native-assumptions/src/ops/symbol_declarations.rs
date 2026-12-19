//! Native binding for engine-checked symbol declarations.
use bela_assumptions_typed::{declare_scripted_quantity_symbol, declare_symbols};
use bela_core::dimension::units::kind;
use bela_core::symbol_scripts::OPTIONS;
use bela_core::{Compound, Error, Expr};

use crate::op::{Lit, Op, Ty, kwonly, pos};
use crate::{Ctx, Result, Value};

fn domain(c: &Ctx<'_>, value: &Value) -> Result<Expr> {
    match value {
        Value::None => Ok(c.core.set_singleton(Compound::Complexes)),
        Value::Expr(e) => {
            c.core.check(e)?;
            Ok(e.clone())
        }
        Value::Payload(_) if value.to_expr().is_some() => c.convert(value),
        _ => Err(Error::Type("domain must be a native set".into()).into()),
    }
}

pub static SYMBOL: Op = Op::function(
    "native.Symbol",
    "sympy_bela.ext.native.Symbol",
    &[
        pos("name", Ty::Str),
        kwonly("domain", Ty::Any, Lit::None),
        kwonly(OPTIONS[0], Ty::Any, Lit::None),
        kwonly(OPTIONS[1], Ty::Any, Lit::None),
        kwonly(OPTIONS[2], Ty::Any, Lit::None),
        kwonly(OPTIONS[3], Ty::Any, Lit::None),
        kwonly("quantity", Ty::Any, Lit::None),
    ],
    Ty::Basic,
    |c, a| {
        let name = c
            .string_value(&a.value(0))
            .ok_or_else(|| Error::Type("name must be a string".into()))?;
        let mut scripts: bela_core::symbol_scripts::Scripts = Default::default();
        for (index, option) in OPTIONS.iter().enumerate() {
            let value = a.value(index + 2);
            if !matches!(value, Value::None) {
                scripts[index] = Some(c.string_value(&value).ok_or_else(|| Error::Type(format!("{option} must be a string")))?);
            }
        }
        let declared_domain = a.value(1);
        let quantity = a.value(6);
        let (domain, quantity) = if matches!(quantity, Value::None) {
            (domain(c, &declared_domain)?, None)
        } else {
            let quantity = c.convert(&quantity)?;
            let (quantity_name, _) = kind(&quantity)
                .ok_or_else(|| Error::Type("quantity must be a native quantity kind".into()))?;
            let domain = if !matches!(declared_domain, Value::None) {
                domain(c, &declared_domain)?
            } else if matches!(quantity_name, "mass" | "temperature" | "amount_of_substance" | "luminous_intensity") {
                c.core.interval(&c.core.integer(0), &c.core.special(bela_core::Special::Infinity), false, true)?
            } else {
                c.core.set_singleton(Compound::Reals)
            };
            (domain, Some(quantity))
        };
        Ok(Value::Expr(declare_scripted_quantity_symbol(c.core, &name, scripts, Some(&domain), quantity.as_ref())?))
    },
);

pub static SYMBOLS: Op = Op::function(
    "native.symbols",
    "sympy_bela.ext.native.symbols",
    &[pos("names", Ty::Str), kwonly("domain", Ty::Any, Lit::None)],
    Ty::Any,
    |c, a| {
        let names = c
            .string_value(&a.value(0))
            .ok_or_else(|| Error::Type("names must be a string".into()))?;
        Ok(Value::Tuple(
            declare_symbols(c.core, &names, &domain(c, &a.value(1))?)?
                .into_iter()
                .map(Value::Expr)
                .collect(),
        ))
    },
);

crate::register_ops! { SYMBOL, SYMBOLS }
