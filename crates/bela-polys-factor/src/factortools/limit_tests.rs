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
    let (whole, used) = bela_par::work::limited(u64::MAX, || dup_zz_factor_rust(&f, true)).unwrap();
    let whole = whole.unwrap();
    assert_eq!(whole.1.len(), 2);
    for part in 1..20 {
        let limit = used * part / 20;
        let result = bela_par::work::limited(limit, || dup_zz_factor_rust(&f, true));
        assert!(result.is_none(), "{part}");
    }
    // The work differs by less than 1% from run to run.
    let enough = used + used / 50;
    let (result, _) = bela_par::work::limited(enough, || dup_zz_factor_rust(&f, true)).unwrap();
    assert_eq!(result.unwrap(), whole);
}

#[test]
fn modular_products_count_as_work() {
    let p = (BigInt::one() << 4001) - 1;
    let f: Vec<BigInt> = (1..60).map(|n| (BigInt::one() << 4000) / n).collect();
    let g: Vec<BigInt> = (1..40).map(|n| (BigInt::one() << 3999) / n).collect();
    let result = bela_par::work::limited(100_000, || {
        (0..50).try_for_each(|_| gfz::gcdex(&f, &g, &p).map(|_| ()))
    });
    assert!(result.is_none());
    let (result, _) = bela_par::work::limited(u64::MAX / 4, || gfz::gcdex(&f, &g, &p)).unwrap();
    let (s, t, h) = result.unwrap();
    let sum = gfz::add(&gfz::mul(&s, &f, &p), &gfz::mul(&t, &g, &p), &p);
    assert_eq!(sum, h);
}
