use super::*;

#[test]
fn zeros_branches_and_real_hypot() {
    let zero = MpNum::R(Mpf::zero());
    for value in [expm1(&zero, 80).unwrap(), log1p(&zero, 80).unwrap()] {
        assert!(matches!(value, MpNum::R(m) if m.is_zero()));
    }
    assert!(log10(&one(), 80).unwrap().is_zero());
    let negative_two = MpNum::R(mp::from_int(-2, 80, RND));
    assert!(matches!(log1p(&negative_two, 80).unwrap(), MpNum::C((_, im)) if !im.is_zero()));
    let three = MpNum::R(mp::from_int(3, 80, RND));
    let four = MpNum::R(mp::from_int(4, 80, RND));
    assert!(
        matches!(hypot(&three, &four, 80).unwrap(), MpNum::R(m) if m == mp::from_int(5, 80, RND))
    );
    assert!(matches!(
        hypot(&MpNum::C((Mpf::one(), Mpf::zero())), &four, 80),
        Err(MpError::Value("hypot of complex numbers")),
    ));
}
