use super::*;

#[test]
fn relativistic_kinetic_energy_keeps_fixed_mass_and_speed_scale() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let v = c.symbol("v");
    let light_speed = c.symbol("c");
    let mass = c.symbol("m");
    let ratio = c.div(&v, &light_speed).unwrap();
    let rest = c
        .mul([mass, c.pow(&light_speed, &c.int_(2)).unwrap()])
        .unwrap();
    let gamma = c
        .pow(
            &c.sub(&c.one(), &c.pow(&ratio, &c.int_(2)).unwrap())
                .unwrap(),
            &c.rational(-1, 2).unwrap(),
        )
        .unwrap();
    let energy = c
        .mul([rest.clone(), c.sub(&gamma, &c.one()).unwrap()])
        .unwrap();
    let series = Family::new(&c, &energy, &v, &light_speed)
        .unwrap()
        .expand(&c, 4)
        .unwrap();
    let expected = c
        .mul([
            rest,
            c.add([
                c.mul([
                    c.rational(1, 2).unwrap(),
                    c.pow(&ratio, &c.int_(2)).unwrap(),
                ])
                .unwrap(),
                c.mul([
                    c.rational(3, 8).unwrap(),
                    c.pow(&ratio, &c.int_(4)).unwrap(),
                ])
                .unwrap(),
            ])
            .unwrap(),
        ])
        .unwrap();
    assert!(
        c.expand(&c.sub(&series.terms, &expected).unwrap())
            .unwrap()
            .is_zero()
    );
    assert_eq!(
        order_expr(&series.big_o.unwrap()).unwrap(),
        &c.pow(&ratio, &c.int_(6)).unwrap()
    );
}

#[test]
fn a_folded_numeric_quantity_is_not_invented_as_a_variable() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    assert!(Family::new(&c, &c.int_(42), &c.int_(2), &c.int_(3)).is_err());
}
