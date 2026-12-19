use super::*;

#[test]
fn real_wrapper_promotes_only_a_complex_result() {
    let negative = MpNum::R(Mpf::none());
    let result = wrapped(&negative, 80, mp::mpf_sqrt, mc::mpc_sqrt).unwrap();
    assert!(matches!(result, MpNum::C((re, im)) if re.is_zero() && im == Mpf::one()));
    let error = wrapped(
        &negative,
        80,
        |_, _, _| Err(MpError::Value("domain")),
        |_, _, _| panic!("only ComplexResult can promote"),
    );
    assert!(matches!(error, Err(MpError::Value("domain"))));
}

#[test]
fn reciprocal_preserves_representation_and_failure() {
    let complex_one = MpNum::C((Mpf::one(), Mpf::zero()));
    assert!(matches!(complex_one.recip(80).unwrap(), MpNum::C(_)));
    assert!(matches!(
        MpNum::R(Mpf::zero()).recip(80),
        Err(MpError::ZeroDivision)
    ));
    assert!(MpNum::C((Mpf::zero(), Mpf::zero())).is_zero());
}
