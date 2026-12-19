//! Additional native catalogues sharing the SI dimension basis.

use num_rational::BigRational;
use bela_core::dimension::Dimension;
use bela_core::dimension::units::{
    dimension, offset_name, quantity_kind, require_compatible_kinds, temperature_class,
};
use bela_core::{Context, Error, Expr, Number, Result, Special};

use super::si::{self, LENGTH, MASS, TIME, si_dimension};

const VOLUME: [i8; 7] = [3, 0, 0, 0, 0, 0, 0];
const TEMPERATURE: [i8; 7] = [0, 0, 0, 0, 1, 0, 0];
const SPECTRAL_FLUX_DENSITY: [i8; 7] = [0, 1, -2, 0, 0, 0, 0];

const YARD: &str = "9144/10000";
const POUND: &str = "45359237/100000000";
const INCH: &str = "254/10000";
const JULIAN_YEAR: &str = "31557600";
const RANKINE: &str = "5/9";
const FAHRENHEIT: &str = "us_customary.fahrenheit";

struct Entry {
    name: &'static str,
    powers: [i8; 7],
    kind: &'static str,
    scale: Scale,
}

#[derive(Clone, Copy)]
enum Scale {
    Rational(&'static str),
    Times(&'static str, &'static str),
    Gallon(&'static str),
    Parsec,
    Measured,
}

impl Scale {
    fn expression(self, cx: &Context) -> Result<Expr> {
        use Scale::*;
        match self {
            Rational(q) => Ok(rational(cx, q)),
            Times(a, b) => cx.mul([rational(cx, a), rational(cx, b)]),
            Gallon(factor) => cx.mul([
                rational(cx, factor),
                cx.pow(&rational(cx, INCH), &cx.integer(3))?,
            ]),
            Parsec => cx.div(
                &cx.mul([
                    rational(cx, "648000"),
                    si::coherent_magnitude(cx, &si::unit(cx, "au")?)?,
                ])?,
                &cx.special(Special::Pi),
            ),
            Measured => Err(Error::NotImplemented(
                "solar mass has a measured, not exact, SI scale (solar GM divided by G)".into(),
            )),
        }
    }
}

fn rational(cx: &Context, q: &str) -> Expr {
    cx.number(Number::from_big_rational(
        q.parse::<BigRational>().expect("catalogue rational"),
    ))
}

macro_rules! entry {
    ($name:literal, $dimension:ident, $kind:literal, $scale:expr) => {
        Entry {
            name: $name,
            powers: $dimension,
            kind: $kind,
            scale: $scale,
        }
    };
}

use Scale::{Gallon, Measured, Parsec, Rational, Times};

const IMPERIAL: &[Entry] = &[
    // International yard and pound agreement (1959), as enacted in the UK
    // Weights and Measures Act 1985, Schedule 1 (yard, inch = yard/36, pound).
    entry!("yard", LENGTH, "length", Rational(YARD)),
    entry!("inch", LENGTH, "length", Rational(INCH)),
    entry!("pound", MASS, "mass", Rational(POUND)),
    // UK Weights and Measures Act 1985, Schedule 1: stone = 14 lb,
    // long ton = 2240 lb, gallon = 4.54609 L, pint = gal/8, fl oz = pint/20.
    // The SI Brochure defines the litre as 10^-3 m^3.
    entry!("stone", MASS, "mass", Times("14", POUND)),
    entry!("long_ton", MASS, "mass", Times("2240", POUND)),
    entry!("gallon", VOLUME, "volume", Rational("454609/100000000")),
    entry!("pint", VOLUME, "volume", Times("454609/100000000", "1/8")),
    entry!(
        "fluid_ounce",
        VOLUME,
        "volume",
        Times("454609/100000000", "1/160")
    ),
];

const US_CUSTOMARY: &[Entry] = &[
    // NIST Handbook 44, Appendix C: liquid gallon = 231 in^3, gallon =
    // 8 liquid pints = 128 fluid ounces; short ton = 2000 avoirdupois lb.
    entry!("gallon", VOLUME, "volume", Gallon("231")),
    entry!("pint", VOLUME, "volume", Gallon("231/8")),
    entry!("fluid_ounce", VOLUME, "volume", Gallon("231/128")),
    entry!("short_ton", MASS, "mass", Times("2000", POUND)),
    // NIST/NGS, 85 FR 62698: retired after 2022; not the international foot.
    entry!("survey_foot", LENGTH, "length", Rational("1200/3937")),
    // NIST SP 811, Appendix B.9: T/K = (5/9) T/°R.
    entry!("rankine", TEMPERATURE, "temperature", Rational(RANKINE)),
];

const ASTRONOMICAL: &[Entry] = &[
    // IAU 2015 Resolution B2: parsec = 648000 au / pi. IAU 2012 B2 fixes au.
    entry!("parsec", LENGTH, "length", Parsec),
    // IAU Style Manual (1989), §5: Julian year = 365.25 days of 86400 s.
    // IAU, Measuring the Universe: light-year = c times that year, with c fixed by the SI Brochure, §2.2.
    entry!("julian_year", TIME, "time", Rational(JULIAN_YEAR)),
    entry!(
        "light_year",
        LENGTH,
        "length",
        Times("299792458", JULIAN_YEAR)
    ),
    // IAU Style Manual (1989), §5: Jy = 10^-26 W m^-2 Hz^-1.
    entry!(
        "jansky",
        SPECTRAL_FLUX_DENSITY,
        "spectral_flux_density",
        Rational("1/100000000000000000000000000")
    ),
    // IAU 2015 B3 specifies a nominal solar *mass parameter*, not a mass.
    // The actual solar mass is measured solar GM / measured G.
    entry!("solar_mass", MASS, "mass", Measured),
];

#[derive(Clone, Copy)]
pub enum Catalogue {
    Imperial,
    UsCustomary,
    Astronomical,
}

impl Catalogue {
    pub(super) const ALL: [Self; 3] = [Self::Imperial, Self::UsCustomary, Self::Astronomical];

    pub fn name(self) -> &'static str {
        match self {
            Self::Imperial => "imperial",
            Self::UsCustomary => "us_customary",
            Self::Astronomical => "astronomical",
        }
    }

    pub(super) fn named(name: &str) -> Result<Self> {
        match name {
            "imperial" => Ok(Self::Imperial),
            "us_customary" => Ok(Self::UsCustomary),
            "astronomical" => Ok(Self::Astronomical),
            _ => Err(Error::InvalidArgument(format!(
                "unknown native unit catalogue: {name}"
            ))),
        }
    }

    fn entries(self) -> &'static [Entry] {
        match self {
            Self::Imperial => IMPERIAL,
            Self::UsCustomary => US_CUSTOMARY,
            Self::Astronomical => ASTRONOMICAL,
        }
    }

