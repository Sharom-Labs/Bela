use super::*;
#[test]
fn prime_stream_crosses_sieve_blocks_and_handles_empty_bounds() {
    assert_eq!(
        PrimeRange::new(big(-10), Some(big(10000))).collect::<Vec<_>>(),
        primes_in(0, 10000)
            .into_iter()
            .map(BigInt::from)
            .collect::<Vec<_>>()
    );
    assert!(PrimeRange::new(big(20), Some(big(10))).next().is_none());
    assert!(PrimeRange::new(big(-10), Some(big(-1))).next().is_none());
}
#[test]
fn enormous_and_infinite_prime_ranges_keep_bounded_state() {
    let mut stream = PrimeRange::new(big(2), Some(BigInt::one() << 200));
    assert!(stream.block.is_empty());
    assert_eq!(
        stream.by_ref().take(4).collect::<Vec<_>>(),
        [2, 3, 5, 7].into_iter().map(big).collect::<Vec<_>>()
    );
    assert!(stream.block.len() <= 4096);
    let mut stream = PrimeRange::new(BigInt::one() << 80, None);
    let p = stream.next().unwrap();
    assert!(p >= BigInt::one() << 80);
    assert!(isprime(&p));
    assert!(stream.block.is_empty());
}
