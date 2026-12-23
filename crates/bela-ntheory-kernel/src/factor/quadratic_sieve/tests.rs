use num_bigint::{BigInt, BigUint};

use super::linear_algebra::dependencies;
use super::{Outcome, factor, multiplier, parameters, sieve_factor};

/// The sieve splits `n` into a proper factor.
fn proper_factor_of(n: &str) {
    let n: BigUint = n.parse().expect("an integer");
    let f = sieve_factor(&n).unwrap_or_else(|| panic!("no factor of {n}"));
    assert!(
        f > BigUint::from(1u32) && f < n && (&n % &f) == BigUint::ZERO,
        "{f} is no proper factor of {n}"
    );
}

#[test]
fn splits_semiprimes_of_several_sizes() {
    // 1000000007 * 1000000009, then products of primes of 11, 13 and 15
    // digits.
    proper_factor_of("1000000016000000063");
    proper_factor_of("10000000052200000001557");
    proper_factor_of("100000000007540000000026529");
    proper_factor_of("1000000000000958000000000034077");
}

#[test]
fn splits_a_product_of_three_primes() {
    // 1000003 * 10000000000037 * 1000000000039.
    proper_factor_of("10000030000427001281001443004329");
}

#[test]
fn splits_a_square_and_a_prime_power() {
    // 1000000000000037**2 and 10000000000037**2 * 1000000000039.
    proper_factor_of("1000000000000074000000000001369");
    proper_factor_of("100000000004640000000030229000000053391");
}

#[test]
fn a_false_check_stops_the_sieve() {
    let n: BigInt = "1000000000000958000000000034077"
        .parse()
        .expect("an integer");
    assert_eq!(factor(&n, &mut || false), Outcome::Interrupted);
}

#[test]
fn a_small_or_huge_input_is_left_to_other_methods() {
    let small: BigInt = "1000000016".parse().expect("an integer");
    assert_eq!(factor(&small, &mut || true), Outcome::Failed);
    let huge = BigInt::from(10u32).pow(100) + 1;
    assert_eq!(factor(&huge, &mut || true), Outcome::Failed);
}

#[test]
fn the_multiplier_is_square_free_and_small() {
    for n in ["1000000016000000063", "122986040517537087137423816699"] {
        let n: BigUint = n.parse().expect("an integer");
        let k = multiplier::choose(&n);
        assert!(k >= 1 && k < 75, "{k}");
        assert!(
            (2..9u32).all(|d| k % (d * d) != 0),
            "{k} is not square free"
        );
    }
}

#[test]
fn the_parameters_grow_with_the_size() {
    let sizes: Vec<_> = (20..=95)
        .step_by(5)
        .map(|d| parameters::for_digits(f64::from(d)))
        .collect();
    for pair in sizes.windows(2) {
        assert!(pair[1].factor_base_size >= pair[0].factor_base_size);
        assert!(pair[1].half_interval >= pair[0].half_interval);
    }
    // Outside the table the ends hold.
    assert_eq!(parameters::for_digits(5.0), parameters::for_digits(20.0));
    assert_eq!(parameters::for_digits(200.0), parameters::for_digits(90.0));
}

#[test]
fn dependencies_cancel_every_column() {
    // Rows over four columns, with two dependencies among them.
    let rows = vec![
        vec![0, 1],
        vec![1, 2],
        vec![0, 2],
        vec![2, 3],
        vec![2, 3],
        vec![0, 1, 2, 3],
    ];
    let (found, deficit) = dependencies(&rows, 4, 8);
    assert!(!found.is_empty());
    assert_eq!(deficit, 0);
    for dependency in &found {
        let mut counts = [0u32; 4];
        for &row in dependency {
            for &column in &rows[row] {
                counts[column as usize] += 1;
            }
        }
        assert!(
            counts.iter().all(|c| c % 2 == 0),
            "{dependency:?} {counts:?}"
        );
    }
}

#[test]
fn dependencies_of_independent_rows_are_none() {
    let rows = vec![vec![0], vec![1], vec![2]];
    let (found, deficit) = dependencies(&rows, 3, 8);
    assert!(found.is_empty());
    assert!(deficit > 0);
}
