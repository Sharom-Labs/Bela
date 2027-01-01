//! Native namespace vocabulary shared by declaration admission, printers and
//! both text dialects. A renamed function's SymPy spelling is its engine name.
use crate::{Func, Special};
use std::collections::HashSet;
use std::sync::LazyLock;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Form {
    /// Ordinary positional arguments, as used by the engine.
    Direct,
    /// An approved display notation that is also read by the native parser.
    DirectWithDisplay(&'static str),
    /// A single main argument followed by a named parameter; the engine
    /// takes the parameter first.
    Parameter(&'static str),
    /// The name also has a custom Python constructor signature.
    Custom,
}

use Form::*;
use Func::*;

const RENAMES: &[(Func, &str, Form)] = &[
    (Abs, "abs", Direct),
    (Arg, "phase", Direct),
    (Re, "real_part", DirectWithDisplay("Re")),
    (Im, "imaginary_part", DirectWithDisplay("Im")),
    (Asin, "arcsin", Direct),
    (Acos, "arccos", Direct),
    (Atan, "arctan", Direct),
    (Acot, "arccot", Direct),
    (Asec, "arcsec", Direct),
    (Acsc, "arccsc", Direct),
    (Asinh, "arcsinh", Direct),
    (Acosh, "arccosh", Direct),
    (Atanh, "arctanh", Direct),
    (Acoth, "arccoth", Direct),
    (Asech, "arcsech", Direct),
    (Acsch, "arccsch", Direct),
    (Atan2, "arctan2", Custom),
    (Min, "minimum", Direct),
    (Max, "maximum", Direct),
    (DiracDelta, "dirac_delta", Direct),
    (Gamma, "gamma_function", Direct),
    (Beta, "beta_function", Direct),
    (Zeta, "zeta_function", Custom),
    (LogGamma, "log_gamma", Direct),
    (Frac, "fractional_part", Custom),
    (Factorial2, "double_factorial", Direct),
    (Airyai, "airy_ai", Direct),
    (Airybi, "airy_bi", Direct),
    (Fresnels, "fresnel_sine", Direct),
    (Fresnelc, "fresnel_cosine", Direct),
    (LambertW, "lambert_w", Custom),
    (Lerchphi, "lerch_transcendent", Custom),
    (Hyper, "hypergeometric", Custom),
    (Ynm, "spherical_harmonic", Custom),
    (Heaviside, "heaviside", Custom),
    (Sinc, "sinc", Custom),
    (EllipticK, "elliptic_integral_first_kind", Custom),
    (EllipticF, "elliptic_integral_first_kind", Custom),
    (EllipticE, "elliptic_integral_second_kind", Custom),
    (KroneckerDelta, "kronecker_delta", Direct),
    (LeviCivita, "levi_civita", Direct),
    (RisingFactorial, "rising_factorial", Direct),
    (FallingFactorial, "falling_factorial", Direct),
    (Besselj, "bessel_first_kind", Parameter("order")),
    (Bessely, "bessel_second_kind", Parameter("order")),
    (Besseli, "modified_bessel_first_kind", Parameter("order")),
    (Besselk, "modified_bessel_second_kind", Parameter("order")),
    (Hankel1, "hankel_first_kind", Parameter("order")),
    (Hankel2, "hankel_second_kind", Parameter("order")),
    (Jn, "spherical_bessel_first_kind", Parameter("order")),
    (Yn, "spherical_bessel_second_kind", Parameter("order")),
    (Polylog, "polylog", Parameter("order")),
    (ChebyshevT, "chebyshev_first_kind", Parameter("degree")),
    (ChebyshevU, "chebyshev_second_kind", Parameter("degree")),
    (Hermite, "hermite_physicists", Parameter("degree")),
    (HermiteProb, "hermite_probabilists", Parameter("degree")),
    (Lowergamma, "gamma_lower", Parameter("s")),
    (Uppergamma, "gamma_upper", Parameter("s")),
    (TruncatedFrac, "fractional_part", Custom),
    (EllipticPi, "elliptic_integral_third_kind", Custom),
    (OwensT, "owens_t", Direct),
    (JacobiSn, "jacobi_sn", Custom),
    (JacobiCn, "jacobi_cn", Custom),
    (JacobiDn, "jacobi_dn", Custom),
    (JacobiAmplitude, "jacobi_amplitude", Custom),
    (Legendre, "legendre", Parameter("degree")),
    (Polygamma, "polygamma", Parameter("order")),
    (
        Expint,
        "generalized_exponential_integral",
        Parameter("order"),
    ),
    (Laguerre, "laguerre", Custom),
    (AssocLaguerre, "laguerre", Custom),
    (Gegenbauer, "gegenbauer", Custom),
    (Jacobi, "jacobi_polynomial", Custom),
    (Betainc, "beta_incomplete", Custom),
    (BetaincRegularized, "beta_incomplete_regularized", Custom),
    (Meijerg, "meijer_g", Custom),
    (Appellf1, "appell_f1", Custom),
    (Marcumq, "marcum_q", Custom),
    (Mathieuc, "mathieu_c", Custom),
    (Mathieus, "mathieu_s", Custom),
    (AssocLegendre, "associated_legendre", Custom),
];

/// Names not represented by `Func`. `None` means no native text spelling.
pub const OTHER: &[(&str, Option<&str>)] = &[
    ("oo", Some("infinity")),
    ("zoo", Some("complex_infinity")),
    ("Eq", Some("Equal")),
    ("Ne", Some("NotEqual")),
    ("Rational", None),
    ("Integer", None),
    ("cbrt", None),
    ("S", None),
    ("EulerGamma", None),
    ("Catalan", None),
    ("GoldenRatio", None),
    ("TribonacciConstant", None),
];

pub const CONSTANTS: &[(Special, &str)] = &[
    (Special::Pi, "pi"),
    (Special::E, "E"),
    (Special::ImaginaryUnit, "I"),
    (Special::Infinity, "infinity"),
    (Special::ComplexInfinity, "complex_infinity"),
    (Special::NaN, "nan"),
    (Special::True, "true"),
    (Special::False, "false"),
];

pub fn function(f: Func) -> Option<(&'static str, Form)> {
    RENAMES
        .iter()
        .find_map(|&(id, name, form)| (id == f).then_some((name, form)))
}

pub fn native_call(name: &str) -> Option<(Func, Form)> {
    RENAMES.iter().find_map(|&(id, spelling, form)| {
        (spelling == name || matches!(form, DirectWithDisplay(alias) if alias == name))
            .then_some((id, form))
    })
}

/// A native-only keyword of a function whose name both dialects use.
pub fn native_keyword(name: &str) -> Option<&'static str> {
    match name {
        "log" => Some("base"),
        "sinc" => Some("normalized"),
        _ => match native_call(name)? {
            (f, Parameter(keyword)) if f.name() == name => Some(keyword),
            _ => None,
        },
    }
}

/// These legacy callable spellings remain available as native symbol names.
pub fn former_greek_function(name: &str) -> Option<&'static str> {
    let f = match name {
        "gamma" => Gamma,
        "beta" => Beta,
        "zeta" => Zeta,
        _ => return None,
    };
    function(f).map(|(name, _)| name)
}

