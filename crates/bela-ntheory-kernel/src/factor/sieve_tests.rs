//! `factorint` on cofactors that only the quadratic sieve reaches.
use super::*;

/// The product of a factorization.
fn product(factors: &Factors) -> BigInt {
    factors
        .0
        .iter()
        .map(|(p, e)| num_traits::pow(p.clone(), *e as usize))
        .product()
}

/// `factorint(n)`, checked: every factor prime, the product `n`.
fn checked(n: &BigInt) -> Vec<(BigInt, u32)> {
    let factors = factorint(n);
    let as_factors = Factors(
        factors
            .iter()
            .map(|(p, e)| (p.clone(), u64::from(*e)))
            .collect(),
    );
    assert_eq!(
        &product(&as_factors),
        n,
        "the factors of {n} do not multiply back"
    );
    for (p, _) in &factors {
        assert!(isprime(p), "{p} is no prime factor of {n}");
    }
    factors
}

#[test]
fn semiprimes_of_balanced_primes() {
    // Products of two primes of 11, 13 and 15 digits: past the reach of the
    // trial division, `p - 1` and rho stages.
    for (n, p, q) in [
        ("10000000052200000001557", "100000000003", "100000000519"),
        (
            "100000000007540000000026529",
            "10000000000037",
            "10000000000717",
        ),
        (
            "1000000000000958000000000034077",
            "1000000000000037",
            "1000000000000921",
        ),
    ] {
        let n: BigInt = n.parse().expect("an integer");
        let (p, q): (BigInt, BigInt) = (p.parse().expect("prime"), q.parse().expect("prime"));
        let factors = checked(&n);
        let mut expected = vec![(p, 1u32), (q, 1u32)];
        expected.sort();
        assert_eq!(factors, expected);
    }
}

#[test]
fn a_semiprime_of_two_twenty_digit_primes() {
    // 100000000000000000039 * 100000000000000000721.
    let n: BigInt = "10000000000000000076000000000000000028119"
        .parse()
        .expect("an integer");
    let factors = checked(&n);
    assert_eq!(
        factors,
        vec![
            ("100000000000000000039".parse().expect("prime"), 1),
            ("100000000000000000721".parse().expect("prime"), 1),
        ]
    );
}

#[test]
fn three_prime_products_and_prime_powers_stay_right() {
    for n in [
        // 1000003 * 10000000000037 * 1000000000039
        "10000030000427001281001443004329",
        // 10000000000037**2 * 1000000000039
        "100000000004640000000030229000000053391",
        // 1000000000039**3
        "1000000000117000000004563000000059319",
        // 1000000000000037**2
        "1000000000000074000000000001369",
    ] {
        let n: BigInt = n.parse().expect("an integer");
        checked(&n);
    }
}

/// Hooks that stop the work at the first check.
#[derive(Default)]
struct StopAtOnce {
    asked: u32,
}

impl Hooks for StopAtOnce {
    fn keep_going(&mut self) -> bool {
        self.asked += 1;
        false
    }
}

#[test]
fn a_host_that_stops_the_work_is_obeyed() {
    // A semiprime of a 25-digit and a 26-digit prime, far enough apart that
    // Fermat's method does not see them: without the stop this runs for
    // many seconds.
    let n: BigInt = "70000000000000000000000599000000000000000000000763"
        .parse()
        .expect("an integer");
    let mut hooks = StopAtOnce::default();
    let factors = factorint_with(&n, &Opts::default(), &mut hooks);
    assert!(hooks.asked > 0, "the work never asked whether to go on");
    // Whatever it returns, it is a partial answer, not a wrong one.
    assert!(product(&factors) == BigInt::one() || (&n % product(&factors)).is_zero());
}
