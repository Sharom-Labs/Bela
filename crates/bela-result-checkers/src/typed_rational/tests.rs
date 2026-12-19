use super::{RationalClaim::*, *};
use bela_core::Context;
#[test]
fn rational_projection_mutation_audit() {
    let c = Context::new();
    let x = c.symbol("x");
    let u = &x + 1;
    let v = &x - 1;
    let quotient = &c.one() / (&x * &u);
    let apart = &c.one() / &x - &c.one() / &u;
    let expanded = &x * &x + &x;
    let factored = &x * &u;
    let canceled = (&x * &x - 1) / &v;
    let added = &c.one() / &x + &c.one() / &u;
    let together = (&x * 2 + 1) / (&x * &u);
    let cases = [
        (Cancel, vec![&canceled], &u),
        (Apart, vec![&quotient, &x], &apart),
        (Together, vec![&added], &together),
        (FactorTerms, vec![&expanded], &factored),
    ];
    let mut rejected = 0;
    for (op, args, right) in cases {
        let ok = check_rational_rewrite(op, &args, right);
        assert!(
            matches!(ok, Verdict::ProvenByExactCheck { .. }),
            "{op:?}: {ok:?}"
        );
        for bad in [right + 1, right - 1, right * 2, right * 3] {
            assert!(
                matches!(
                    check_rational_rewrite(op, &args, &bad),
                    Verdict::Refuted { .. }
                ),
                "{op:?}"
            );
            rejected += 1;
        }
    }
    let spurious_hole = (&x * &x - 1) / &v;
    assert!(matches!(
        check_rational_rewrite(Cancel, &[&u], &spurious_hole),
        Verdict::Unknown { .. }
    ));
    rejected += 1;
    for (op, args, bad) in [
        (Cancel, vec![&canceled], &canceled),
        (Apart, vec![&quotient, &x], &quotient),
        (Together, vec![&added], &added),
    ] {
        assert!(
            matches!(
                check_rational_rewrite(op, &args, bad),
                Verdict::Unknown { .. }
            ),
            "{op:?}"
        );
        rejected += 1;
    }
    println!("rational rewrite mutation audit: {rejected}/20 rejected");
    assert_eq!(rejected, 20);
}
