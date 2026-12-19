//! The exact IAU 2015 B3 nominal conversion constants. These values are
//! conventions, not estimates of the present physical bodies. The adapter
//! namespace spellings will be added once approved (T0563).

use bela_core::{Context, Expr, Result};

use super::{rational, si};

#[derive(Clone, Copy)]
pub enum Nominal {
    SolarRadius,
    SolarIrradiance,
    SolarLuminosity,
    SolarEffectiveTemperature,
    SolarMassParameter,
    EarthEquatorialRadius,
    EarthPolarRadius,
    EarthMassParameter,
    JupiterEquatorialRadius,
    JupiterPolarRadius,
    JupiterMassParameter,
}

impl Nominal {
    pub fn quantity(self, cx: &Context) -> Result<Expr> {
        use Nominal::*;
        // IAU 2015 Resolution B3, table of nominal conversion constants.
        let (magnitude, base, denominator) = match self {
            SolarRadius => ("695700000", "m", None),
            SolarIrradiance => ("1361", "W", Some(("m", 2))),
            SolarLuminosity => ("382800000000000000000000000", "W", None),
            SolarEffectiveTemperature => ("5772", "K", None),
            SolarMassParameter => ("132712440000000000000", "m", Some(("s", 2))),
            EarthEquatorialRadius => ("6378100", "m", None),
            EarthPolarRadius => ("6356800", "m", None),
            EarthMassParameter => ("398600400000000", "m", Some(("s", 2))),
            JupiterEquatorialRadius => ("71492000", "m", None),
            JupiterPolarRadius => ("66854000", "m", None),
            JupiterMassParameter => ("126686530000000000", "m", Some(("s", 2))),
        };
        let mut unit = si::unit(cx, base)?;
        if matches!(
            self,
            SolarMassParameter | EarthMassParameter | JupiterMassParameter
        ) {
            unit = cx.pow(&unit, &cx.integer(3))?;
        }
        if let Some((denominator, exponent)) = denominator {
            unit = cx.div(
                &unit,
                &cx.pow(&si::unit(cx, denominator)?, &cx.integer(exponent))?,
            )?;
        }
        cx.mul([rational(cx, magnitude), unit])
    }
}
