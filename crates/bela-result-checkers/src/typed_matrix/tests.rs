use super::*;
use bela_core::Context;

#[test]
fn typed_matrix_mutation_audit() {
    let c = Context::new();
    let cells = |xs: &[i64]| xs.iter().map(|&x| c.int(x)).collect::<Vec<_>>();
    let mut rejected = 0;
    for (claim, expected) in [
        (TypedMatrixClaim::Eye(2), [1, 0, 0, 1]),
        (TypedMatrixClaim::Fill(2, 2, true), [1; 4]),
        (TypedMatrixClaim::Fill(2, 2, false), [0; 4]),
    ] {
        let check = |r, c, xs: &[i64]| {
            matches!(
                check_typed_matrix(claim, Dense(r, c, &cells(xs))),
                Verdict::ProvenByExactCheck { .. }
            )
        };
        assert!(check(2, 2, &expected));
        assert!(!check(1, 4, &expected));
        rejected += 1;
        for i in 0..4 {
            let mut wrong = expected;
            wrong[i] += 1;
            assert!(!check(2, 2, &wrong));
            rejected += 1;
        }
    }
    let input = cells(&[1, 2, 2, 4]);
    let a = Dense(2, 2, &input);
    for (claim, good, bad) in [
        (
            TypedMatrixClaim::Rref(a),
            [1, 2, 0, 0],
            [
                [1, 3, 0, 0],
                [2, 4, 0, 0],
                [0, 0, 1, 2],
                [1, 0, 0, 1],
                [0; 4],
            ],
        ),
        (
            TypedMatrixClaim::Copy(a),
            [1, 2, 2, 4],
            [
                [1, 2, 2, 5],
                [2, 4, 1, 2],
                [1, 3, 2, 4],
                [1, 0, 0, 1],
                [0; 4],
            ],
        ),
    ] {
        let check = |xs: &[i64]| {
            matches!(
                check_typed_matrix(claim, Dense(2, 2, &cells(xs))),
                Verdict::ProvenByExactCheck { .. }
            )
        };
        assert!(check(&good));
        for xs in bad {
            assert!(!check(&xs));
            rejected += 1;
        }
    }
    assert_eq!(rejected, 25);
    println!("typed matrix mutation audit: {rejected}/25 rejected");
}
