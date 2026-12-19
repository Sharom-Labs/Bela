use super::*;
#[test]
fn boundary_ties_zero_sign_and_overflow() {
    assert_eq!(fromhex("0x1p-1075").unwrap().to_bits(), 0);
    assert_eq!(fromhex("0x1.0000000000001p-1075").unwrap().to_bits(), 1);
    assert_eq!(fromhex("0x3p-1075").unwrap().to_bits(), 2);
    assert_eq!(
        fromhex("0x0.fffffffffffff8p-1022").unwrap().to_bits(),
        1u64 << 52
    );
    assert_eq!(fromhex("0x1.fffffffffffff7p1023").unwrap(), f64::MAX);
    assert!(matches!(
        fromhex("0x1.fffffffffffff8p1023"),
        Err(Error::Overflow(_))
    ));
    assert_eq!(
        fromhex("-0p999999999999999999999999999").unwrap().to_bits(),
        1u64 << 63
    );
    assert!(fromhex("-nan").unwrap().is_sign_negative());
}
#[test]
fn lexical_rules_and_large_exponent_cancellation() {
    assert_eq!(fromhex(" \u{b}0X.8P+2\r").unwrap(), 2.0);
    assert_eq!(fromhex("1e3").unwrap(), 483.0);
    for text in ["", ".", "1\0", "1p+", "\u{a0}1", "1_0", "0xp2"] {
        assert!(matches!(fromhex(text), Err(Error::InvalidArgument(_))));
    }
    assert_eq!(
        fromhex(&format!("0x1{}p-4000", "0".repeat(1000))).unwrap(),
        1.0
    );
}
