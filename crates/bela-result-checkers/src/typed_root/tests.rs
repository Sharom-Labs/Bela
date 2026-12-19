use super::{RootClaim::*, *};
use bela_core::Context;
#[test]
fn root_projection_mutation_audit() {
    let c = Context::new();
    let mut rejected = 0;
    for (op, args, wanted) in [
        (Square, vec![9], 3),
        (Cube, vec![8], 2),
        (Principal, vec![81, 4], 3),
        (Real, vec![-8, 3], -2),
        (Square, vec![0], 0),
    ] {
        let args: Vec<_> = args.into_iter().map(|n| c.int(n)).collect();
        let refs: Vec<_> = args.iter().collect();
        assert!(matches!(
            check_typed_root(op, &refs, &c.int(wanted)),
            Verdict::ProvenByExactCheck { .. }
        ));
        for bad in [
            wanted - 2,
            wanted - 1,
            wanted + 1,
            wanted + 2,
            if wanted == 0 { 4 } else { -wanted },
        ] {
            assert!(matches!(
                check_typed_root(op, &refs, &c.int(bad)),
                Verdict::Refuted { .. }
            ));
            rejected += 1;
        }
    }
    assert!(matches!(
        check_typed_root(Cube, &[&c.int(-8)], &c.int(-2)),
        Verdict::Unknown { .. }
    ));
    println!("root mutation audit: {rejected}/25 rejected");
    assert_eq!(rejected, 25);
}
