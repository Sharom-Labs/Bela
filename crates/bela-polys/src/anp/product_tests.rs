use super::*;

#[test]
fn rational_scaling_matches_multiply_then_reduce() {
    let r = |n: i64| BigRational::from_integer(n.into());
    let moduli = [
        vec![r(1)],
        vec![r(1), r(-3)],
        vec![r(1), r(0), r(-2)],
        vec![r(-2), r(1), r(3), r(0)],
    ];
    let values = [
        vec![],
        vec![r(0)],
        vec![r(1)],
        vec![r(-1)],
        vec![BigRational::new(7.into(), 13.into())],
        vec![BigRational::new_raw(6.into(), (-14).into())],
        vec![r(0), r(1)],
        vec![r(2), r(-3)],
        vec![r(2), r(0), r(1)],
        vec![r(1), r(0), r(0), r(0), r(17)],
    ];
    for modulus in &moduli {
        for a in &values {
            for b in &values {
                let expected =
                    unq(dup_rem(&dup_mul(&q(a), &q(b), &Dom::QQ), &q(modulus), &Dom::QQ).unwrap());
                assert_eq!(
                    product(a, b, modulus),
                    expected,
                    "a={a:?}, b={b:?}, modulus={modulus:?}"
                );
            }
        }
    }
}
