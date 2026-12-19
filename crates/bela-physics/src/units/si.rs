//! Native SI catalogue. Unlike the dialect's unit system, the coherent
//! mass basis is the kilogram. Scales are relative to that basis.

use num_rational::BigRational;
use num_traits::Zero;
use bela_core::dimension::units::{
    coherent, dimension, is_si_system, offset_name, quantity_kind, require_compatible_kinds,
    si_catalogue_name, temperature_class, temperature_difference_value, unit_name,
};
use bela_core::dimension::{Dimension, DimensionSystem};
use bela_core::{Context, Error, Expr, Node, Number, Result, Special};

use super::catalogues::{Catalogue, TemperatureScale};

struct Entry {
    name: &'static str,
    powers: [i8; 7],
    scale: &'static str,
    pi: bool,
    prefix: bool,
}

macro_rules! unit {
    ($name:literal, $powers:expr) => {
        unit!($name, $powers, "1", true, false)
    };
    ($name:literal, $powers:expr, $scale:literal, $prefix:expr, $pi:expr) => {
        Entry {
            name: $name,
            powers: $powers,
            scale: $scale,
            pi: $pi,
            prefix: $prefix,
        }
    };
}

const ONE: [i8; 7] = [0; 7];
pub(super) const LENGTH: [i8; 7] = [1, 0, 0, 0, 0, 0, 0];
pub(super) const MASS: [i8; 7] = [0, 1, 0, 0, 0, 0, 0];
pub(super) const TIME: [i8; 7] = [0, 0, 1, 0, 0, 0, 0];
const FREQUENCY: [i8; 7] = [0, 0, -1, 0, 0, 0, 0];
const ENERGY: [i8; 7] = [2, 1, -2, 0, 0, 0, 0];

// BIPM SI Brochure, 9th ed., Tables 2, 4, 7, and 8, including the
// 2022 prefixes. Measured mass scales and logarithmic units are not linear
// exact conversions (see T0563); no approximate scale is stored here.
const ENTRIES: &[Entry] = &[
    unit!("m", LENGTH),
    unit!("kg", MASS, "1", false, false),
    unit!("g", MASS, "1/1000", true, false),
    unit!("s", TIME),
    unit!("A", [0, 0, 0, 1, 0, 0, 0]),
    unit!("K", [0, 0, 0, 0, 1, 0, 0]),
    unit!("delta_K", [0, 0, 0, 0, 1, 0, 0], "1", false, false),
    unit!("mol", [0, 0, 0, 0, 0, 1, 0]),
    unit!("cd", [0, 0, 0, 0, 0, 0, 1]),
    unit!("rad", ONE),
    unit!("sr", ONE),
    unit!("Hz", FREQUENCY),
    unit!("N", [1, 1, -2, 0, 0, 0, 0]),
    unit!("Pa", [-1, 1, -2, 0, 0, 0, 0]),
    unit!("J", ENERGY),
    unit!("W", [2, 1, -3, 0, 0, 0, 0]),
    unit!("C", [0, 0, 1, 1, 0, 0, 0]),
    unit!("V", [2, 1, -3, -1, 0, 0, 0]),
    unit!("F", [-2, -1, 4, 2, 0, 0, 0]),
    unit!("ohm", [2, 1, -3, -2, 0, 0, 0]),
    unit!("S", [-2, -1, 3, 2, 0, 0, 0]),
    unit!("Wb", [2, 1, -2, -1, 0, 0, 0]),
    unit!("T", [0, 1, -2, -1, 0, 0, 0]),
    unit!("H", [2, 1, -2, -2, 0, 0, 0]),
    unit!("lm", [0, 0, 0, 0, 0, 0, 1]),
    unit!("lx", [-2, 0, 0, 0, 0, 0, 1]),
    unit!("Bq", FREQUENCY),
    unit!("Gy", [2, 0, -2, 0, 0, 0, 0]),
    unit!("Sv", [2, 0, -2, 0, 0, 0, 0]),
    unit!("kat", [0, 0, -1, 0, 0, 1, 0]),
    unit!("min", TIME, "60", false, false),
    unit!("h", TIME, "3600", false, false),
    unit!("d", TIME, "86400", false, false),
    unit!("au", LENGTH, "149597870700", false, false),
    unit!("degree", ONE, "1/180", false, true),
    unit!("cycle", ONE, "2", false, true),
    unit!("arcminute", ONE, "1/10800", false, true),
    unit!("arcsecond", ONE, "1/648000", false, true),
    unit!("ha", [2, 0, 0, 0, 0, 0, 0], "10000", false, false),
    unit!("L", [3, 0, 0, 0, 0, 0, 0], "1/1000", true, false),
    unit!("t", MASS, "1000", true, false),
    unit!("Da", MASS, "", true, false),
    unit!(
        "eV",
        ENERGY,
        "1602176634/10000000000000000000000000000",
        true,
        false
    ),
    unit!("percent", ONE, "1/100", false, false),
];