    fn entry(self, name: &str) -> Result<&'static Entry> {
        self.entries()
            .iter()
            .find(|entry| entry.name == name)
            .ok_or_else(|| Error::InvalidArgument(format!("unknown {} unit: {name}", self.name())))
    }

    pub fn unit(self, cx: &Context, name: &str) -> Result<Expr> {
        if name == self.name() {
            return Ok(cx.native_si_named_system(name));
        }
        if matches!(self, Self::UsCustomary) && name == "fahrenheit" {
            return Ok(cx.native_si_offset_unit(FAHRENHEIT, &si_dimension(TEMPERATURE)));
        }
        let entry = self.entry(name)?;
        cx.native_si_typed_unit(
            &format!("{}.{name}", self.name()),
            &si_dimension(entry.powers),
            entry.kind,
            None,
        )
    }

    pub fn unit_names(self) -> impl Iterator<Item = &'static str> {
        self.entries()
            .iter()
            .map(|entry| entry.name)
            .chain(matches!(self, Self::UsCustomary).then_some("fahrenheit"))
    }

    pub(super) fn coherent_scale(self, cx: &Context, name: &str, d: &Dimension) -> Result<Expr> {
        let entry = self.entry(name)?;
        d.require_same(&si_dimension(entry.powers))?;
        entry.scale.expression(cx)
    }

    pub(super) fn preferred_unit(self, cx: &Context, value: &Expr) -> Result<Expr> {
        let d = dimension(value)?;
        let kind = quantity_kind(value);
        if matches!(kind, Some("temperature"))
            && temperature_class(value) == Some(true)
            && matches!(self, Self::UsCustomary)
        {
            return self.unit(cx, "fahrenheit");
        }
        let preferences = match self {
            Self::Imperial => &[
                (Self::Imperial, "yard"),
                (Self::Imperial, "pound"),
                (Self::Imperial, "gallon"),
            ][..],
            Self::UsCustomary => &[
                (Self::Imperial, "yard"),
                (Self::Imperial, "pound"),
                (Self::UsCustomary, "gallon"),
            ][..],
            Self::Astronomical => &[
                (Self::Astronomical, "parsec"),
                (Self::Astronomical, "julian_year"),
                (Self::Astronomical, "jansky"),
            ][..],
        };
        for &(catalogue, name) in preferences {
            let entry = catalogue.entry(name)?;
            if si_dimension(entry.powers) == d && kind.is_none_or(|kind| kind == entry.kind) {
                return catalogue.unit(cx, name);
            }
        }
        Ok(cx.native_si_system())
    }

    /// Units with an unambiguous spelling in the kind namespace. The three
    /// liquid measures shared by name must be qualified by their catalogue.
    pub(super) fn kind_units(self, kind: &str) -> impl Iterator<Item = &'static str> {
        self.entries()
            .iter()
            .filter(move |entry| {
                entry.kind == kind && !matches!(entry.name, "gallon" | "pint" | "fluid_ounce")
            })
            .map(|entry| entry.name)
            .chain(
                (matches!(self, Self::UsCustomary) && kind == "temperature")
                    .then_some("fahrenheit"),
            )
    }
}

