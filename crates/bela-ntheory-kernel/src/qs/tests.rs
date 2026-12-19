use super::*;

fn base() -> Vec<FactorBaseElem> {
    [2, 3, 5]
        .into_iter()
        .map(|prime| FactorBaseElem {
            prime,
            tmem_p: 1,
            log_p: 1,
            soln1: None,
            soln2: None,
            b_ainv: vec![],
        })
        .collect()
}

#[test]
fn word_rows_eliminate_as_bigint_rows() {
    // The bit-row elimination multiplies the same relations as SymPy's
    // integer rows (kept for negative rows): equal factors, in order.
    let mut state = 0x2545_f491_4f6c_dd1du64;
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    let n = big(1_000_003) * big(999_983) * big(65_537);
    for (rows, col) in [(12, 10), (70, 64), (150, 130), (40, 200)] {
        let rels: Vec<Relation> = (0..rows)
            .map(|_| {
                let mut vec = BigInt::zero();
                for _ in 0..col / 3 {
                    vec |= BigInt::one() << (next() % col as u64);
                }
                let u = BigInt::from(next() % 1_000_000_000) + 2;
                let w = BigInt::from(next() % 1_000_000) + 1;
                (u, &w * &w, vec)
            })
            .collect();
        assert_eq!(
            find_factor(&n, &rels, col),
            find_factor_signed(&n, &rels, col)
        );
    }
}

#[test]
fn zero_is_not_a_smooth_relation() {
    let fb = base();
    for len in 0..=fb.len() {
        assert_eq!(check_smoothness(&big(0), &fb[..len]), (big(0), big(0)));
    }
    assert_eq!(check_smoothness(&big(-360), &fb), (big(11), big(1)));
    assert_eq!(check_smoothness(&big(42), &fb), (big(6), big(7)));
}

#[test]
fn a_vanishing_sieve_polynomial_is_skipped() {
    let n = big(25);
    let poly = SievePolynomial::new(big(1), big(5), &n);
    assert!(poly.eval_v(0).is_zero());
    let (smooth, _) = trial_division_stage(&n, 1, &base(), &[0, 0, 0], &poly, &mut vec![], 100.0);
    assert_eq!(smooth.len(), 1);
    assert_eq!(smooth[0], (big(4), big(-9), big(1)));
}
