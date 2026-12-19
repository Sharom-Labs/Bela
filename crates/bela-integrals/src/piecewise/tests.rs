use super::*;
use crate::expr::Context;

#[test]
fn undefined_interval_contribution_preserves_finite_prefix() {
    let c = Context::new();
    crate::test_support::install_subsystems();
    let (x, z) = (c.symbol("x"), c.symbol("z"));
    let condition = c
        .relational(Compound::StrictLessThan, &x, &c.one())
        .unwrap();
    let primitive = c.piecewise(
        vec![
            (c.mul_(vec![c.integer(2), x.clone()]), condition),
            (c.nan(), c.boolean(true)),
        ],
        true,
    );
    let value = c
        .piecewise_eval_interval(&primitive, &x, Some(&c.zero()), Some(&z))
        .unwrap();
    for n in -4..=8 {
        let endpoint = c.rational(n, 2).unwrap();
        let got = c.subs_(&value, &z, &endpoint).unwrap();
        let expected = if n <= 2 { c.integer(n) } else { c.nan() };
        assert_eq!(got, expected, "endpoint {n}/2");
    }
}
