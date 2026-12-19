use super::*;
use crate::expr::Context;

#[test]
fn termwise_periods_use_their_own_start_or_stop() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let n = c.symbol("n");
    let make = |period: &[i64], lower: Expr, upper: Expr| {
        let limits = super::super::LimitsArg::Seq(vec![n.clone(), lower, upper]);
        c.seq_per_new(
            &c.tuple_(period.iter().map(|v| c.int(*v)).collect()),
            Some(&limits),
        )
        .unwrap()
    };
    for (lhs, rhs, point, sum, product) in [
        (
            make(&[1, 2, 3], c.zero(), c.special(crate::Special::Infinity)),
            make(&[1, 2], c.one(), c.int(5)),
            1,
            3,
            2,
        ),
        (
            make(
                &[1, 2, 3],
                c.special(crate::Special::NegativeInfinity),
                c.int(7),
            ),
            make(
                &[4, 5],
                c.special(crate::Special::NegativeInfinity),
                c.int(5),
            ),
            5,
            7,
            12,
        ),
    ] {
        let add = c.seq_add_new(vec![lhs.clone(), rhs.clone()], true).unwrap();
        let mul = c.seq_mul_new(vec![lhs, rhs], true).unwrap();
        assert_eq!(c.seq_coeff(&add, &c.int(point)).unwrap(), c.int(sum));
        assert_eq!(c.seq_coeff(&mul, &c.int(point)).unwrap(), c.int(product));
    }
}
