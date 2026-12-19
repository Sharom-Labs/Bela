//! The known functions of the Octave and Julia printers
//! (`known_fcns_src1`, printed by their own names, and
//! `known_fcns_src2`).

use super::super::Class;
use super::super::settings::Known;

const OCTAVE_SAME: &[&str] = &[
    "sin",
    "cos",
    "tan",
    "cot",
    "sec",
    "csc",
    "asin",
    "acos",
    "acot",
    "atan",
    "atan2",
    "asec",
    "acsc",
    "sinh",
    "cosh",
    "tanh",
    "coth",
    "csch",
    "sech",
    "asinh",
    "acosh",
    "atanh",
    "acoth",
    "asech",
    "acsch",
    "erfc",
    "erfi",
    "erf",
    "erfinv",
    "erfcinv",
    "besseli",
    "besselj",
    "besselk",
    "bessely",
    "bernoulli",
    "beta",
    "euler",
    "exp",
    "factorial",
    "floor",
    "fresnelc",
    "fresnels",
    "gamma",
    "harmonic",
    "log",
    "polylog",
    "sign",
    "zeta",
    "legendre",
];

const OCTAVE_RENAMED: &[(&str, &str)] = &[
    ("Abs", "abs"),
    ("arg", "angle"),
    ("binomial", "bincoeff"),
    ("ceiling", "ceil"),
    ("chebyshevu", "chebyshevU"),
    ("chebyshevt", "chebyshevT"),
    ("Chi", "coshint"),
    ("Ci", "cosint"),
    ("conjugate", "conj"),
    ("DiracDelta", "dirac"),
    ("Heaviside", "heaviside"),
    ("im", "imag"),
    ("laguerre", "laguerreL"),
    ("LambertW", "lambertw"),
    ("li", "logint"),
    ("loggamma", "gammaln"),
    ("Max", "max"),
    ("Min", "min"),
    ("Mod", "mod"),
    ("polygamma", "psi"),
    ("re", "real"),
    ("RisingFactorial", "pochhammer"),
    ("Shi", "sinhint"),
    ("Si", "sinint"),
];

const JULIA_SAME: &[&str] = &[
    "sin",
    "cos",
    "tan",
    "cot",
    "sec",
    "csc",
    "asin",
    "acos",
    "atan",
    "acot",
    "asec",
    "acsc",
    "sinh",
    "cosh",
    "tanh",
    "coth",
    "sech",
    "csch",
    "asinh",
    "acosh",
    "atanh",
    "acoth",
    "asech",
    "acsch",
    "atan2",
    "sign",
    "floor",
    "log",
    "exp",
    "cbrt",
    "sqrt",
    "erf",
    "erfc",
    "erfi",
    "factorial",
    "gamma",
    "digamma",
    "trigamma",
    "polygamma",
    "beta",
    "airyai",
    "airyaiprime",
    "airybi",
    "airybiprime",
    "besselj",
    "bessely",
    "besseli",
    "besselk",
    "erfinv",
    "erfcinv",
];

const JULIA_RENAMED: &[(&str, &str)] = &[
    ("Abs", "abs"),
    ("ceiling", "ceil"),
    ("conjugate", "conj"),
    ("hankel1", "hankelh1"),
    ("hankel2", "hankelh2"),
    ("im", "imag"),
    ("re", "real"),
];

/// The instance's `known_functions` before `user_functions`.
pub fn known_functions(class: Class) -> Vec<(String, Known)> {
    let (same, renamed) = if class == Class::Julia {
        (JULIA_SAME, JULIA_RENAMED)
    } else {
        (OCTAVE_SAME, OCTAVE_RENAMED)
    };
    same.iter()
        .map(|f| (f.to_string(), Known::Name(f.to_string())))
        .chain(
            renamed
                .iter()
                .map(|(k, v)| (k.to_string(), Known::Name(v.to_string()))),
        )
        .collect()
}
