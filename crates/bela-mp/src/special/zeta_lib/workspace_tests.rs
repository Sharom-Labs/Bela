use super::*;

#[test]
fn zero_start_fixed_point_sums() {
    for prec in [2, 53, 103] {
        for real in [-1, 0, 1] {
            let s = (from_int(Int::from(real), 0, Rnd::Nearest), Mpf::one());
            assert_eq!(
                mpc_zetasum(&s, 0, 0, prec).unwrap(),
                (Mpf::one(), Mpf::zero())
            );
            for derivative in [1, 2] {
                assert_eq!(
                    mpc_zetasum_derivative(&s, 0, 0, derivative, prec).unwrap(),
                    (Mpf::zero(), Mpf::zero())
                );
            }
        }
        let critical = (Mpf::half(), Mpf::one());
        let division = Er::Mp(crate::mpf::MpError::ZeroDivisionMessage(
            "integer division or modulo by zero",
        ));
        assert_eq!(mpc_zetasum(&critical, 0, 0, prec), Err(division.clone()));
        assert_eq!(
            mpc_zetasum_derivative(&critical, 0, 0, 1, prec),
            Err(division)
        );
        assert_eq!(
            mpc_zetasum(&critical, 0, -1, prec).unwrap(),
            (Mpf::zero(), Mpf::zero())
        );
    }
}