const PREFIXES: &[(&str, i32)] = &[
    ("q", -30),
    ("r", -27),
    ("y", -24),
    ("z", -21),
    ("a", -18),
    ("f", -15),
    ("p", -12),
    ("n", -9),
    ("μ", -6),
    ("m", -3),
    ("c", -2),
    ("d", -1),
    ("da", 1),
    ("h", 2),
    ("k", 3),
    ("M", 6),
    ("G", 9),
    ("T", 12),
    ("P", 15),
    ("E", 18),
    ("Z", 21),
    ("Y", 24),
    ("R", 27),
    ("Q", 30),
];

fn lookup(name: &str) -> Result<(&'static Entry, i32)> {
    if let Some(entry) = ENTRIES.iter().find(|entry| entry.name == name) {
        return Ok((entry, 0));
    }
    for (prefix, exponent) in PREFIXES {
        if let Some(base) = name.strip_prefix(prefix)
            && let Some(entry) = ENTRIES
                .iter()
                .find(|entry| entry.prefix && entry.name == base)
        {
            return Ok((entry, *exponent));
        }
    }
    Err(Error::InvalidArgument(format!(
        "unknown native SI unit: {name}"
    )))
}

fn entry_dimension(entry: &Entry) -> Dimension {
    si_dimension(entry.powers)
}

pub(super) fn si_dimension(powers: [i8; 7]) -> Dimension {
    Dimension::new(
        DimensionSystem::Si,
        powers.map(|p| BigRational::from_integer(p.into())).into(),
    )
    .expect("SI basis has seven dimensions")
}

pub fn unit(cx: &Context, name: &str) -> Result<Expr> {
    if name == "SI" {
        return Ok(cx.native_si_system());
    }
    if matches!(name, "Np" | "B" | "dB") {
        return Ok(cx.native_si_log_unit(name));
    }
    if name == "celsius" {
        return Ok(cx.native_si_offset_unit("celsius", &dimension(&unit(cx, "K")?)?));
    }
    let (entry, power) = lookup(name)?;
    let kind = if entry.name == "delta_K" {
        "temperature.difference"
    } else if entry.name == "percent" {
        "scalar"
    } else {
        KINDS
            .iter()
            .find(|(_, members)| members.contains(&entry.name))
            .expect("linear units have a catalogue kind")
            .0
    };
    let scalar_scale = matches!(kind, "angle" | "scalar")
        .then(|| entry_scale(cx, entry, power))
        .transpose()?;
    cx.native_si_typed_unit(name, &entry_dimension(entry), kind, scalar_scale)
}

pub fn unit_names() -> impl Iterator<Item = String> {
    ["celsius", "Np", "B", "dB"]
        .into_iter()
        .map(str::to_owned)
        .chain(ENTRIES.iter().flat_map(|entry| {
            std::iter::once(entry.name.to_owned()).chain(
                PREFIXES
                    .iter()
                    .filter(move |(prefix, _)| {
                        entry.prefix && !(entry.name == "g" && *prefix == "k")
                    })
                    .map(move |(prefix, _)| format!("{prefix}{}", entry.name)),
            )
        }))
}

fn entry_scale(cx: &Context, entry: &Entry, power: i32) -> Result<Expr> {
    if entry.scale.is_empty() {
        return Err(Error::NotImplemented(
            "dalton has a measured, not exact, SI mass scale".into(),
        ));
    }
    let q = entry
        .scale
        .parse::<BigRational>()
        .expect("catalogue rational")
        * BigRational::from_integer(10.into()).pow(power);
    let q = cx.number(Number::from_big_rational(q));
    if entry.pi {
        cx.mul([q, cx.special(Special::Pi)])
    } else {
        Ok(q)
    }
}

