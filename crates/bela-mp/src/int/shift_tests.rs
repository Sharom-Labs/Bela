use super::*;
use num_integer::Integer;

fn check(x: &Int, n: i64) {
    let divisor = Int::one() << n;
    assert_eq!(shr(x, n), x.div_floor(&divisor));
    assert_eq!(shr_ceil(x, n), -(-x).div_floor(&divisor));
    assert_eq!(rshift(x, n), x.div_floor(&divisor));
    assert_eq!(lshift(x, -n), x.div_floor(&divisor));
}

#[test]
fn arithmetic_shift_matches_python_floor_for_both_signs() {
    for x in -513..=513 {
        for n in 0..=20 {
            check(&Int::from(x), n);
        }
    }
    for bits in [63, 64, 65, 127, 128, 257, 1024, 4096] {
        for offset in [-1, 0, 1] {
            let x = (Int::one() << bits) + offset;
            for n in [0, 1, bits - 1, bits, bits + 1, 2 * bits] {
                check(&x, n);
                check(&-x.clone(), n);
            }
        }
    }
}

#[test]
fn left_shift_limit_distinguishes_allocation_and_overflow() {
    use crate::mpf::MpError;

    let x = Int::from(-3);
    let last = MAX_MATERIALIZED_SHIFT_BITS - 2; // `-3` has two magnitude bits.
    assert_eq!(check_shl(&x, last).unwrap(), last);
    assert!(matches!(check_shl(&x, last + 1), Err(MpError::Memory)));
    assert!(matches!(
        check_shl(&x, Int::one() << 64usize),
        Err(MpError::ShiftOverflow)
    ));
    assert!(matches!(
        check_shl(&x, Int::one() << 70usize),
        Err(MpError::Overflow)
    ));
    assert_eq!(
        try_shl(&Int::zero(), Int::one() << 70usize).unwrap(),
        Int::zero()
    );
}
