//! Special values and named constants.

/// Special values and named constants.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Special {
    /// Complex infinity, SymPy's `zoo` (for example `1/0`).
    ComplexInfinity,
    /// Not a number, SymPy's `nan` (for example `0 * zoo`).
    NaN,
    /// `oo`
    Infinity,
    /// `-oo`
    NegativeInfinity,
    /// The imaginary unit `I`.
    ImaginaryUnit,
    /// `pi`
    Pi,
    /// Euler's number `E`, the base of `exp`.
    E,
    /// The Euler-Mascheroni constant, `EulerGamma`.
    EulerGamma,
    /// Catalan's constant, `Catalan`.
    Catalan,
    /// The golden ratio, `GoldenRatio`.
    GoldenRatio,
    /// The tribonacci constant, `TribonacciConstant`.
    TribonacciConstant,
    /// SymPy's `true` (`S.true`).
    True,
    /// SymPy's `false` (`S.false`).
    False,
}

impl Special {
    pub const ALL: [Special; 13] = [
        Special::ComplexInfinity,
        Special::NaN,
        Special::Infinity,
        Special::NegativeInfinity,
        Special::ImaginaryUnit,
        Special::Pi,
        Special::E,
        Special::EulerGamma,
        Special::Catalan,
        Special::GoldenRatio,
        Special::TribonacciConstant,
        Special::True,
        Special::False,
    ];

    /// The SymPy name of the value (`str(S.Infinity)` is `oo`).
    pub fn name(self) -> &'static str {
        match self {
            Special::ComplexInfinity => "zoo",
            Special::NaN => "nan",
            Special::Infinity => "oo",
            Special::NegativeInfinity => "-oo",
            Special::ImaginaryUnit => "I",
            Special::Pi => "pi",
            Special::E => "E",
            Special::EulerGamma => "EulerGamma",
            Special::Catalan => "Catalan",
            Special::GoldenRatio => "GoldenRatio",
            Special::TribonacciConstant => "TribonacciConstant",
            Special::True => "True",
            Special::False => "False",
        }
    }

    pub fn from_name(name: &str) -> Option<Special> {
        Special::ALL.into_iter().find(|s| s.name() == name)
    }

    /// SymPy's class name for the value.
    pub fn class_name(self) -> &'static str {
        match self {
            Special::ComplexInfinity => "ComplexInfinity",
            Special::NaN => "NaN",
            Special::Infinity => "Infinity",
            Special::NegativeInfinity => "NegativeInfinity",
            Special::ImaginaryUnit => "ImaginaryUnit",
            Special::Pi => "Pi",
            Special::E => "Exp1",
            Special::EulerGamma => "EulerGamma",
            Special::Catalan => "Catalan",
            Special::GoldenRatio => "GoldenRatio",
            Special::TribonacciConstant => "TribonacciConstant",
            Special::True => "BooleanTrue",
            Special::False => "BooleanFalse",
        }
    }

    /// Whether this is `true` or `false` (SymPy's `BooleanAtom`).
    pub fn is_boolean(self) -> bool {
        matches!(self, Special::True | Special::False)
    }

    /// The value of a real constant as an `f64` (correctly rounded).
    pub fn f64_value(self) -> Option<f64> {
        Some(match self {
            Special::Pi => std::f64::consts::PI,
            Special::E => std::f64::consts::E,
            Special::EulerGamma => 0.577_215_664_901_532_9,
            Special::Catalan => 0.915_965_594_177_219,
            Special::GoldenRatio => 1.618_033_988_749_895,
            Special::TribonacciConstant => 1.839_286_755_214_161_2,
            _ => return None,
        })
    }

    /// Whether SymPy treats the value as a `Number` (`oo`, `-oo` and `nan`).
    pub fn is_number_class(self) -> bool {
        matches!(
            self,
            Special::Infinity | Special::NegativeInfinity | Special::NaN
        )
    }
}
