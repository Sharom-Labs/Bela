//! A limit ends each stage of factoring, soon after it is used up.

use super::*;

#[test]
fn a_limit_ends_factoring_at_each_stage() {
    let mut state = 9_u64;
    let mut polynomial = |n: usize| -> Dup {
        let mut f: Dup = (0..=n)
            .map(|_| {
                state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
                cz((state >> 40) as i64 % 99)
            })
            .collect();
        f[0] = cz(1);
        f
    };
    let f = dup_mul(&polynomial(24), &polynomial(24), &ZZ);
    let (whole, used) = bela_par::work::limited(u64::MAX, || dup_zz_factor_rust(&f, true));
    let (whole, used) = (whole.unwrap(), used.unwrap());
    assert_eq!(whole.1.len(), 2);
    for part in 1..20 {
        let limit = used * part / 20;
        let (result, finished) = bela_par::work::limited(limit, || dup_zz_factor_rust(&f, true));
        assert!(result.is_err() && finished.is_none(), "{part}");
    }
    let (result, _) = bela_par::work::limited(used + 1, || dup_zz_factor_rust(&f, true));
    assert_eq!(result.unwrap(), whole);
}
