use super::*;
#[test]
fn grouping_padding_unicode_and_bool_defaults() {
    crate::test_support::install_subsystems();
    for (n, spec, want) in [
        (1, "04,", "0,001"),
        (-255, "#014_x", "-0x0_0000_00ff"),
        (42, "0<5d", "42000"),
        (-42, ">05d", "00-42"),
        (42, "😀^6d", "😀😀42😀😀"),
        (65, "04c", "000A"),
    ] {
        assert_eq!(format(&n.into(), spec, "int").unwrap(), want);
    }
    assert_eq!(format(&1.into(), "", "bool").unwrap(), "True");
    assert_eq!(format(&1.into(), ">", "bool").unwrap(), "1");
    assert_eq!(format(&42.into(), "٩d", "int").unwrap(), "       42");
    assert!(matches!(
        format(&1.into(), "n", "int"),
        Err(Error::Unsupported(_))
    ));
    assert_eq!(format(&1.into(), "f", "int").unwrap(), "1.000000");
    assert!(matches!(
        format(&0xd800.into(), "c", "int"),
        Err(Error::Unsupported(_))
    ));
    assert!(matches!(
        format(&1.into(), "1000001d", "int"),
        Err(Error::Unsupported(_))
    ));
}
#[test]
fn decimal_limit_does_not_restrict_power_of_two_bases() {
    crate::test_support::install_subsystems();
    let n = BigInt::from(10).pow(6000);
    assert!(matches!(
        format(&n, "d", "int"),
        Err(Error::InvalidArgument(_))
    ));
    assert!(format(&n, "#_x", "int").unwrap().starts_with("0x"));
    assert!(matches!(format(&n, "c", "int"), Err(Error::Overflow(_))));
}
