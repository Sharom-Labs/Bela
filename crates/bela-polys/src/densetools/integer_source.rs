//! Source-domain arithmetic shared by dense GCD and integer factorization.

use super::composition_source::ComposeHost;
use super::reversion::{Precision, RevertHost};
use crate::domain::Coef;
use num_bigint::BigInt;

pub trait HenselHost: RevertHost {
    fn coefficient(&self, value: &Coef) -> Self::Scalar;
    fn prime(&self, value: u64) -> Self::Scalar;
    fn integer(&self, value: &Self::Scalar) -> Result<Self::Scalar, Self::Error>;
    fn float_repr(&self, value: f64) -> Result<String, Self::Error>;
    fn precision(&self, value: &Self::Scalar) -> Result<Precision, Self::Error>;
    fn power(&self, a: &Self::Scalar, b: &Self::Scalar) -> Result<Self::Scalar, Self::Error>;
    fn less(&self, a: &Self::Scalar, b: &Self::Scalar) -> Result<bool, Self::Error>;
}

pub trait FactorHost: ComposeHost + HenselHost {
    fn decode(&self, value: &Self::Scalar) -> Result<Coef, Self::Error>;
    fn index_value(&self, value: &Self::Scalar) -> Result<BigInt, Self::Error>;
    fn attribute(&self, value: &Self::Scalar, name: &str) -> Result<Self::Scalar, Self::Error>;
    fn integer_scalar(&self, value: &BigInt) -> Self::Scalar;
}
