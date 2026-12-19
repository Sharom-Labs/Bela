use super::*;

#[test]
fn number_coeff_add_dispatch_is_not_a_symbol_filter() {
    let c = Context::new();
    crate::test_support::install_subsystems();
    let x = c.symbol("x");
    for value in [
        c.float(2.5),
        c.special(Special::NaN),
        c.special(Special::Infinity),
        c.special(Special::NegativeInfinity),
    ] {
        assert_eq!(c.meijer_clean(&value, &x).unwrap(), value);
    }
    for value in [
        c.int(2),
        c.special(Special::Pi),
        c.special(Special::ComplexInfinity),
    ] {
        assert_eq!(c.meijer_clean(&value, &x).unwrap(), c.zero());
    }
}
