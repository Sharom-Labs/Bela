use super::*;

fn ints(f: &[Coef]) -> Vec<i64> {
    f.iter()
        .map(|c| i64::try_from(c.as_int()).unwrap())
        .collect()
}

#[test]
fn chebyshev_hermite() {
    let k = Dom::ZZ;
    assert_eq!(ints(&dup_chebyshevt(4, &k)), [8, 0, -8, 0, 1]);
    assert_eq!(ints(&dup_chebyshevu(3, &k)), [8, 0, -4, 0]);
    assert_eq!(ints(&dup_hermite(3, &k)), [8, 0, -12, 0]);
    assert_eq!(ints(&dup_hermite_prob(4, &k)), [1, 0, -6, 0, 3]);
    assert_eq!(ints(&dup_spherical_bessel_fn(2, &k)), [3, 0, -1, 0]);
    // the product form agrees with the recurrence
    for n in [64, 65, 100, 129] {
        assert_eq!(dup_chebyshevt_prod(n, &k), dup_chebyshevt_rec(n, &k));
    }
}
