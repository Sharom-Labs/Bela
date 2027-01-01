//! The known functions and constants of the Python code printers
//! (`_known_functions*`, `_known_constants*` of `pycode.py` and
//! `numpy.py`), and each class's `_kf`/`_kc`.

use super::super::Class;

/// Python's reserved words (`pycode._kw`).
pub const RESERVED: &[&str] = &[
    "and", "as", "assert", "break", "class", "continue", "def", "del", "elif", "else", "except",
    "finally", "for", "from", "global", "if", "import", "in", "is", "lambda", "not", "or", "pass",
    "raise", "return", "try", "while", "with", "yield", "None", "False", "nonlocal", "True",
];

/// `_known_functions`.
const PLAIN: &[(&str, &str)] = &[("Abs", "abs"), ("Min", "min"), ("Max", "max")];

/// `_known_functions_math`.
pub const MATH: &[(&str, &str)] = &[
    ("acos", "acos"),
    ("acosh", "acosh"),
    ("asin", "asin"),
    ("asinh", "asinh"),
    ("atan", "atan"),
    ("atan2", "atan2"),
    ("atanh", "atanh"),
    ("ceiling", "ceil"),
    ("cos", "cos"),
    ("cosh", "cosh"),
    ("erf", "erf"),
    ("erfc", "erfc"),
    ("exp", "exp"),
    ("expm1", "expm1"),
    ("factorial", "factorial"),
    ("floor", "floor"),
    ("gamma", "gamma"),
    ("hypot", "hypot"),
    ("isinf", "isinf"),
    ("isnan", "isnan"),
    ("loggamma", "lgamma"),
    ("log", "log"),
    ("ln", "log"),
    ("log10", "log10"),
    ("log1p", "log1p"),
    ("log2", "log2"),
    ("sin", "sin"),
    ("sinh", "sinh"),
    ("Sqrt", "sqrt"),
    ("tan", "tan"),
    ("tanh", "tanh"),
];

/// `_known_constants_math`.
const MATH_CONSTANTS: &[(&str, &str)] = &[
    ("Exp1", "e"),
    ("Pi", "pi"),
    ("E", "e"),
    ("Infinity", "inf"),
    ("NaN", "nan"),
    ("ComplexInfinity", "nan"),
];

/// `_known_functions_mpmath` beyond the `math` ones (without `log1p` and
/// `log2`).
const MPMATH_EXTRA: &[(&str, &str)] = &[
    ("beta", "beta"),
    ("frac", "frac"),
    ("fresnelc", "fresnelc"),
    ("fresnels", "fresnels"),
    ("sign", "sign"),
    ("loggamma", "loggamma"),
    ("hyper", "hyper"),
    ("meijerg", "meijerg"),
    ("besselj", "besselj"),
    ("bessely", "bessely"),
    ("besseli", "besseli"),
    ("besselk", "besselk"),
];

/// `_known_constants_mpmath`.
const MPMATH_CONSTANTS: &[(&str, &str)] = &[
    ("Exp1", "e"),
    ("Pi", "pi"),
    ("GoldenRatio", "phi"),
    ("EulerGamma", "euler"),
    ("Catalan", "catalan"),
    ("NaN", "nan"),
    ("Infinity", "inf"),
    ("NegativeInfinity", "ninf"),
];

/// `_known_functions_cmath`.
const CMATH: &[&str] = &[
    "exp", "sqrt", "log", "cos", "sin", "tan", "acos", "asin", "atan", "cosh", "sinh", "tanh",
    "acosh", "asinh", "atanh",
];

/// `_known_constants_cmath`.
const CMATH_CONSTANTS: &[(&str, &str)] = &[
    ("Pi", "pi"),
    ("E", "e"),
    ("Infinity", "inf"),
    ("NegativeInfinity", "-inf"),
];

/// `_known_functions_numpy` beyond the `math` ones, which it keeps but
/// for `erf erfc factorial gamma loggamma`.
const NUMPY_EXTRA: &[(&str, &str)] = &[
    ("acos", "arccos"),
    ("acosh", "arccosh"),
    ("asin", "arcsin"),
    ("asinh", "arcsinh"),
    ("atan", "arctan"),
    ("atan2", "arctan2"),
    ("atanh", "arctanh"),
    ("exp2", "exp2"),
    ("sign", "sign"),
    ("logaddexp", "logaddexp"),
    ("logaddexp2", "logaddexp2"),
    ("isinf", "isinf"),
    ("isnan", "isnan"),
];
const NOT_IN_NUMPY: &[&str] = &["erf", "erfc", "factorial", "gamma", "loggamma"];

