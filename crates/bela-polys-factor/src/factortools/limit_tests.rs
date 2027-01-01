//! A limit on the work ends the arithmetic modulo a large number.
use super::*;

#[test]
fn modular_products_count_as_work() {
    let p = (BigInt::one() << 4001) - 1;
    let f: Vec<BigInt> = (1..60).map(|n| (BigInt::one() << 4000) / n).collect();
    let g: Vec<BigInt> = (1..40).map(|n| (BigInt::one() << 3999) / n).collect();
    let (result, used) = bela_par::work::limited(100_000, || {
        (0..50).try_for_each(|_| gfz::gcdex(&f, &g, &p).map(|_| ()))
    });
    assert!(result.is_err() && used.is_none());
    let (result, used) = bela_par::work::limited(u64::MAX / 4, || gfz::gcdex(&f, &g, &p));
    let (s, t, h) = result.unwrap();
    assert!(used.is_some());
    let sum = gfz::add(&gfz::mul(&s, &f, &p), &gfz::mul(&t, &g, &p), &p);
    assert_eq!(sum, h);
}
