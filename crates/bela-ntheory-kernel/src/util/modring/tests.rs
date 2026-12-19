use super::*;

fn lcg(seed: u64) -> impl FnMut(u64) -> BigUint {
    let mut s = seed;
    move |bits| {
        let words = bits.div_ceil(64) as usize;
        let v: Vec<u64> = (0..words)
            .map(|_| {
                s = s
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                s ^ (s >> 29)
            })
            .collect();
        from_limbs(&v) >> (64 * words as u64 - bits)
    }
}

fn moduli(g: &mut impl FnMut(u64) -> BigUint) -> Vec<BigUint> {
    let mut ms = vec![];
    for bits in [65u64, 127, 128, 129, 191, 192, 300, 640, 4423] {
        ms.push((BigUint::one() << bits) - 1u32);
        ms.push((BigUint::one() << bits) - 3u32);
        ms.push((BigUint::one() << bits) - 4294967291u64);
        ms.push((BigUint::one() << bits) - ((BigUint::one() << 33u32) + 1u32));
        ms.push(g(bits) | (BigUint::one() << (bits - 1)) | BigUint::one());
    }
    ms
}

#[test]
fn ring_operations_match_bigint() {
    assert_eq!(check_ring_operations(false), 9);
}

#[test]
#[ignore = "nightly: replay every full-width modular ring trial"]
fn ring_operations_match_bigint_corpus() {
    assert_eq!(check_ring_operations(true), 225);
}

fn check_ring_operations(full: bool) -> usize {
    let mut g = lcg(31);
    let mut checked = 0;
    for (index, m) in moduli(&mut g).into_iter().enumerate() {
        let mut r = ModRing::new(&m);
        for trial in 0..5 {
            let (x, y) = (g(m.bits() + 3) % &m, g(m.bits()) % &m);
            let random_exponents = [g(70), g(70), g(70)];
            // One full-width trial per width in the gate. Rotate through
            // all five modulus shapes, preserving the audit's RNG draws.
            if !full && (index % 5 != (index / 5) % 5 || trial != 4) {
                continue;
            }
            checked += 1;
            let (a, b) = (r.encode_residue(&x), r.encode_residue(&y));
            let n = r.n();
            let mut out = vec![0u64; n];
            r.mul(&mut out, &a, &b);
            assert_eq!(r.decode_residue(&out), (&x * &y) % &m, "mul m={m}");
            r.sqr(&mut out, &a);
            assert_eq!(r.decode_residue(&out), (&x * &x) % &m, "sqr m={m}");
            let mut s = a.clone();
            r.add_assign(&mut s, &b);
            assert_eq!(r.decode_residue(&s), (&x + &y) % &m);
            let mut d = a.clone();
            r.sub_assign(&mut d, &b);
            assert_eq!(r.decode_residue(&d), (&x + &m - &y) % &m);
            for k in [0u64, 1, 2, 3, 12345, u64::MAX] {
                let mut w = a.clone();
                r.mul_word_assign(&mut w, k);
                assert_eq!(r.decode_residue(&w), (&x * k) % &m, "k={k} m={m}");
            }
            let mut w = a.clone();
            r.mul_signed_assign(&mut w, -7);
            assert_eq!(r.decode_residue(&w), (&m - (&x * 7u32) % &m) % &m);
            // m - 1 squared is 1
            let mm1 = r.encode_residue(&(&m - 1u32));
            r.sqr(&mut out, &mm1);
            assert_eq!(r.decode_residue(&out), BigUint::one());
            for (base, random) in [2u64, 3, 1 << 40].into_iter().zip(random_exponents) {
                // The full-width exponent depends only on the modulus,
                // not on the random operands. Check it once, on the
                // already-used ring, while keeping every seeded draw.
                let exponents = [BigUint::one(), BigUint::from(2u32), random];
                for e in exponents.into_iter().chain((trial == 4).then(|| &m - 1u32)) {
                    let p = r.pow_word(base, &e);
                    assert_eq!(r.decode_residue(&p), BigUint::from(base).modpow(&e, &m));
                }
            }
        }
    }
    checked
}