/// `_known_constants_numpy`.
const NUMPY_CONSTANTS: &[(&str, &str)] = &[
    ("Exp1", "e"),
    ("Pi", "pi"),
    ("EulerGamma", "euler_gamma"),
    ("NaN", "nan"),
    ("Infinity", "inf"),
];

/// `_known_functions_scipy_special`.
const SCIPY: &[(&str, &str)] = &[
    ("Ei", "expi"),
    ("erf", "erf"),
    ("erfc", "erfc"),
    ("owens_t", "owens_t"),
    ("besselj", "jv"),
    ("bessely", "yv"),
    ("besseli", "iv"),
    ("besselk", "kv"),
    ("cosm1", "cosm1"),
    ("powm1", "powm1"),
    ("factorial", "factorial"),
    ("gamma", "gamma"),
    ("loggamma", "gammaln"),
    ("digamma", "psi"),
    ("polygamma", "polygamma"),
    ("RisingFactorial", "poch"),
    ("jacobi", "eval_jacobi"),
    ("gegenbauer", "eval_gegenbauer"),
    ("chebyshevt", "eval_chebyt"),
    ("chebyshevu", "eval_chebyu"),
    ("legendre", "eval_legendre"),
    ("hermite", "eval_hermite"),
    ("laguerre", "eval_laguerre"),
    ("assoc_laguerre", "eval_genlaguerre"),
    ("beta", "beta"),
    ("LambertW", "lambertw"),
];

/// `_known_constants_scipy_constants`.
const SCIPY_CONSTANTS: &[(&str, &str)] = &[("GoldenRatio", "golden_ratio"), ("Pi", "pi")];

type Table = Vec<(String, String)>;

fn prefixed(prefix: &str, t: &[(&str, &str)]) -> Table {
    t.iter()
        .map(|(k, v)| (k.to_string(), format!("{prefix}{v}")))
        .collect()
}

/// `dict(a, **b)`.
fn merged(mut a: Table, b: Table) -> Table {
    for (k, v) in b {
        match a.iter_mut().find(|(k2, _)| *k2 == k) {
            Some(slot) => slot.1 = v,
            None => a.push((k, v)),
        }
    }
    a
}

/// `_known_functions_numpy`, with `prefix` (`numpy.`, `cupy.`, ...).
fn numpy_functions(prefix: &str) -> Table {
    let math: Vec<(&str, &str)> = MATH
        .iter()
        .filter(|(k, _)| !NOT_IN_NUMPY.contains(k))
        .copied()
        .collect();
    merged(prefixed(prefix, &math), prefixed(prefix, NUMPY_EXTRA))
}

/// `PythonCodePrinter._kf`.
fn python_kf() -> Table {
    merged(prefixed("", PLAIN), prefixed("math.", MATH))
}

/// `NumExprPrinter._numexpr_functions`, in SymPy's order.
pub const NUMEXPR_FUNCTIONS: &[(&str, &str)] = &[
    ("sin", "sin"),
    ("cos", "cos"),
    ("tan", "tan"),
    ("asin", "arcsin"),
    ("acos", "arccos"),
    ("atan", "arctan"),
    ("atan2", "arctan2"),
    ("sinh", "sinh"),
    ("cosh", "cosh"),
    ("tanh", "tanh"),
    ("asinh", "arcsinh"),
    ("acosh", "arccosh"),
    ("atanh", "arctanh"),
    ("ln", "log"),
    ("log", "log"),
    ("exp", "exp"),
    ("sqrt", "sqrt"),
    ("Abs", "abs"),
    ("conjugate", "conj"),
    ("im", "imag"),
    ("re", "real"),
    ("where", "where"),
    ("complex", "complex"),
    ("contains", "contains"),
];

