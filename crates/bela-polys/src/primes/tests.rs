use super::*;
use num_traits::{One as _, Zero as _};

#[test]
fn primes() {
    let ps: Vec<u64> = (0..200).filter(|&n| isprime(&BigInt::from(n))).collect();
    assert_eq!(ps.len(), 46);
    assert!(!isprime(&BigInt::from(3215031751u64)));
    assert!(isprime(&BigInt::from(2147483647u64)));
    let m61 = (BigInt::one() << 61) - 1;
    assert!(isprime(&m61));
    let m127 = (BigInt::one() << 127) - 1;
    assert!(isprime(&m127));
    assert!(!isprime(&(&m127 * &m61)));
    assert_eq!(nextprime(&BigInt::from(100)), BigInt::from(101));
    assert_eq!(nextprime(&BigInt::zero()), BigInt::from(2));
    assert_eq!(factorint(360), vec![(2, 3), (3, 2), (5, 1)]);
}
