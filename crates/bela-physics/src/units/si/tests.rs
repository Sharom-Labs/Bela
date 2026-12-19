use super::*;

#[test]
fn named_scales_use_kilograms_and_the_iau_astronomical_unit() {
    let cx = Context::new();
    let m = unit(&cx, "m").unwrap();
    let kg = unit(&cx, "kg").unwrap();
    let s = unit(&cx, "s").unwrap();
    let force = cx
        .div(
            &cx.mul([kg, m.clone()]).unwrap(),
            &cx.pow(&s, &cx.integer(2)).unwrap(),
        )
        .unwrap();
    assert_eq!(
        convert_units(&cx, &unit(&cx, "N").unwrap(), &force).unwrap(),
        force
    );
    let metres = cx.mul([cx.integer(149_597_870_700), m.clone()]).unwrap();
    assert_eq!(
        convert_units(&cx, &unit(&cx, "au").unwrap(), &m).unwrap(),
        metres
    );
    assert!(convert_units(&cx, &force, &m).is_err());
}

#[test]
fn extreme_prefixes_are_exact() {
    let cx = Context::new();
    let qm = unit(&cx, "qm").unwrap();
    let qm_large = unit(&cx, "Qm").unwrap();
    let factor = cx.pow(&cx.integer(10), &cx.integer(60)).unwrap();
    assert_eq!(
        convert_units(&cx, &qm_large, &qm).unwrap(),
        cx.mul([factor, qm]).unwrap()
    );
}

#[test]
fn same_dimension_does_not_imply_the_same_kind() {
    let cx = Context::new();
    let joule = unit(&cx, "J").unwrap();
    let (_, torque, _, _) = kinds(&cx).find(|entry| entry.0 == "torque").unwrap();
    let t = cx
        .symbol_with_quantity(
            "torque",
            &cx.set_singleton(bela_core::Compound::Reals),
            &[],
            Some(&torque),
        )
        .unwrap();
    let newton_metre = cx
        .mul([unit(&cx, "N").unwrap(), unit(&cx, "m").unwrap()])
        .unwrap();
    assert!(cx.add([t.clone(), joule.clone()]).is_err());
    // The anonymous compound N·m is compatible with either named kind.
    assert!(cx.add([t, newton_metre.clone()]).is_ok());
    assert_eq!(
        convert_units(&cx, &joule, &newton_metre).unwrap(),
        newton_metre
    );
    assert!(
        cx.add([unit(&cx, "Gy").unwrap(), unit(&cx, "Sv").unwrap()])
            .is_err()
    );
    assert!(convert_units(&cx, &unit(&cx, "kHz").unwrap(), &unit(&cx, "Bq").unwrap()).is_err());
}

#[test]
fn cycling_frequency_requires_an_explicit_angle_per_cycle() {
    use bela_core::Func;
    let cx = Context::new();
    let hz = unit(&cx, "Hz").unwrap();
    let rad = unit(&cx, "rad").unwrap();
    let rad_per_second = cx.div(&rad, &unit(&cx, "s").unwrap()).unwrap();
    let cycle = unit(&cx, "cycle").unwrap();
    assert!(cx.add([hz.clone(), rad_per_second.clone()]).is_err());
    assert!(convert_units(&cx, &hz, &rad_per_second).is_err());
    assert!(convert_units(&cx, &rad_per_second, &hz).is_err());
    let angular = cx.mul([cx.integer(3), hz, cycle]).unwrap();
    let expected = cx
        .mul([
            cx.integer(6),
            cx.special(Special::Pi),
            rad_per_second.clone(),
        ])
        .unwrap();
    assert_eq!(
        convert_units(&cx, &angular, &rad_per_second).unwrap(),
        expected
    );
    assert_eq!(
        convert_units(&cx, &angular, &unit(&cx, "SI").unwrap()).unwrap(),
        expected
    );
    let angle = cx
        .mul([cx.integer(30), unit(&cx, "degree").unwrap()])
        .unwrap();
    assert_eq!(cx.func(Func::Sin, &[angle]).unwrap(), cx.half());
    assert!(cx.add([cx.one(), rad.clone()]).is_err());
    assert!(cx.pow(&cx.integer(2), &rad).is_err());
}
