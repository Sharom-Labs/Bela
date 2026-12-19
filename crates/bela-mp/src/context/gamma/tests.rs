use super::*;

fn int(n: i64) -> MpNum {
    MpNum::R(mp::from_int(n, 80, RND))
}

fn assert_real(value: MpNum, n: i64) {
    assert!(matches!(value, MpNum::R(m) if m == mp::from_int(n, 80, RND)));
}

#[test]
fn gamma_quotients_and_paired_poles() {
    assert_real(gamma(&int(5), 80).unwrap(), 24);
    assert_real(factorial(&int(5), 80).unwrap(), 120);
    assert_real(binomial(&int(5), &int(2), 80).unwrap(), 10);
    assert_real(rf(&int(3), &int(2), 80).unwrap(), 12);
    assert_real(ff(&int(3), &int(2), 80).unwrap(), 6);
    assert_real(gammaprod(vec![int(0)], vec![int(0)], 80).unwrap(), 1);
    assert_real(gammaprod(vec![], vec![int(0)], 80).unwrap(), 0);
    assert!(matches!(
        zeta(&MpNum::C((mp::from_int(2, 80, RND), Mpf::zero())), 80).unwrap(),
        MpNum::C((_, im)) if im.is_zero(),
    ));
}

#[test]
fn polygamma_poles_and_compact_order_overflow() {
    for z in [int(0), MpNum::C((mp::from_int(-2, 80, RND), Mpf::zero()))] {
        assert!(matches!(polygamma(&int(0), &z, 80), Ok(Some(None))));
    }
    let huge_order = MpNum::R(mp::mpf_shift(&Mpf::one(), 1022));
    assert!(matches!(
        polygamma(&huge_order, &int(1), 80),
        Err(MpError::OverflowMessage(
            "int too large to convert to float"
        )),
    ));
}
