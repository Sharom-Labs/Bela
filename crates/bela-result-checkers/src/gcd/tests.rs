use super::*;
use bela_core::Context;

#[test]
fn common_divisor_must_be_greatest() {
    let c = Context::new();
    let x = c.symbol("x");
    let d = &x - 1;
    let f = &d * (&x + 2);
    let g = &d * (&x + 3);
    assert!(matches!(
        check_gcd(&f, &g, &d),
        Verdict::ProvenByExactCheck { .. }
    ));
    assert!(matches!(
        check_gcd(&f, &g, &c.one()),
        Verdict::Unknown {
            reason: "gcd greatestness claim contradicted"
        }
    ));
    assert!(matches!(
        check_gcd(&c.integer(12), &c.integer(18), &c.integer(6)),
        Verdict::ProvenByExactCheck { .. }
    ));
}
