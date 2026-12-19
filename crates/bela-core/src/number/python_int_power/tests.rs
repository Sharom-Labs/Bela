use super::*;
fn integer(a: i32, b: i32, m: i32) -> BigInt {
    let Output::Integer(n) = power(&a.into(), &b.into(), Some(&m.into())).unwrap() else {
        panic!("modular power must return integer")
    };
    n
}
#[test]
fn inverse_and_negative_modulus_follow_floor_remainders() {
    assert_eq!(integer(2, -1, 5), 3.into());
    assert_eq!(integer(2, -1, -5), (-2).into());
    assert_eq!(integer(-2, -3, 5), 3.into());
    assert_eq!(integer(0, -1, 1), 0.into());
    assert!(matches!(
        power(&2.into(), &(-1).into(), Some(&4.into())),
        Err(Error::InvalidArgument(_))
    ));
    assert!(matches!(
        power(&2.into(), &0.into(), Some(&0.into())),
        Err(Error::InvalidArgument(_))
    ));
}
#[test]
fn builtin_power_preserves_integer_and_float_semantics() {
    assert!(
        matches!(power(&2.into(), &100.into(), None).unwrap(), Output::Integer(n) if n == BigInt::one() << 100)
    );
    assert!(matches!(power(&2.into(), &(-1).into(), None).unwrap(), Output::Float(n) if n == 0.5));
    let huge = BigInt::from(10).pow(400);
    assert!(matches!(
        power(&huge, &(-1).into(), None),
        Err(Error::Overflow(_))
    ));
    assert!(matches!(
        power(&0.into(), &(-huge).clone(), None),
        Err(Error::Overflow(_))
    ));
    assert!(matches!(
        power(&0.into(), &(-1).into(), None),
        Err(Error::ZeroDivision(_))
    ));
    let large = BigInt::one() << 256;
    assert!(
        matches!(power(&(-1).into(), &(&large + 1), None).unwrap(), Output::Integer(n) if n == (-1).into())
    );
    assert!(matches!(
        power(&2.into(), &large, None),
        Err(Error::Unsupported(_))
    ));
}
