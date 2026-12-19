use super::*;
use std::cell::RefCell;

struct Probe {
    rational: Option<(BigInt, BigInt)>,
    comparable: bool,
    rounds: RefCell<Vec<i64>>,
}

impl IntegerConversionHost for Probe {
    type Value = (BigInt, BigInt);
    type Error = String;
    fn input(&self) -> &Self::Value {
        static INPUT: std::sync::LazyLock<(BigInt, BigInt)> =
            std::sync::LazyLock::new(|| (42.into(), 1.into()));
        &INPUT
    }
    fn rational_input(&self) -> Result<Option<Self::Value>, String> {
        Ok(self.rational.clone())
    }
    fn flag(&self, value: &Self::Value, flag: NumericFlag) -> Result<bool, String> {
        Ok(match flag {
            NumericFlag::Number | NumericFlag::NumberClass => true,
            NumericFlag::Comparable => self.comparable,
            NumericFlag::Integer => value.1 == BigInt::from(1),
            NumericFlag::Float => value.1 != BigInt::from(1),
        })
    }
    fn round(&self, digits: i64) -> Result<Self::Value, String> {
        self.rounds.borrow_mut().push(digits);
        match digits {
            2 => Ok((42.into(), 1.into())),
            15 => {
                let d = BigInt::from(1) << 40;
                Ok((BigInt::from(42) * &d + 1, d))
            }
            _ => panic!("unexpected precision"),
        }
    }
    fn integer(&self, v: &Self::Value) -> Result<BigInt, String> {
        Ok(&v.0 / &v.1)
    }
    fn float_fraction(&self, v: &Self::Value) -> Result<Self::Value, String> {
        Ok(v.clone())
    }
    fn is_special(&self, _: &Self::Value, _: Nonfinite) -> Result<bool, String> {
        Ok(false)
    }
    fn display(&self, _: &Self::Value) -> Result<String, String> {
        panic!("not special")
    }
    fn compare_integer(&self, _: &BigInt, _: IntegerRelation) -> Result<bool, String> {
        panic!("refined value is not integral")
    }
    fn equals_integer(&self, _: &BigInt) -> Result<Option<bool>, String> {
        panic!("refined value is not integral")
    }
    fn error(&self, e: ConversionError) -> String {
        e.message()
    }
}

#[test]
fn integral_coarse_rounding_requires_refinement() {
    let host = Probe {
        rational: None,
        comparable: true,
        rounds: RefCell::new(vec![]),
    };
    assert_eq!(integer_from_protocol(&host).unwrap(), BigInt::from(42));
    assert_eq!(*host.rounds.borrow(), vec![2, 15]);
}

#[test]
fn rational_truncation_and_noncomparable_rejection_do_not_round() {
    let mut host = Probe {
        rational: Some(((-41).into(), 2.into())),
        comparable: true,
        rounds: RefCell::new(vec![]),
    };
    assert_eq!(integer_from_protocol(&host).unwrap(), BigInt::from(-20));
    assert!(host.rounds.borrow().is_empty());
    host.rational = None;
    host.comparable = false;
    assert_eq!(
        integer_from_protocol(&host).unwrap_err(),
        "Cannot convert non-comparable expression to int"
    );
    assert!(host.rounds.borrow().is_empty());
}
