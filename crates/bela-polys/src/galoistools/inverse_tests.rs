use super::*;
use num_traits::{One as _, ToPrimitive as _};

fn compare(a: u64, p: u64) {
    let extended = BigInt::from(a).extended_gcd(&BigInt::from(p));
    if extended.gcd.is_one() {
        let expected = extended.x.mod_floor(&BigInt::from(p)).to_u64().unwrap();
        assert_eq!(invert(a, p).unwrap(), expected, "a={a}, p={p}");
    } else {
        assert!(
            matches!(invert(a, p), Err(PolyError::NotInvertible)),
            "a={a}, p={p}"
        );
    }
}

#[test]
fn word_euclid_inverse_matches_arbitrary_precision() {
    for p in 1..128 {
        for a in 0..256 {
            compare(a, p);
        }
    }
    let values = [
        0,
        1,
        2,
        3,
        i64::MAX as u64,
        1u64 << 63,
        u64::MAX - 1,
        u64::MAX,
    ];
    for a in values {
        for p in values.into_iter().filter(|p| *p != 0) {
            compare(a, p);
        }
    }
    let mut state = 0x73a18b015980bbd7u64;
    for _ in 0..512 {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        let a = state;
        state = state.wrapping_mul(0x9e3779b97f4a7c15).wrapping_add(1);
        compare(a, state | 1);
    }
}