/// Permanent entries in the native namespace, independent of context lifetime.
pub(crate) fn builtin(key: &str) -> Option<&'static str> {
    static CALLS: LazyLock<HashSet<&'static str>> = LazyLock::new(|| {
        Func::ALL
            .into_iter()
            .map(Func::name)
            .filter(|name| former_greek_function(name).is_none())
            .chain(RENAMES.iter().map(|&(_, name, _)| name))
            .chain(RENAMES.iter().filter_map(|&(_, _, form)| match form {
                DirectWithDisplay(alias) => Some(alias),
                _ => None,
            }))
            .chain([
                "bernoulli_polynomial",
                "lcm",
                "sqrt",
                "root",
                "cube_root",
                "real_root",
                "ln",
                "haversine",
                "inverse_haversine",
                "versine",
                "gudermannian",
                "Equal",
                "NotEqual",
                "Lt",
                "Le",
                "Gt",
                "Ge",
                "Pow",
                "Add",
                "Mul",
                "Tuple",
                "And",
                "Or",
                "Not",
                "Float",
            ])
            .collect()
    });
    if CALLS.contains(key) {
        Some("built-in function")
    } else if matches!(key, "True" | "False")
        || CONSTANTS
            .iter()
            .any(|&(special, name)| special != Special::Pi && name == key)
    {
        Some("built-in constant")
    } else {
        // The decision on reserving pi / π for Symbol is still open.
        None
    }
}

