use super::*;
#[test]
fn signed_shifts_preserve_arithmetic_and_error_precedence() {
    assert_eq!(
        shift(Shift::Right, &(-3).into(), &1.into()).unwrap(),
        (-2).into()
    );
    let huge = BigInt::from(1) << 256;
    assert_eq!(
        shift(Shift::Right, &(-3).into(), &huge).unwrap(),
        (-1).into()
    );
    assert_eq!(shift(Shift::Right, &3.into(), &huge).unwrap(), 0.into());
    assert_eq!(shift(Shift::Left, &0.into(), &huge).unwrap(), 0.into());
    assert!(matches!(
        shift(Shift::Left, &0.into(), &(-1).into()),
        Err(crate::Error::InvalidArgument(_))
    ));
    assert!(matches!(
        shift(Shift::Left, &1.into(), &huge),
        Err(crate::Error::Overflow(_))
    ));
    assert!(matches!(
        shift(Shift::Left, &1.into(), &10001.into()),
        Err(crate::Error::Unsupported(_))
    ));
    for a in [-7, -1, 0, 1, 7] {
        for k in [0, 1, 31, 32, 63, 64, 127] {
            let moved = shift(Shift::Left, &a.into(), &k.into()).unwrap();
            assert_eq!(shift(Shift::Right, &moved, &k.into()).unwrap(), a.into());
        }
    }
}
#[test]
fn integer_round_ties_and_bounded_negative_digit_counts() {
    for (n, expected) in [
        (5, 0),
        (15, 20),
        (25, 20),
        (35, 40),
        (-5, 0),
        (-15, -20),
        (-25, -20),
        (-35, -40),
    ] {
        assert_eq!(round(&n.into(), &(-1).into()), expected.into());
    }
    let huge = BigInt::from(1) << 256;
    assert_eq!(round(&huge, &huge), huge);
    assert_eq!(round(&huge, &(-huge.clone())), 0.into());
    assert_eq!(round(&0.into(), &(-huge)), 0.into());
}
#[test]
fn true_division_rounds_once_and_preserves_signed_zero() {
    let one = BigInt::from(1);
    let huge = &one << 4096;
    assert_eq!(true_divide(&huge, &huge).unwrap(), 1.0);
    assert_eq!(
        true_divide(&0.into(), &(-1).into()).unwrap().to_bits(),
        (-0.0f64).to_bits()
    );
    let tiny_denominator = &one << 1075;
    assert_eq!(true_divide(&one, &tiny_denominator).unwrap().to_bits(), 0);
    assert_eq!(
        true_divide(&3.into(), &tiny_denominator).unwrap().to_bits(),
        2
    );
    assert_eq!(
        true_divide(&5.into(), &tiny_denominator).unwrap().to_bits(),
        2
    );
    let threshold: BigInt = (&one << 1024) - (&one << 970);
    assert_eq!(true_divide(&(&threshold - 1), &one).unwrap(), f64::MAX);
    assert!(matches!(
        true_divide(&threshold, &one),
        Err(crate::Error::Overflow(_))
    ));
    assert!(matches!(
        true_divide(&one, &0.into()),
        Err(crate::Error::ZeroDivision(_))
    ));
}
#[test]
fn floor_division_reconstructs_signed_operands() {
    let big: BigInt = BigInt::from(1) << 256;
    for a in [big.clone(), -big, (-5).into(), 5.into(), 0.into()] {
        for b in [(-3).into(), 3.into()] {
            let (q, r) = divide(Division::Both, &a, &b).unwrap();
            assert_eq!(&q * &b + &r, a);
            assert!(r.is_zero() || r.sign() == b.sign());
            assert!(r.magnitude() < b.magnitude());
        }
    }
    for op in [Division::Floor, Division::Remainder, Division::Both] {
        assert!(matches!(
            divide(op, &1.into(), &0.into()),
            Err(crate::Error::ZeroDivision(_))
        ));
    }
}
#[test]
fn unbounded_carry_and_negative_bitwise_operations() {
    let n = (BigInt::from(1) << 256) - 1;
    let carry = binary(Operation::Add, &n, &1.into());
    assert_eq!(carry, BigInt::from(1) << 256);
    assert_eq!(binary(Operation::Subtract, &carry, &1.into()), n);
    assert_eq!(binary(Operation::And, &n, &(-1).into()), n);
    assert_eq!(binary(Operation::Xor, &n, &(-1).into()), !n.clone());
    assert_eq!(binary(Operation::Or, &n, &(-1).into()), (-1).into());
    assert_eq!(
        binary(Operation::Multiply, &carry, &carry),
        BigInt::from(1) << 512
    );
}
