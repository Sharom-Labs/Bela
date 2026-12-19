use super::{IntegerClaim::*, *};
use bela_core::Context;

#[test]
fn integer_projection_mutation_audit() {
    let c = Context::new();
    let cases = [
        (NextPrime, vec![11], 13),
        (PrevPrime, vec![11], 7),
        (Prime, vec![256], 1619),
        (PrimePi, vec![10], 4),
        (Primorial, vec![4], 210),
        (ModInverse, vec![3, 7], 5),
        (Multiplicity, vec![4, 64], 3),
        (Lcm, vec![12, 18], 36),
        (DivisorCount, vec![12], 6),
        (Trailing, vec![40], 3),
        (Mobius, vec![30], -1),
        (Mobius, vec![12], 0),
        (ReducedTotient, vec![8], 2),
        (Totient, vec![12], 4),
    ];
    let mut rejected = 0;
    for (op, args, wanted) in cases {
        let args: Vec<_> = args.into_iter().map(|n| c.int(n)).collect();
        let refs: Vec<_> = args.iter().collect();
        assert!(
            matches!(
                check_typed_integer(op, &refs, &c.int(wanted)),
                Verdict::ProvenByExactCheck { .. }
            ),
            "{op:?}"
        );
        for delta in [-2, -1, 1, 2, 7] {
            assert!(
                matches!(
                    check_typed_integer(op, &refs, &c.int(wanted + delta)),
                    Verdict::Refuted { .. }
                ),
                "{op:?}: {delta}"
            );
            rejected += 1;
        }
    }
    for (op, a, b) in [(ModInverse, 6, 9), (Multiplicity, 1, 12)] {
        assert!(matches!(
            check_typed_integer(op, &[&c.int(a), &c.int(b)], &c.one()),
            Verdict::Unknown { .. }
        ));
    }
    println!("integer mutation audit: {rejected}/70 rejected");
    assert_eq!(rejected, 70);
}
