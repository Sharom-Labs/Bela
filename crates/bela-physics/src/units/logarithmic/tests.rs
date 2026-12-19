use super::super::si::{convert_units, unit};
use super::{Level, LogUnit::*, RatioBasis::*};
use bela_core::{Context, Func};

#[test]
fn logarithmic_units_use_the_specified_linear_ratio() {
    let c = Context::new();
    let power = Level::new(&c, Decibel, Power, c.integer(10), None).unwrap();
    let field = Level::new(&c, Decibel, Field, c.integer(20), None).unwrap();
    assert_eq!(power.to_linear(&c).unwrap(), c.integer(10));
    assert_eq!(field.to_linear(&c).unwrap(), c.integer(10));
    assert_eq!(field.in_unit(&c, Bel).unwrap().magnitude(), &c.integer(2));
    // SP 811: one bel is exactly (ln 10)/2 nepers for either basis.
    assert_eq!(
        power.in_unit(&c, Neper).unwrap().magnitude(),
        &c.div(&c.func(Func::Log, &[c.integer(10)]).unwrap(), &c.integer(2))
            .unwrap()
    );
    let neper = Level::new(&c, Neper, Field, c.integer(2), None).unwrap();
    assert_eq!(
        neper.to_linear(&c).unwrap(),
        c.func(Func::Exp, &[c.integer(2)]).unwrap()
    );
    let neper = Level::new(&c, Neper, Power, c.integer(2), None).unwrap();
    assert_eq!(
        neper.to_linear(&c).unwrap(),
        c.func(Func::Exp, &[c.integer(4)]).unwrap()
    );
    assert!(power.checked_add(&c, &field).is_err());
}

#[test]
fn gain_applies_to_a_level_but_two_levels_cannot_be_added() {
    let c = Context::new();
    let mw = unit(&c, "mW").unwrap();
    let watt = unit(&c, "W").unwrap();
    let level = Level::from_linear(&c, Decibel, Power, &watt, Some(mw.clone())).unwrap();
    assert_eq!(level.magnitude(), &c.integer(30));
    assert!(level.checked_add(&c, &level).is_err());
    let gain = Level::new(&c, Bel, Power, c.integer(-1), None).unwrap();
    let adjusted = gain.checked_add(&c, &level).unwrap();
    assert_eq!(adjusted.reference(), Some(&mw));
    assert_eq!(adjusted.magnitude(), &c.integer(20));
    assert_eq!(
        convert_units(&c, &adjusted.to_linear(&c).unwrap(), &watt).unwrap(),
        c.div(&watt, &c.integer(10)).unwrap()
    );
    assert!(Level::from_linear(&c, Decibel, Power, &c.integer(0), None).is_err());
    assert!(Level::new(&c, Decibel, Power, c.one(), Some(c.integer(-1))).is_err());
    assert!(Level::from_linear(&c, Decibel, Power, &watt, Some(unit(&c, "J").unwrap())).is_err());
    assert!(
        Level::from_linear(
            &c,
            Decibel,
            Power,
            &unit(&c, "Hz").unwrap(),
            Some(unit(&c, "Bq").unwrap())
        )
        .is_err()
    );
}

#[test]
fn exact_logarithmic_coordinates_round_trip() {
    let c = Context::new();
    // Ten-fold ratios on both sides of unity, for power and field scales.
    for basis in [Power, Field] {
        for exponent in -4..=4 {
            let ratio = c.pow(&c.integer(10), &c.integer(exponent)).unwrap();
            let gain = Level::from_linear(&c, Decibel, basis, &ratio, None).unwrap();
            let through_nepers = gain
                .in_unit(&c, Neper)
                .unwrap()
                .in_unit(&c, Decibel)
                .unwrap();
            assert_eq!(through_nepers.magnitude(), gain.magnitude());
            assert_eq!(through_nepers.to_linear(&c).unwrap(), ratio);
        }
    }
}