/// The functions the class itself prints with `_print_known_func` (the
/// table its module `setattr`s methods for).
pub fn own_functions(class: Class) -> Table {
    match class {
        Class::Python => python_kf(),
        Class::Mpmath => {
            let math: Vec<(&str, &str)> = MATH
                .iter()
                .filter(|(k, _)| !["log1p", "log2"].contains(k))
                .copied()
                .collect();
            merged(
                prefixed("", PLAIN),
                merged(
                    prefixed("mpmath.", &math),
                    prefixed("mpmath.", MPMATH_EXTRA),
                ),
            )
        }
        Class::Cmath => CMATH
            .iter()
            .map(|k| (k.to_string(), k.to_string()))
            .collect(),
        Class::NumPy => numpy_functions("numpy."),
        Class::SciPy => prefixed("scipy.special.", SCIPY),
        Class::CuPy => numpy_functions("cupy."),
        Class::Jax => numpy_functions("jax.numpy."),
        _ => Vec::new(),
    }
}

/// The constants the class itself prints with `_print_known_const`.
pub fn own_constants(class: Class) -> Table {
    match class {
        Class::Python => prefixed("math.", MATH_CONSTANTS),
        Class::Mpmath => prefixed("mpmath.", MPMATH_CONSTANTS),
        Class::Cmath => prefixed("cmath.", CMATH_CONSTANTS),
        Class::NumPy => prefixed("numpy.", NUMPY_CONSTANTS),
        Class::SciPy => prefixed("scipy.constants.", SCIPY_CONSTANTS),
        Class::CuPy => prefixed("cupy.", NUMPY_CONSTANTS),
        Class::Jax => prefixed("jax.numpy.", NUMPY_CONSTANTS),
        _ => Vec::new(),
    }
}

/// The instance's `known_functions` before `user_functions`: the class's
/// `_kf` (as `NumPyPrinter.__init__` merges it with
/// `PythonCodePrinter._kf`).
pub fn instance_functions(class: Class) -> Table {
    match class {
        Class::Mpmath | Class::Cmath => own_functions(class),
        Class::Interval => own_functions(Class::Mpmath),
        Class::NumPy | Class::CuPy | Class::Jax => merged(python_kf(), own_functions(class)),
        Class::SciPy => merged(
            merged(python_kf(), own_functions(Class::NumPy)),
            own_functions(Class::SciPy),
        ),
        _ => python_kf(),
    }
}

/// The instance's `known_constants` before `user_constants` (`_kc`).
pub fn instance_constants(class: Class) -> Table {
    match class {
        Class::Mpmath | Class::Cmath | Class::NumPy | Class::CuPy | Class::Jax => {
            own_constants(class)
        }
        Class::SciPy => merged(own_constants(Class::NumPy), own_constants(Class::SciPy)),
        Class::Interval => own_constants(Class::Mpmath),
        _ => own_constants(Class::Python),
    }
}

/// Whether `name` is one of the functions `class` prints with
/// `_print_known_func`.
pub fn is_own_function(class: Class, name: &str) -> bool {
    match class {
        Class::Python => PLAIN.iter().chain(MATH).any(|(k, _)| *k == name),
        Class::Mpmath => {
            PLAIN.iter().chain(MPMATH_EXTRA).any(|(k, _)| *k == name)
                || (MATH.iter().any(|(k, _)| *k == name) && !["log1p", "log2"].contains(&name))
        }
        Class::Cmath => CMATH.contains(&name),
        Class::NumPy | Class::CuPy | Class::Jax => {
            NUMPY_EXTRA.iter().any(|(k, _)| *k == name)
                || (MATH.iter().any(|(k, _)| *k == name) && !NOT_IN_NUMPY.contains(&name))
        }
        Class::SciPy => SCIPY.iter().any(|(k, _)| *k == name),
        _ => false,
    }
}

/// Whether `name` is one of the constants `class` prints with
/// `_print_known_const`.
pub fn is_own_constant(class: Class, name: &str) -> bool {
    let t: &[(&str, &str)] = match class {
        Class::Python => MATH_CONSTANTS,
        Class::Mpmath => MPMATH_CONSTANTS,
        Class::Cmath => CMATH_CONSTANTS,
        Class::NumPy | Class::CuPy | Class::Jax => NUMPY_CONSTANTS,
        Class::SciPy => SCIPY_CONSTANTS,
        _ => &[],
    };
    t.iter().any(|(k, _)| *k == name)
}
