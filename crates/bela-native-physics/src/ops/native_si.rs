//! Shared entry points for the native SI namespace and scalar conversion.
use bela_core::Error;
use bela_physics::units::catalogues::{Catalogue, TemperatureScale};
use bela_physics::units::si;

use crate::Value;
use crate::op::{Lit, Op, Ty, opt, pos, posonly};

pub static SI: Op = Op::function(
    "units.si",
    "sympy_bela.ext.native.units.si",
    &[opt("name", Ty::Str, Lit::None)],
    Ty::Any,
    |c, a| {
        if a.given(0).is_some() {
            let name = c
                .string_value(&a.value(0))
                .ok_or_else(|| Error::Type("expected an SI unit name".into()))?;
            return Ok(Value::Expr(si::unit(c.core, &name)?));
        }
        let values = si::unit_names()
            .map(|name| Ok((Value::str(&name), Value::Expr(si::unit(c.core, &name)?))))
            .collect::<bela_core::Result<_>>()?;
        Ok(Value::Dict(values))
    },
);

pub static CONVERT: Op = Op::function(
    "native.convert_units",
    "sympy_bela.Expression.convert_units",
    &[posonly("expression", Ty::Expr), pos("unit", Ty::Any)],
    Ty::Expr,
    |c, a| {
        let target = a.value(1);
        let target = if let Value::Foreign(_) = &target {
            c.host
                .optional_attribute(&target, "_bela_unit_system")?
                .unwrap_or(target)
        } else {
            target
        };
        Ok(Value::Expr(si::convert_units(
            c.core,
            &a.expr(c, 0)?,
            &c.convert(&target)?,
        )?))
    },
);

pub static KINDS: Op = Op::function(
    "units.kinds",
    "sympy_bela.ext.native.units.kinds",
    &[],
    Ty::Any,
    |c, _| {
        Ok(Value::Dict(
            si::kinds(c.core)
                .map(|(name, kind, difference, names)| {
                    (
                        Value::str(name),
                        Value::Tuple(vec![
                            Value::Expr(kind),
                            Value::Expr(difference),
                            Value::Tuple(names.iter().map(|name| Value::str(name)).collect()),
                        ]),
                    )
                })
                .collect(),
        ))
    },
);

const OFFSET_ARGS: &[crate::op::Param] = &[posonly("unit", Ty::Expr), pos("value", Ty::Expr)];

pub static CELSIUS_AT: Op = Op::function(
    "units.temperature.celsius.at",
    "sympy_bela.ext.native.units.temperature.celsius.at",
    OFFSET_ARGS,
    Ty::Expr,
    |c, a| {
        Ok(Value::Expr(si::celsius(
            c.core,
            &a.expr(c, 0)?,
            &a.expr(c, 1)?,
            false,
        )?))
    },
);

pub static CELSIUS_DIFFERENCE: Op = Op::function(
    "units.temperature.celsius.difference",
    "sympy_bela.ext.native.units.temperature.celsius.difference",
    OFFSET_ARGS,
    Ty::Expr,
    |c, a| {
        Ok(Value::Expr(si::celsius(
            c.core,
            &a.expr(c, 0)?,
            &a.expr(c, 1)?,
            true,
        )?))
    },
);

macro_rules! catalogue {
    ($op:ident, $system:ident, $name:literal) => {
        pub static $op: Op = Op::function(
            concat!("units.", $name),
            concat!("sympy_bela.ext.native.units.", $name),
            &[opt("name", Ty::Str, Lit::None)],
            Ty::Any,
            |c, a| {
                let catalogue = Catalogue::$system;
                if a.given(0).is_some() {
                    let name = c.string_value(&a.value(0))
                        .ok_or_else(|| Error::Type("expected a unit name".into()))?;
                    return Ok(Value::Expr(catalogue.unit(c.core, &name)?));
                }
                let values = catalogue.unit_names().map(|name| {
                    Ok((Value::str(name), Value::Expr(catalogue.unit(c.core, name)?)))
                }).collect::<bela_core::Result<_>>()?;
                Ok(Value::Dict(values))
            },
        );
    };
}

catalogue!(IMPERIAL, Imperial, "imperial");
catalogue!(US_CUSTOMARY, UsCustomary, "us_customary");
catalogue!(ASTRONOMICAL, Astronomical, "astronomical");

pub static FAHRENHEIT_AT: Op = Op::function(
    "units.temperature.fahrenheit.at",
    "sympy_bela.ext.native.units.temperature.fahrenheit.at",
    OFFSET_ARGS,
    Ty::Expr,
    |c, a| Ok(Value::Expr(TemperatureScale::Fahrenheit.construct(
        c.core, &a.expr(c, 0)?, &a.expr(c, 1)?, false,
    )?)),
);

pub static FAHRENHEIT_DIFFERENCE: Op = Op::function(
    "units.temperature.fahrenheit.difference",
    "sympy_bela.ext.native.units.temperature.fahrenheit.difference",
    OFFSET_ARGS,
    Ty::Expr,
    |c, a| Ok(Value::Expr(TemperatureScale::Fahrenheit.construct(
        c.core, &a.expr(c, 0)?, &a.expr(c, 1)?, true,
    )?)),
);

crate::register_ops! { SI, CONVERT, KINDS, CELSIUS_AT, CELSIUS_DIFFERENCE,
    IMPERIAL, US_CUSTOMARY, ASTRONOMICAL, FAHRENHEIT_AT, FAHRENHEIT_DIFFERENCE }
