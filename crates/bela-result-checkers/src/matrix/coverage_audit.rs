use super::*;
use bela_core::Context;
fn accept(v: Verdict) {
    assert!(matches!(v, Verdict::ProvenByExactCheck { .. }), "{v:?}");
}
fn reject(v: Verdict) {
    assert!(matches!(v, Verdict::Refuted { .. }), "{v:?}");
}
#[test]
fn matrix_hunt_mutation_audit() {
    let c = Context::new();
    let m = |v: [i64; 4]| v.map(|i| c.int(i)).to_vec();
    let mut rejected = [0; 5];
    for i in 1..=1024i64 {
        let a = m([i, 0, 0, 1]);
        let inverse = vec![c.one() / c.int(i), c.zero(), c.zero(), c.one()];
        accept(check_inverse(&a, 2, &inverse));
        let mut mutant = inverse;
        mutant[0] = &mutant[0] + c.one();
        reject(check_inverse(&a, 2, &mutant));
        rejected[0] += 1;
        let eigen = |n| MatrixClaim::Eigenvalues(vec![(c.int(i + 1), n), (c.one(), 1)]);
        let a = m([i + 1, 0, 0, 1]);
        accept(check_matrix_claim(&a, 2, &eigen(1)));
        reject(check_matrix_claim(&a, 2, &eigen(2)));
        rejected[1] += 1;
        if i <= 6 {
            let a = m([i, 1, 0, i]);
            let jordan = |delta| MatrixClaim::Jordan {
                basis: m([1, 0, 0, 1]),
                form: m([i + delta, 1, 0, i]),
            };
            accept(check_matrix_claim(&a, 2, &jordan(0)));
            reject(check_matrix_claim(&a, 2, &jordan(1)));
            rejected[2] += 1;
        }
        let a = m([0, 1, i, 1]);
        let lu = |delta: i64| MatrixClaim::Lu {
            lower: m([1 + delta, 0, 0, 1]),
            upper: m([i, 1, 0, 1]),
            permutation: vec![1, 0],
        };
        accept(check_matrix_claim(&a, 2, &lu(0)));
        reject(check_matrix_claim(&a, 2, &lu(1)));
        rejected[3] += 1;
        let a = m([i * i, i, i, 2]);
        let chol = |delta| MatrixClaim::Cholesky {
            lower: m([i + delta, 0, 1, 1]),
        };
        accept(check_matrix_claim(&a, 2, &chol(0)));
        reject(check_matrix_claim(&a, 2, &chol(1)));
        rejected[4] += 1;
    }
    assert_eq!(rejected, [1024, 1024, 6, 1024, 1024]);
    println!("matrix mutants rejected (inv, eigen, Jordan, LU, Cholesky): {rejected:?}");
}
