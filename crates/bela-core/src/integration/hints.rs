//! The hints of `integrate` and `Integral.doit`.
//!
//! Ported from SymPy 1.14 (`sympy/integrals/integrals.py`), Copyright (c)
//! SymPy Development Team, BSD-3-Clause.

/// The `conds` hint of `integrate` and `Integral.doit`: how conditions of
/// convergence are reported.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Conds {
    /// A `Piecewise` of the result and the unevaluated integral.
    #[default]
    Piecewise,
    /// A `(result, condition)` pair.
    Separate,
    /// The result, conditions dropped.
    None,
}

impl Conds {
    /// The hint from its SymPy spelling.
    pub fn from_name(s: &str) -> Option<Conds> {
        Some(match s {
            "piecewise" => Conds::Piecewise,
            "separate" => Conds::Separate,
            "none" => Conds::None,
            _ => return None,
        })
    }
}

/// The hints of `Integral.doit(**hints)`; `integrate` passes `deep=False`.
/// The method flags are SymPy's three-valued `None`/`True`/`False`: `None`
/// lets `integrate` try the method, `True` uses only it, `False` skips it.
#[derive(Clone, Debug)]
pub struct IntegralHints {
    pub deep: bool,
    pub meijerg: Option<bool>,
    pub risch: Option<bool>,
    pub manual: Option<bool>,
    pub heurisch: Option<bool>,
    pub conds: Conds,
    /// `final`: correct `atan(tan(...))` antiderivatives for continuity.
    pub final_: bool,
    /// `integrals`: `False` leaves integrals alone.
    pub integrals: bool,
}

impl Default for IntegralHints {
    fn default() -> Self {
        IntegralHints {
            deep: true,
            meijerg: None,
            risch: None,
            manual: None,
            heurisch: None,
            conds: Conds::Piecewise,
            final_: true,
            integrals: true,
        }
    }
}
