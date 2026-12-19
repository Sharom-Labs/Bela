use super::*;

#[test]
fn public_permutation_length_domain() {
    let absent = permutation_length_error(None::<i64>, |_, _| -> Result<bool, ()> {
        panic!("None must not invoke comparison")
    });
    assert_eq!(absent, Ok(None));
    for k in [-7, -1, 0, 1, 3] {
        let mut comparisons = 0;
        let result = permutation_length_error(Some(BigInt::from(k)), |value, zero| {
            comparisons += 1;
            assert_eq!(zero, 0);
            Ok::<_, ()>(value < BigInt::from(zero))
        });
        assert_eq!(comparisons, 1);
        assert_eq!(result, Ok((k < 0).then_some("k cannot be negative")));
    }
    let failure = permutation_length_error(Some(2), |_, _| Err::<bool, _>("comparison"));
    assert_eq!(failure, Err("comparison"));
    // A public-domain correction must not change the private kernels.
    assert_eq!(
        permutations_of_distinct(&BigInt::from(3), Some(-1), false),
        Some(BigInt::one())
    );
    assert_eq!(
        permutations_of_distinct(&BigInt::from(3), Some(-1), true),
        None
    );
    assert_eq!(
        permutations_of_multiset(&[2, 1], Some(-1), false),
        Some(BigInt::zero())
    );
}

#[test]
fn motzkin_queries_match_the_sequence() {
    let seq = motzkin_numbers(40);
    for n in -3i64..3000 {
        let n = BigInt::from(n);
        assert_eq!(is_motzkin(&n), seq.contains(&n), "n={n}");
    }
    for (x, y) in [
        (0, 0),
        (1, 1),
        (2, 2),
        (10, 200),
        (10, 1600),
        (0, 5),
        (5, 5),
    ] {
        let (x, y) = (BigInt::from(x), BigInt::from(y));
        let mut want: Vec<BigInt> = seq[2..]
            .iter()
            .filter(|m| x <= **m && **m <= y)
            .cloned()
            .collect();
        if x <= BigInt::one() && BigInt::one() <= y {
            want.insert(0, BigInt::one());
        }
        assert_eq!(motzkin_numbers_in_range(&x, &y), want, "[{x}, {y}]");
    }
}

#[test]
fn restricted_integer_partitions_match_the_original_two_dimensional_recurrence() {
    let limit = 80usize;
    let mut table = vec![vec![BigInt::zero(); limit + 1]; limit + 1];
    table[0][0] = BigInt::one();
    for parts in 1..=limit {
        for n in parts..=limit {
            table[parts][n] = &table[parts - 1][n - 1] + &table[parts][n - parts];
        }
    }
    for n in 0..=limit {
        for (k, row) in table.iter().enumerate() {
            assert_eq!(partitions_into(n as i64, k as i64), row[n], "n={n}, k={k}");
        }
        assert_eq!(partitions_into(n as i64, -1), BigInt::zero());
    }
    assert_eq!(partitions_into(-1, -1), BigInt::zero());
    assert_eq!(partitions_into(-1, 0), BigInt::zero());
    assert_eq!(partitions_into(1000, 500), partition(500));
    let q = (i64::MAX - 5) / 6;
    for (r, residue) in [0, 0, 0, 1, 1, 2].into_iter().enumerate() {
        let expected = BigInt::from(q) * q * 3 + BigInt::from(q) * r + residue;
        assert_eq!(partitions_into(6 * q + r as i64, 3), expected);
    }
}

#[test]
fn dense_partition_coefficients_match_recursive_enumeration() {
    for a in 0..=3 {
        for b in 0..=3 {
            for c in 0..=3 {
                let counts = [a, 0, b, c];
                for k in std::iter::once(None).chain((0..=a + b + c + 1).map(Some)) {
                    let expected = count_parts(&counts, &counts, k, &mut Memo::new());
                    assert_eq!(
                        dense_multiset_partitions(&counts, k),
                        Some(expected.clone())
                    );
                    assert_eq!(multiset_partitions(&counts, k), expected);
                }
            }
        }
    }
}

#[test]
fn dense_partition_counts_are_unbounded_in_value_but_bounded_in_work() {
    let expected = partition(500);
    assert!(expected > BigInt::from(u64::MAX));
    assert_eq!(multiset_partitions(&[500], None), expected);
    assert!(dense_multiset_partitions(&[1; 20], None).is_none());
    assert_eq!(multiset_partitions(&[1; 20], None), bell(20));
    assert!(dense_multiset_partitions(&[u64::MAX], None).is_none());
    assert!(dense_multiset_partitions(&[], Some(100_000)).is_none());
    assert_eq!(multiset_partitions(&[u64::MAX], Some(1)), BigInt::one());
    assert_eq!(multiset_partitions(&[2, 0, 3], Some(5)), BigInt::one());
}

#[test]
fn terminal_partition_bounds_respect_lexicographic_order() {
    for (rem, max, k, expected) in [
        (vec![2, 2], vec![1, 1], 1, 0),
        (vec![0, 2], vec![1, 0], 1, 1),
        (vec![1, 2], vec![0, 3], 3, 0),
        (vec![1, 2], vec![1, 0], 3, 1),
        (vec![1, 2], vec![1, 2], 4, 0),
    ] {
        assert_eq!(
            count_parts(&rem, &max, Some(k), &mut Memo::new()),
            BigInt::from(expected)
        );
    }
    assert_eq!(multiset_partitions(&[2, 2], None), BigInt::from(9));
    for (k, expected) in [1, 4, 3, 1].into_iter().enumerate() {
        assert_eq!(
            multiset_partitions(&[2, 2], Some(k as u64 + 1)),
            BigInt::from(expected)
        );
    }
}
