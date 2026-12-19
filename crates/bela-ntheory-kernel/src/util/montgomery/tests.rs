use super::*;

/// A small deterministic generator (no `rand` dependency needed).
struct Lcg(u64);
impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0 ^ (self.0 >> 29)
    }
    fn big(&mut self, bits: u64) -> BigUint {
        let words = bits.div_ceil(64) as usize;
        let v: Vec<u64> = (0..words).map(|_| self.next()).collect();
        let x = from_limbs(&v);
        x >> (64 * words as u64 - bits)
    }
}

#[test]
fn matches_num_bigint() {
    let mut g = Lcg(12345);
    for bits in [1u64, 2, 63, 64, 65, 127, 128, 129, 200, 511, 512, 1000] {
        for _ in 0..4 {
            let mut m = g.big(bits);
            if m.is_zero() {
                m = BigUint::one();
            }
            for mm in [
                m.clone(),
                &m | BigUint::one(),
                (&m >> 1u32) << 1u32,
                &m << 7u32,
            ] {
                if mm.is_zero() {
                    continue;
                }
                let x = g.big(bits + 10);
                for e in [
                    BigUint::zero(),
                    BigUint::one(),
                    BigUint::from(2u32),
                    g.big(5),
                    g.big(70),
                    g.big(bits),
                ] {
                    assert_eq!(
                        modpow_biguint(&x, &e, &mm),
                        x.modpow(&e, &mm),
                        "x={x} e={e} m={mm}"
                    );
                }
            }
        }
    }
}

#[test]
fn signed_matches_num_bigint() {
    let mut g = Lcg(99);
    for bits in [3u64, 64, 65, 190, 700] {
        for _ in 0..10 {
            let m = BigInt::from(g.big(bits)) + 1;
            for sign in [1i32, -1] {
                let b = BigInt::from(g.big(bits + 3)) * sign;
                for e in [0u64, 1, 2, 3, 77, 1 << 40] {
                    let e = BigInt::from(e);
                    assert_eq!(modpow_bigint(&b, &e, &m), b.modpow(&e, &m), "{b} {e} {m}");
                }
            }
        }
    }
}

#[test]
fn edge_cases() {
    let m = (BigUint::one() << 200u32) - 1u32; // odd
    assert_eq!(
        modpow_biguint(&BigUint::zero(), &BigUint::zero(), &m),
        BigUint::one()
    );
    assert_eq!(
        modpow_biguint(&BigUint::zero(), &BigUint::from(5u32), &m),
        BigUint::zero()
    );
    assert_eq!(
        modpow_biguint(&(&m - 1u32), &BigUint::from(2u32), &m),
        BigUint::one()
    );
    assert_eq!(
        modpow_biguint(&m, &BigUint::from(3u32), &m),
        BigUint::zero()
    );
    let p2 = BigUint::one() << 130u32;
    let x = BigUint::from(6u32);
    for e in [1u32, 2, 64, 129, 130, 131, 1000] {
        let e = BigUint::from(e);
        assert_eq!(modpow_biguint(&x, &e, &p2), x.modpow(&e, &p2));
        assert_eq!(
            modpow_biguint(&x, &e, &(&p2 * 3u32)),
            x.modpow(&e, &(&p2 * 3u32))
        );
    }
    assert_eq!(
        modpow_biguint(&x, &BigUint::from(9u32), &BigUint::one()),
        BigUint::zero()
    );
}
