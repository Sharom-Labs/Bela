use bela_core::{Context, Func};

#[test]
fn multiple_derivatives_lower_the_true_remainder_order() {
    bela_engine::install_all();
    let c = Context::new();
    let x = c.symbol("x");
    let exp = c.func(Func::Exp, std::slice::from_ref(&x)).unwrap();
    for count in 1..=4 {
        let d = c
            .derivative(&exp, &[(x.clone(), c.integer(count))], false)
            .unwrap();
        let actual = c
            .nseries(&d, Some(&x), &c.zero(), 6, "+", None, &c.zero())
            .unwrap();
        let remainder = c.get_o(&actual).unwrap();
        let expected = c
            .order(
                &c.pow(&x, &c.integer(6 - count)).unwrap(),
                Some(&[(x.clone(), c.zero())]),
            )
            .unwrap();
        assert_eq!(remainder, expected);
    }
}

#[test]
fn affine_change_preserves_derivative_coordinate() -> bela_core::Result<()> {
    bela_engine::install_all();
    let c = Context::new();
    let x = c.symbol("x");
    let exp = c.func(Func::Exp, std::slice::from_ref(&x))?;
    let h = c.sub(&x, &c.one())?;
    let polynomial = c.add([
        c.one(),
        h.clone(),
        c.mul([c.rational(1, 2)?, c.pow(&h, &c.integer(2))?])?,
    ])?;
    let expected = c.mul([c.func(Func::Exp, &[c.one()])?, polynomial])?;
    for count in 1..=3 {
        let d = c.derivative(&exp, &[(x.clone(), c.integer(count))], false)?;
        for direction in ["+", "-"] {
            let series = c.series(&d, Some(&x), &c.one(), 3, direction, None, &c.zero())?;
            let actual = c.doit(&series)?;
            assert_eq!(
                c.expand(&c.sub(&c.remove_o(&actual), &expected)?)?,
                c.zero()
            );
            assert_eq!(
                c.get_o(&actual),
                Some(c.order(&c.pow(&h, &c.integer(3))?, Some(&[(x.clone(), c.one())]))?)
            );
        }
    }
    Ok(())
}