pub(super) fn coherent_magnitude(cx: &Context, value: &Expr) -> Result<Expr> {
    if !value.has_units() {
        return Ok(value.clone());
    }
    if let Some(value) = temperature_difference_value(value) {
        return bela_core::recursion::nested(|| coherent_magnitude(cx, value))?;
    }
    let value = coherent(value);
    bela_core::recursion::nested(|| match value.node() {
        _ if let Some(name) = unit_name(value) => {
            if let Some((module, local)) = name.split_once('.') {
                return Catalogue::named(module)?.coherent_scale(cx, local, &dimension(value)?);
            }
            let (entry, power) = lookup(name)?;
            dimension(value)?.require_same(&entry_dimension(entry))?;
            entry_scale(cx, entry, power)
        }
        Node::Add(args) => cx.add(
            args.iter()
                .map(|arg| coherent_magnitude(cx, arg))
                .collect::<Result<Vec<_>>>()?,
        ),
        Node::Mul(args) => cx.mul(
            args.iter()
                .map(|arg| coherent_magnitude(cx, arg))
                .collect::<Result<Vec<_>>>()?,
        ),
        Node::Pow([base, exponent]) => cx.pow(
            &coherent_magnitude(cx, base)?,
            &coherent_magnitude(cx, exponent)?,
        ),
        Node::Func(f, args) => cx.func(
            *f,
            &args
                .iter()
                .map(|arg| coherent_magnitude(cx, arg))
                .collect::<Result<Vec<_>>>()?,
        ),
        _ => Err(Error::InvalidArgument(
            "cannot express this quantity in coherent SI units".into(),
        )),
    })?
}

/// Express a quantity as a coefficient times the requested unit product.
pub fn convert_units(cx: &Context, value: &Expr, target: &Expr) -> Result<Expr> {
    cx.check_all([value, target])?;
    if let Some(module) = si_catalogue_name(target).filter(|_| !is_si_system(target)) {
        let catalogue = Catalogue::named(module)?;
        return convert_units(cx, value, &catalogue.preferred_unit(cx, value)?);
    }
    if is_si_system(target) {
        let d = dimension(value)?;
        // Using only the seven base units would erase these distinctions.
        if quantity_kind(value) == Some("angular_frequency") {
            let radians_per_second = cx.div(&unit(cx, "rad")?, &unit(cx, "s")?)?;
            return convert_units(cx, value, &radians_per_second);
        }
        if let Some(name) = match quantity_kind(value) {
            Some("angle") => Some("rad"),
            Some("solid_angle") => Some("sr"),
            Some("frequency") => Some("Hz"),
            Some("activity") => Some("Bq"),
            Some("energy") => Some("J"),
            Some("absorbed_dose") => Some("Gy"),
            Some("equivalent_dose") => Some("Sv"),
            _ => None,
        } {
            return convert_units(cx, value, &unit(cx, name)?);
        }
        let Some((system, powers)) = d.powers() else {
            return coherent_magnitude(cx, value);
        };
        if temperature_class(value) == Some(false) {
            return convert_units(cx, value, &unit(cx, "delta_K")?);
        }
        let factors = system
            .basis()
            .iter()
            .zip(powers)
            .filter(|(_, p)| !p.is_zero());
        let target = cx.mul(
            factors
                .map(|(name, power)| {
                    cx.pow(
                        &unit(cx, name)?,
                        &cx.number(Number::from_big_rational(power.clone())),
                    )
                })
                .collect::<Result<Vec<_>>>()?,
        )?;
        return convert_units(cx, value, &target);
    }
    if let Some(name) = offset_name(target) {
        let scale = TemperatureScale::named(name)?;
        if temperature_class(value) != Some(true) {
            return Err(Error::InvalidArgument(format!(
                "{name} requires an absolute temperature, not a temperature difference"
            )));
        }
        dimension(value)?.require_same(&dimension(&unit(cx, "K")?)?)?;
        let magnitude = scale.from_kelvin(cx, &coherent_magnitude(cx, value)?)?;
        return cx.native_offset_view(target, coherent(value).clone(), magnitude);
    }
    if !is_unit_product(target) {
        return Err(Error::InvalidArgument(
            "conversion target must be a unit or product of units".into(),
        ));
    }
    dimension(value)?.require_same(&dimension(target)?)?;
    require_compatible_kinds(value, target)?;
    if let (Some(from), Some(to)) = (temperature_class(value), temperature_class(target))
        && from != to
    {
        return Err(Error::InvalidArgument(
            "cannot convert an absolute temperature to a temperature difference (or vice versa)"
                .into(),
        ));
    }
    if value == target {
        return Ok(value.clone());
    }
    let coefficient = cx.div(
        &coherent_magnitude(cx, value)?,
        &coherent_magnitude(cx, target)?,
    )?;
    cx.mul([coefficient, target.clone()])
}

