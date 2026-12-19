//! Wire data for simplification services; no algorithms or scoped state.
use crate::expr::Expr;

/// The options of `nsimplify`.
#[derive(Clone, Debug, Default)]
pub struct NsimplifyOpts {
    pub constants: Vec<Expr>,
    /// A Python float (or int) tolerance; `None` picks one from the Floats.
    pub tolerance: Option<f64>,
    pub full: bool,
    pub rational: Option<bool>,
    /// `rational_conversion='exact'` (else `'base10'`).
    pub exact: bool,
}

/// The result of `is_constant(...)`.
pub enum Constant {
    True,
    False,
    /// `None`.
    Unknown,
    /// The `failing_number` returned when a derivative isn't zero but the
    /// sampled values agreed.
    Failing(Expr),
}

/// The result of `equals`.
pub enum EqualsValue {
    True,
    False,
    /// `None`.
    Unknown,
    /// The undecided difference (`failing_expression=True`).
    Diff(Expr),
}

impl From<Option<bool>> for EqualsValue {
    fn from(v: Option<bool>) -> Self {
        match v {
            Some(true) => EqualsValue::True,
            Some(false) => EqualsValue::False,
            None => EqualsValue::Unknown,
        }
    }
}
