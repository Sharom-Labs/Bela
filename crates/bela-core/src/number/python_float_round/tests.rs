use super::*;
#[test]
fn exact_decimal_ties_and_signed_zero() {
    assert!(matches!(round(0.5,None).unwrap(),Rounded::Integer(n) if n.is_zero()));
    assert!(matches!(round(-1.5,None).unwrap(),Rounded::Integer(n) if n==BigInt::from(-2)));
    assert!(matches!(round(2.675,Some(&2.into())).unwrap(),Rounded::Float(n) if n==2.67));
    assert!(matches!(round(0.125,Some(&2.into())).unwrap(),Rounded::Float(n) if n==0.12));
    assert!(matches!(round(0.375,Some(&2.into())).unwrap(),Rounded::Float(n) if n==0.38));
    assert!(
        matches!(round(-1.0,Some(&(-1000).into())).unwrap(),Rounded::Float(n) if n.to_bits()==(-0.0f64).to_bits())
    );
    assert!(matches!(
        round(f64::MAX, Some(&(-308).into())),
        Err(Error::Overflow(_))
    ));
    assert!(matches!(
        round(f64::NAN, None),
        Err(Error::InvalidArgument(_))
    ));
    assert!(
        matches!(round(f64::INFINITY,Some(&0.into())).unwrap(),Rounded::Float(n) if n==f64::INFINITY)
    );
}
#[test]
fn hexadecimal_bits_do_not_use_decimal_conversion() {
    assert_eq!(hex(-0.0), "-0x0.0p+0");
    assert_eq!(hex(f64::from_bits(1)), "0x0.0000000000001p-1022");
    assert_eq!(hex(1.5), "0x1.8000000000000p+0");
    assert_eq!(hex(f64::MAX), "0x1.fffffffffffffp+1023");
}
