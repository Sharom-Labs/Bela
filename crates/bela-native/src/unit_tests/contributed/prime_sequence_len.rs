use super::prime_fixture::{call, integer, range};

#[test]
fn test_prime_sequence_len() {
    assert_eq!(
        integer(
            call(
                "PrimeSequence.__len__",
                vec![range(1_000_000_000, 1_010_000_000)]
            )
            .unwrap()
        ),
        482_449
    );
}
