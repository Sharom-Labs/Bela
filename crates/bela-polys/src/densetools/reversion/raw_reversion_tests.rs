use super::*;
struct Integers;
impl RevertHost for Integers {
    type Scalar = i64;
    type Error = &'static str;
    fn zero(&self) -> i64 {
        0
    }
    fn one(&self) -> i64 {
        1
    }
    fn two(&self) -> i64 {
        2
    }
    fn integer_one(&self) -> i64 {
        1
    }
    fn truth(&self, a: &i64) -> Result<bool, Self::Error> {
        Ok(*a != 0)
    }
    fn equal(&self, a: &i64, b: &i64) -> Result<bool, Self::Error> {
        Ok(a == b)
    }
    fn neg(&self, a: &i64) -> Result<i64, Self::Error> {
        Ok(-a)
    }
    fn add(&self, a: &i64, b: &i64) -> Result<i64, Self::Error> {
        Ok(a + b)
    }
    fn sub(&self, a: &i64, b: &i64) -> Result<i64, Self::Error> {
        Ok(a - b)
    }
    fn mul(&self, a: &i64, b: &i64) -> Result<i64, Self::Error> {
        Ok(a * b)
    }
    fn div(&self, a: &i64, b: &i64) -> Result<i64, Self::Error> {
        Ok(a / b)
    }
    fn floor_div(&self, a: &i64, b: &i64) -> Result<i64, Self::Error> {
        Ok(a.div_euclid(*b))
    }
    fn remainder(&self, a: &i64, b: &i64) -> Result<i64, Self::Error> {
        Ok(a.rem_euclid(*b))
    }
    fn square(&self, a: &i64) -> Result<i64, Self::Error> {
        Ok(a * a)
    }
}
#[test]
fn precision_one_does_not_read_other_coefficients() {
    let result = revert(
        &Integers,
        || Ok(1),
        || panic!("read unused coefficients"),
        false,
        || Ok(Precision::Integer(1.into())),
    )
    .unwrap();
    assert_eq!(result, vec![1]);
}
#[test]
fn inverse_error_precedes_precision_and_coefficient_reads() {
    assert!(matches!(
        revert(
            &Integers,
            || Ok(0),
            || panic!("read coefficients"),
            false,
            || panic!("read precision")
        ),
        Err(RevertError::Algebra(PolyError::NotReversible))
    ));
    assert!(matches!(
        revert(
            &Integers,
            || Ok(1),
            || panic!("read coefficients"),
            false,
            || Ok(Precision::Integer(0.into()))
        ),
        Err(RevertError::Algebra(PolyError::Value(_)))
    ));
}
#[test]
fn newton_reduction_preserves_integer_coefficients() {
    let result = revert(
        &Integers,
        || Ok(1),
        || Ok(vec![1, 1]),
        false,
        || Ok(Precision::Integer(4.into())),
    )
    .unwrap();
    assert_eq!(result, vec![-1, 1, -1, 1]);
}