#[derive(Clone, Copy)]
pub enum TemperatureScale {
    Celsius,
    Fahrenheit,
}

impl TemperatureScale {
    fn name(self) -> &'static str {
        match self {
            Self::Celsius => "celsius",
            Self::Fahrenheit => FAHRENHEIT,
        }
    }

    pub(super) fn named(name: &str) -> Result<Self> {
        match name {
            "celsius" => Ok(Self::Celsius),
            FAHRENHEIT => Ok(Self::Fahrenheit),
            _ => Err(Error::Type("unknown offset temperature scale".into())),
        }
    }

    // SI Brochure, §2.3.1: Celsius zero = 273.15 K. NIST SP 811,
    // Appendix B.9: T/K = (T/°F + 459.67) / 1.8, exactly.
    fn parameters(self, cx: &Context) -> (Expr, Expr) {
        match self {
            Self::Celsius => (rational(cx, "27315/100"), cx.one()),
            Self::Fahrenheit => (rational(cx, "45967/100"), rational(cx, RANKINE)),
        }
    }

    pub(super) fn from_kelvin(self, cx: &Context, value: &Expr) -> Result<Expr> {
        let (zero, interval) = self.parameters(cx);
        cx.sub(&cx.div(value, &interval)?, &zero)
    }

    pub fn construct(
        self,
        cx: &Context,
        target: &Expr,
        value: &Expr,
        difference: bool,
    ) -> Result<Expr> {
        cx.check_all([target, value])?;
        if offset_name(target) != Some(self.name()) {
            return Err(Error::Type(format!("expected the {} scale", self.name())));
        }
        Dimension::DIMENSIONLESS.require_same(&dimension(value)?)?;
        require_compatible_kinds(value, &cx.one())?;
        let (zero, interval) = self.parameters(cx);
        if difference {
            cx.mul([value.clone(), interval, si::unit(cx, "delta_K")?])
        } else {
            cx.mul([cx.add([value.clone(), zero])?, interval, si::unit(cx, "K")?])
        }
    }
}

pub mod nominal;

#[cfg(test)]
mod tests;
