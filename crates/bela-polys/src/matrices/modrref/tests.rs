use super::*;

fn q(n: i64, d: i64) -> BigRational {
    BigRational::new(BigInt::from(n), BigInt::from(d))
}

#[test]
fn small_forms() {
    // [[1, 2, 3], [2, 4, 7]] -> [[1, 2, 0], [0, 0, 1]], pivots (0, 2)
    let a = vec![
        vec![q(1, 1), q(2, 1), q(3, 1)],
        vec![q(2, 1), q(4, 1), q(7, 1)],
    ];
    let (r, p) = rref_qq_multimodular(&a, 3).unwrap();
    assert_eq!(p, vec![0, 2]);
    assert_eq!(r[0], vec![q(1, 1), q(2, 1), q(0, 1)]);
    // [[1/2, 1/3], [1/4, 1/5]] is invertible.
    let a = vec![
        vec![q(1, 2), q(1, 3), q(1, 7)],
        vec![q(1, 4), q(1, 5), q(2, 9)],
    ];
    let (r, p) = rref_qq_multimodular(&a, 3).unwrap();
    assert_eq!(p, vec![0, 1]);
    // x = (1/7*1/5 - 1/3*2/9) / (1/2*1/5 - 1/3*1/4)
    let det = q(1, 10) - q(1, 12);
    assert_eq!(r[0][2], (q(1, 35) - q(2, 27)) / det.clone());
    assert_eq!(r[1][2], (q(1, 9) - q(1, 28)) / det);
}

fn at_threads<R>(n: usize, f: impl FnOnce() -> R) -> R {
    let old = bela_par::set_thread_override(Some(n));
    let r = f();
    bela_par::set_thread_override(old);
    r
}

/// Waves of primes give the serial form, including an unlucky first
/// prime (rows equal modulo 2147483647, a smaller rank there) and a
/// rank-deficient matrix.
#[test]
fn parallel_forms_equal_serial() {
    let mut s = 3u64;
    let mut next = |m: u64| {
        s = s
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((s >> 33) % m) as i64
    };
    let mut a: Vec<Vec<BigRational>> = (0..30)
        .map(|_| (0..34).map(|_| q(next(2001) - 1000, next(7) + 1)).collect())
        .collect();
    let mut unlucky = a.clone();
    unlucky[1] = unlucky[0].clone();
    unlucky[1][5] += q(2147483647, 1);
    let mut deficient = a.clone();
    deficient[7] = deficient[3]
        .iter()
        .zip(&deficient[4])
        .map(|(x, y)| x * q(2, 3) - y)
        .collect();
    a[0][0] = q(0, 1);
    for m in [&a, &unlucky, &deficient] {
        let serial = at_threads(1, || rref_with(m, 34, 0));
        assert!(serial.is_some());
        for k in [2, 4] {
            let before = bela_par::regions_run();
            let par = at_threads(k, || rref_with(m, 34, 0));
            assert_eq!(at_threads(k, || rref_qq_multimodular(m, 34)), serial);
            assert!(bela_par::regions_run() > before, "no region");
            assert_eq!(par, serial);
        }
    }
}
