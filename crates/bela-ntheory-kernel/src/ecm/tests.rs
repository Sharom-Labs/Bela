use super::*;

fn reference_ladder(p: &Point, k: &BigInt) -> Point {
    let mut q = p.clone();
    let mut r = p.double();
    for i in (0..k.bits().saturating_sub(1)).rev() {
        if k.bit(i) {
            q = r.add(&q, p);
            r = r.double();
        } else {
            r = q.add(&r, p);
            q = q.double();
        }
    }
    q
}

#[test]
fn borrowed_curve_ladder_preserves_coordinates() {
    for modulus in [
        big(-101),
        big(1),
        big(2),
        big(4),
        big(101),
        big(1009),
        (BigInt::one() << 64) - 1,
        (BigInt::one() << 64) + 1,
        (BigInt::one() << 127) - 1,
        (BigInt::one() << 128) - 1,
        (BigInt::one() << 128) + 1,
    ] {
        for (x, z, a24) in [
            (10, 17, 3),
            (0, 1, 3),
            (19, 0, 3),
            (-27, 43, 3),
            (-27, 43, -5),
            (10, 17, 0),
        ] {
            let p = Point::new(big(x), big(z), big(a24), modulus.clone());
            let mut scalars: Vec<BigInt> = [-127, -3, -1, 0, 1, 2, 3, 4, 5, 31, 127, 1024]
                .into_iter()
                .map(big)
                .collect();
            scalars.push((BigInt::one() << 80) + 12345);
            for scalar in scalars {
                let got = p.mont_ladder(&scalar);
                let expected = reference_ladder(&p, &scalar);
                assert_eq!(got.x, expected.x);
                assert_eq!(got.z, expected.z);
                assert_eq!(got.a_24, p.a_24);
                assert_eq!(got.modulus, p.modulus);
            }
        }
    }
}

fn at_threads<R>(n: usize, f: impl FnOnce() -> R) -> R {
    let old = bela_par::set_thread_override(Some(n));
    let r = f();
    bela_par::set_thread_override(old);
    r
}

/// Curve waves give the serial factor (the lowest-index curve that
/// finds one), the serial failure when no curve does, and the serial
/// factor list; also with an even modulus (classic stage two).
#[test]
fn curve_waves_equal_serial() {
    let n = big(1000000007) * big(998244353);
    let n3 = &n * big(1000000009);
    let even = &n * 2;
    for (m, b1, b2, curves, seed) in [
        (&n, 2000, 20000, 200, 7),
        (&n, 2000, 20000, 200, 8),
        (&n3, 2000, 20000, 200, 1),
        (&n, 200, 2000, 3, 1),
        (&even, 1000, 10000, 50, 5),
    ] {
        let seed = big(seed);
        let serial = at_threads(1, || ecm_one_factor(m, b1, b2, curves, &seed));
        for k in [2, 3, 4] {
            let before = bela_par::regions_run();
            let par = at_threads(k, || ecm_one_factor(m, b1, b2, curves, &seed));
            assert_eq!(par, serial, "{m} at {k} threads");
            assert!(bela_par::regions_run() > before, "no region");
        }
    }
    let serial = at_threads(1, || ecm(&n3, 2000, 20000, 200, &big(3)));
    assert_eq!(
        at_threads(4, || ecm(&n3, 2000, 20000, 200, &big(3))),
        serial
    );
}