pub fn celsius(cx: &Context, target: &Expr, value: &Expr, difference: bool) -> Result<Expr> {
    TemperatureScale::Celsius.construct(cx, target, value, difference)
}

fn is_unit_product(e: &Expr) -> bool {
    unit_name(e).is_some()
        || match e.node() {
            Node::Mul(parts) => parts.iter().all(is_unit_product),
            Node::Pow([base, exponent]) => {
                matches!(
                    exponent.as_number(),
                    Some(Number::Integer(_) | Number::Rational(_))
                ) && is_unit_product(base)
            }
            _ => false,
        }
}

#[cfg(test)]
mod tests;

/// A kind's canonical namespace name and representative SI units.
const KINDS: &[(&str, &[&str])] = &[
    ("length", &["m", "au"]),
    ("mass", &["kg", "g", "t", "Da"]),
    ("time", &["s", "min", "h", "d"]),
    ("electric_current", &["A"]),
    ("temperature", &["K"]),
    ("amount_of_substance", &["mol"]),
    ("luminous_intensity", &["cd"]),
    (
        "angle",
        &["rad", "degree", "arcminute", "arcsecond", "cycle"],
    ),
    ("solid_angle", &["sr"]),
    ("frequency", &["Hz"]),
    ("force", &["N"]),
    ("pressure", &["Pa"]),
    ("energy", &["J", "eV"]),
    ("power", &["W"]),
    ("electric_charge", &["C"]),
    ("electric_potential", &["V"]),
    ("capacitance", &["F"]),
    ("resistance", &["ohm"]),
    ("conductance", &["S"]),
    ("magnetic_flux", &["Wb"]),
    ("magnetic_flux_density", &["T"]),
    ("inductance", &["H"]),
    ("luminous_flux", &["lm"]),
    ("illuminance", &["lx"]),
    ("activity", &["Bq"]),
    ("absorbed_dose", &["Gy"]),
    ("equivalent_dose", &["Sv"]),
    ("catalytic_activity", &["kat"]),
    ("area", &["ha"]),
    ("volume", &["L"]),
];

/// A kind's identity, its signed counterpart, and the units in its namespace.
pub fn kinds(cx: &Context) -> impl Iterator<Item = (&'static str, Expr, Expr, Vec<String>)> {
    KINDS
        .iter()
        .map(|&(name, members)| {
            let d = entry_dimension(lookup(members[0]).expect("listed SI unit").0);
            let kind = cx.native_si_kind(name, &d);
            let difference = if matches!(
                name,
                "mass" | "temperature" | "amount_of_substance" | "luminous_intensity"
            ) {
                cx.native_si_kind(&format!("{name}.difference"), &d)
            } else {
                kind.clone()
            };
            let names = unit_names()
                .filter(|candidate| {
                    lookup(candidate).is_ok_and(|(entry, _)| members.contains(&entry.name))
                        || (name == "temperature" && candidate == "celsius")
                })
                .chain(Catalogue::ALL.into_iter().flat_map(move |catalogue| {
                    catalogue
                        .kind_units(name)
                        .map(move |unit| format!("{}.{unit}", catalogue.name()))
                }))
                .collect();
            (name, kind, difference, names)
        })
        .chain(
            [("torque", ENERGY), ("angular_frequency", FREQUENCY)]
                .into_iter()
                .map(|(name, powers)| {
                    let kind = cx.native_si_kind(name, &si_dimension(powers));
                    (name, kind.clone(), kind, Vec::new())
                }),
        )
}
