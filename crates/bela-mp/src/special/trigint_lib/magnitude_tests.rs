use super::*;

#[test]
fn complex_trigint_preserves_uninitialized_magnitude() {
    for z in [(Mpf::zero(), Mpf::inf()), (Mpf::inf(), Mpf::inf())] {
        for result in [mpc_ci(&z, 53, F), mpc_si(&z, 53, F)] {
            assert!(matches!(
                result,
                Err(Er::Mp(crate::mpf::MpError::UnboundLocal(_)))
            ));
        }
    }
    assert!(mpc_si(&(Mpf::zero(), Mpf::zero()), 53, F).is_ok());
    assert!(mpc_ci(&(Mpf::zero(), Mpf::zero()), 53, F).is_ok());
}