pub fn sympy_only(name: &str) -> bool {
    OTHER.iter().any(|&(sympy, _)| sympy == name)
        || RENAMES
            .iter()
            .any(|&(f, native, _)| f.name() == name && native != name)
}

/// A diagnostic suffix for an absent name. It deliberately never participates
/// in lookup or successful calls. The same data generates the renames page.
pub fn missing_name_hint(scope: &str, name: &str) -> Option<String> {
    include_str!("native_name_hints.in")
        .lines()
        .find_map(|line| {
            let mut columns = line.split('\t');
            let receiver = columns.next()?;
            let former = columns.next()?;
            let native = columns.next()?;
            if former != name || !(receiver == scope || scope == "module" && receiver == "constant")
            {
                return None;
            }
            let mut hint = format!(". Did you mean '{native}'?");
            if let Some(guidance) = columns.next() {
                hint.push(' ');
                hint.push_str(guidance);
            }
            Some(hint)
        })
}

pub fn native_only(name: &str) -> bool {
    OTHER.iter().any(|&(_, native)| native == Some(name))
        || native_call(name).is_some_and(|(f, _)| f.name() != name && name != "abs")
}

/// The name-table key and scalar symbol identity. Keep the spelling the
/// user typed separately, as display metadata on the native symbol.
pub fn canonical_name(name: &str) -> &str {
    match name {
        "α" => "alpha",
        "β" => "beta",
        "γ" => "gamma",
        "δ" => "delta",
        "ε" => "epsilon",
        "ζ" => "zeta",
        "η" => "eta",
        "θ" => "theta",
        "ι" => "iota",
        "κ" => "kappa",
        "λ" | "lamda" => "lambda",
        "μ" => "mu",
        "ν" => "nu",
        "ξ" => "xi",
        "ο" => "omicron",
        "π" => "pi",
        "ρ" => "rho",
        "σ" => "sigma",
        "ς" => "varsigma",
        "τ" => "tau",
        "υ" => "upsilon",
        "φ" => "phi",
        "χ" => "chi",
        "ψ" => "psi",
        "ω" => "omega",
        "Α" => "Alpha",
        "Β" => "Beta",
        "Γ" => "Gamma",
        "Δ" => "Delta",
        "Ε" => "Epsilon",
        "Ζ" => "Zeta",
        "Η" => "Eta",
        "Θ" => "Theta",
        "Ι" => "Iota",
        "Κ" => "Kappa",
        "Λ" | "Lamda" => "Lambda",
        "Μ" => "Mu",
        "Ν" => "Nu",
        "Ξ" => "Xi",
        "Ο" => "Omicron",
        "Π" => "Pi",
        "Ρ" => "Rho",
        "Σ" => "Sigma",
        "Τ" => "Tau",
        "Υ" => "Upsilon",
        "Φ" => "Phi",
        "Χ" => "Chi",
        "Ψ" => "Psi",
        "Ω" => "Omega",
        _ => name,
    }
}
