use super::nominal::Nominal::*;
use super::{Catalogue, Context, si};

#[test]
fn iau_b3_nominal_values_are_exact_in_the_specified_units() {
    let cx = Context::new();
    let m = si::unit(&cx, "m").unwrap();
    let s = si::unit(&cx, "s").unwrap();
    let w = si::unit(&cx, "W").unwrap();
    let k = si::unit(&cx, "K").unwrap();
    let irradiance = cx.div(&w, &cx.pow(&m, &cx.integer(2)).unwrap()).unwrap();
    let gm = cx
        .div(
            &cx.pow(&m, &cx.integer(3)).unwrap(),
            &cx.pow(&s, &cx.integer(2)).unwrap(),
        )
        .unwrap();
    for (nominal, mantissa, exp, unit) in [
        (SolarRadius, 6957, 5, &m),
        (SolarIrradiance, 1361, 0, &irradiance),
        (SolarLuminosity, 3828, 23, &w),
        (SolarEffectiveTemperature, 5772, 0, &k),
        (SolarMassParameter, 13271244, 13, &gm),
        (EarthEquatorialRadius, 63781, 2, &m),
        (EarthPolarRadius, 63568, 2, &m),
        (EarthMassParameter, 3986004, 8, &gm),
        (JupiterEquatorialRadius, 71492, 3, &m),
        (JupiterPolarRadius, 66854, 3, &m),
        (JupiterMassParameter, 12668653, 10, &gm),
    ] {
        let expected = cx
            .mul([
                cx.integer(mantissa),
                cx.pow(&cx.integer(10), &cx.integer(exp)).unwrap(),
                unit.clone(),
            ])
            .unwrap();
        let value = nominal.quantity(&cx).unwrap();
        assert_eq!(value, expected);
        assert_eq!(si::convert_units(&cx, &value, unit).unwrap(), expected);
    }
}

#[test]
fn foreign_catalogue_atom_converts_in_a_compound_quantity() {
    let cx = Context::new();
    let unit = |name| si::unit(&cx, name).unwrap();
    let inch = Catalogue::Imperial.unit(&cx, "inch").unwrap();
    let gallons = Catalogue::UsCustomary.unit(&cx, "gallon").unwrap();
    let value = cx.div(&gallons, &unit("min")).unwrap();
    let target = cx
        .div(&cx.pow(&inch, &cx.integer(3)).unwrap(), &unit("s"))
        .unwrap();
    let expected = cx
        .mul([cx.rational(77, 20).unwrap(), target.clone()])
        .unwrap();
    assert_eq!(si::convert_units(&cx, &value, &target).unwrap(), expected);
}
