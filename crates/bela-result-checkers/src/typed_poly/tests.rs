use super::{PolynomialClaim::*, *};
use bela_core::Context;

#[test]
fn polynomial_projection_mutation_audit() {
    let c = Context::new();
    let x = c.symbol("x");
    let one = c.one();
    let lead = c.int(2);
    let d = &lead * &x + 1;
    let q = &x + 3;
    let exact = &d * &q;
    let f = &exact + 5;
    let x2 = &x * &x;
    let modulus = &x2 - 1;
    let repeated = &modulus * &modulus;
    let cases = [
        (Degree, vec![&f, &x], c.int(2)),
        (LeadingCoefficient, vec![&f, &x], lead.clone()),
        (SquareFreePart, vec![&repeated, &x], modulus.clone()),
        (Quotient, vec![&f, &d, &x], q.clone()),
        (Remainder, vec![&f, &d, &x], c.int(5)),
        (ExactQuotient, vec![&exact, &d, &x], q.clone()),
        (PseudoQuotient, vec![&f, &d, &x], &q * 4),
        (PseudoRemainder, vec![&f, &d, &x], c.int(20)),
        (ExactPseudoQuotient, vec![&exact, &d, &x], &q * 4),
        (Inverse, vec![&x, &modulus, &x], x.clone()),
    ];
    let mut rejected = 0;
    for (op, args, wanted) in cases {
        let verdict = check_typed_polynomial(op, &args, &wanted);
        assert!(
            matches!(verdict, Verdict::ProvenByExactCheck { .. }),
            "{op:?}: {verdict:?}"
        );
        for bad in [&wanted + 1, &wanted - 1, &wanted + 2, &wanted - 2] {
            assert!(
                matches!(
                    check_typed_polynomial(op, &args, &bad),
                    Verdict::Refuted { .. }
                ),
                "{op:?}"
            );
            rejected += 1;
        }
    }
    for (op, args, bad) in [
        (ExactQuotient, vec![&f, &d, &x], q.clone()),
        (Inverse, vec![&x, &modulus, &x], &x + &modulus),
        (Degree, vec![&f, &c.symbol("y")], one),
    ] {
        assert!(
            matches!(
                check_typed_polynomial(op, &args, &bad),
                Verdict::Unknown { .. }
            ),
            "{op:?}"
        );
    }
    println!("polynomial mutation audit: {rejected}/40 rejected");
    assert_eq!(rejected, 40);
}
