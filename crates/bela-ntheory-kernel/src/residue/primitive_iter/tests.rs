use super::*;

mod reference {
    use super::*;
    /// `_primitive_root_prime_iter(p)`: the primitive roots of the odd prime
    /// `p`, the least first (then in no particular order).
    pub fn primitive_root_prime_iter(p: &BigInt) -> Vec<BigInt> {
        let g = least_primitive_root_prime(p);
        if *p == big(3) {
            return vec![g];
        }
        let pm1: BigInt = p - 1;
        let mut out = vec![g.clone()];
        let mut k = big(3);
        while k < *p {
            if pm1.gcd(&k).is_one() {
                out.push(g.modpow(&k, p));
            }
            k += 2;
        }
        out
    }

    /// `_primitive_root_prime_power_iter(p, e)`.
    pub fn primitive_root_prime_power_iter(p: &BigInt, e: u32) -> Vec<BigInt> {
        if e == 1 {
            return primitive_root_prime_iter(p);
        }
        let p2: BigInt = p * p;
        let pe = num_traits::pow(p.clone(), e as usize);
        let mut out = vec![];
        for g in primitive_root_prime_iter(p) {
            // pow(g, 2 - p, p2) is the inverse power g**(p - 2) mod p**2.
            let ginv = crate::util::pow_mod(&g, &(2 - p), &p2).unwrap_or_default();
            let t = (&g - ginv).mod_floor(&p2);
            // Lift offsets are ordinary nonnegative integers below p**e.
            // Keep the same enumeration order without allocating BigInts for
            // each loop counter and each intermediate sum.
            if let (Some(p), Some(p2), Some(pe), Some(g), Some(t)) =
                (p.to_u64(), p2.to_u64(), pe.to_u64(), g.to_u64(), t.to_u64())
            {
                let mut k = 0;
                while k < p2 {
                    if k != t {
                        let base = g + k;
                        let mut m = 0;
                        while m < pe {
                            out.push(BigInt::from(base + m));
                            m += p2;
                        }
                    }
                    k += p;
                }
                continue;
            }
            let mut k = BigInt::zero();
            while k < p2 {
                if k != t {
                    let mut m = BigInt::zero();
                    while m < pe {
                        out.push(&g + &k + &m);
                        m += &p2;
                    }
                }
                k += p;
            }
        }
        out
    }

    /// `_primitive_root_prime_power2_iter(p, e)`: the primitive roots of
    /// `2*p**e`.
    pub fn primitive_root_prime_power2_iter(p: &BigInt, e: u32) -> Vec<BigInt> {
        let pe = num_traits::pow(p.clone(), e as usize);
        primitive_root_prime_power_iter(p, e)
            .into_iter()
            .map(|g| if g.is_odd() { g } else { g + &pe })
            .collect()
    }
}

#[test]
fn streamed_values_preserve_vector_enumeration_order_and_count() {
    for p in [3, 5, 7, 11, 13] {
        let p = big(p);
        for e in 1..4 {
            for doubled in [false, true] {
                let expected = if doubled {
                    reference::primitive_root_prime_power2_iter(&p, e)
                } else {
                    reference::primitive_root_prime_power_iter(&p, e)
                };
                let mut roots = PrimitiveRootIter::new(p.clone(), e, doubled);
                let actual: Vec<_> = roots
                    .by_ref()
                    .map(PrimitiveRootValue::into_bigint)
                    .collect();
                assert_eq!(actual, expected, "p={p}, e={e}, doubled={doubled}");
                let collected = if doubled {
                    primitive_root_prime_power2_iter(&p, e)
                } else {
                    primitive_root_prime_power_iter(&p, e)
                };
                assert_eq!(collected, expected);
                // Exercise the generic BigInt lift transitions against the
                // same independent reference, including offset exclusions.
                let mut generic = PrimitiveRootIter::new(p.clone(), e, doubled);
                let mut actual = vec![];
                while let Some(value) = generic.next() {
                    actual.push(value.into_bigint());
                    if let Some(Lift::Word { g, t, k, m, .. }) = &generic.lift {
                        generic.lift = Some(Lift::Big {
                            g: BigInt::from(*g),
                            t: BigInt::from(*t),
                            k: BigInt::from(*k),
                            m: BigInt::from(*m),
                        });
                    }
                }
                assert_eq!(actual, expected);
                assert!(roots.next().is_none());
                assert!(roots.next().is_none());
            }
        }
    }
}

#[test]
fn arbitrary_precision_moduli_produce_finite_prefixes_without_enumerating_the_root_set() {
    let pe = num_traits::pow(big(3), 41);
    for doubled in [false, true] {
        let roots = PrimitiveRootIter::new(big(3), 41, doubled);
        for (i, root) in roots.take(16).enumerate() {
            let value = big(2 + 9 * i as i64);
            let expected = if doubled && value.is_even() {
                value + &pe
            } else {
                value
            };
            assert_eq!(root.into_bigint(), expected);
        }
    }
}

#[test]
fn doubling_a_word_residue_promotes_on_overflow() {
    let pe = num_traits::pow(big(3), 40);
    let value = pe.to_u64().unwrap() - 7;
    assert!(value.checked_add(pe.to_u64().unwrap()).is_none());
    let lifted = PrimitiveRootValue::Word(value).doubled(&pe);
    assert_eq!(lifted.into_bigint(), BigInt::from(value) + &pe);
    let mut roots = PrimitiveRootIter::new(big(3), 40, true);
    roots.next().unwrap();
    let Some(Lift::Word { m, .. }) = &mut roots.lift else {
        panic!("word lift expected")
    };
    *m = pe.to_u64().unwrap() - 9;
    assert_eq!(
        roots.next().unwrap().into_bigint(),
        BigInt::from(value) + pe
    );
    assert_eq!(roots.next().unwrap().into_bigint(), big(5));
}
