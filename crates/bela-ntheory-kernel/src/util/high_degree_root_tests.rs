use super::*;

#[test]
fn small_roots_and_neighbors_have_exact_bounds() {
    for (base, degree) in [
        (2u64, 1100),
        (5, 997),
        (17, 521),
        ((1 << 31) + 7, 101),
        ((1 << 32) - 1, 37),
    ] {
        let root = BigInt::from(base);
        let power = root.pow(degree);
        for offset in [-1, 0, 1] {
            let input = &power + offset;
            let (actual, exact) = iroot(&input, degree);
            let expected = if offset < 0 { &root - 1 } else { root.clone() };
            assert_eq!(
                actual, expected,
                "base={base}, degree={degree}, offset={offset}"
            );
            assert_eq!(exact, offset == 0);
            assert!(actual.pow(degree) <= input);
            assert!((&actual + BigInt::one()).pow(degree) > input);
        }
    }
}

#[test]
fn scaled_newton_seeds_certify_wide_roots() {
    let cases: [(BigInt, u32); 3] = [
        ((BigInt::one() << 40) + 13, 41),
        (big(3).pow(40) + 7, 293),
        ((BigInt::one() << 1100) + 91, 101),
    ];
    for (root, degree) in cases {
        let power = root.pow(degree);
        for offset in [-1, 0, 1] {
            let input = &power + offset;
            let expected = if offset < 0 { &root - 1 } else { root.clone() };
            let (actual, exact) = iroot(&input, degree);
            assert_eq!(actual, expected);
            assert_eq!(exact, offset == 0);
            assert!(actual.pow(degree) <= input);
            assert!((&actual + BigInt::one()).pow(degree) > input);
        }
    }
}

#[test]
fn estimates_on_both_sides_are_corrected() {
    let power = big(5).pow(997);
    for seed in [3, 4, 5, 6, 7] {
        for offset in [-1, 0, 1] {
            let expected = if offset < 0 { big(4) } else { big(5) };
            assert_eq!(
                iroot_small_base(&(&power + offset), 997, seed),
                (expected, offset == 0)
            );
        }
    }
}

#[test]
fn arbitrary_large_inputs_match_the_general_root_and_edge_semantics() {
    let mut state = 1234567u64;
    for _ in 0..80 {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
        let degree = (state % 151 + 80) as u32;
        let base = state % (1 << 20) + 2;
        let input = BigInt::from(base).pow(degree) + BigInt::from(state % 97);
        let expected = input.nth_root(degree);
        assert_eq!(
            iroot(&input, degree),
            (expected.clone(), expected.pow(degree) == input)
        );
    }
    for value in [BigInt::zero(), BigInt::one(), big(2), BigInt::one() << 1200] {
        for degree in [1, 2, 3, 1200, u32::MAX] {
            let expected = value.nth_root(degree);
            assert_eq!(
                iroot(&value, degree),
                (expected.clone(), expected.pow(degree) == value)
            );
        }
    }
    assert_eq!(iroot(&big(-27), 3), (big(-3), true));
    assert!(std::panic::catch_unwind(|| iroot(&big(-1), 2)).is_err());
    assert!(std::panic::catch_unwind(|| iroot(&big(2), 0)).is_err());
}
