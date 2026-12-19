//! The C printers' known functions (`known_functions_C89`, `_C99`, the
//! C++17 additions), reserved words and math macros.

use super::super::Class;
use super::super::settings::Known;
use crate::expr::{Context, Expr, Func, Special};

/// `known_functions_C89`, without `Abs` (a conditional entry).
const C89: &[(&str, &str)] = &[
    ("sin", "sin"),
    ("cos", "cos"),
    ("tan", "tan"),
    ("asin", "asin"),
    ("acos", "acos"),
    ("atan", "atan"),
    ("atan2", "atan2"),
    ("exp", "exp"),
    ("log", "log"),
    ("log10", "log10"),
    ("sinh", "sinh"),
    ("cosh", "cosh"),
    ("tanh", "tanh"),
    ("floor", "floor"),
    ("ceiling", "ceil"),
    ("sqrt", "sqrt"),
];

/// The additions of `known_functions_C99`.
const C99: &[(&str, &str)] = &[
    ("exp2", "exp2"),
    ("expm1", "expm1"),
    ("log2", "log2"),
    ("log1p", "log1p"),
    ("Cbrt", "cbrt"),
    ("hypot", "hypot"),
    ("fma", "fma"),
    ("loggamma", "lgamma"),
    ("erfc", "erfc"),
    ("Max", "fmax"),
    ("Min", "fmin"),
    ("asinh", "asinh"),
    ("acosh", "acosh"),
    ("atanh", "atanh"),
    ("erf", "erf"),
    ("gamma", "tgamma"),
];

/// The additions of `CXX17CodePrinter._kf`.
const CXX17: &[(&str, &str)] = &[("beta", "beta"), ("Ei", "expint"), ("zeta", "riemann_zeta")];

/// The names `Abs` prints as: for a non-integer and an integer argument.
pub const ABS: (&str, &str) = ("fabs", "abs");

/// The class's `_kf` without `Abs`, as `(name, function)` pairs.
pub fn functions(class: Class) -> Vec<(&'static str, &'static str)> {
    let mut v: Vec<(&str, &str)> = C89.to_vec();
    if matches!(class, Class::C99 | Class::C11 | Class::Cxx11 | Class::Cxx17) {
        v.extend_from_slice(C99);
    }
    if class == Class::Cxx17 {
        v.extend_from_slice(CXX17);
    }
    v
}

/// The instance's `known_functions` before `user_functions`.
pub fn instance_functions(class: Class) -> Vec<(String, Known)> {
    let mut v = vec![("Abs".to_string(), Known::Conditional)];
    v.extend(
        functions(class)
            .into_iter()
            .map(|(k, f)| (k.to_string(), Known::Name(f.to_string()))),
    );
    v
}

const RESERVED_C: &[&str] = &[
    "auto", "break", "case", "char", "const", "continue", "default", "do", "double", "else",
    "enum", "extern", "float", "for", "goto", "if", "int", "long", "register", "return", "short",
    "signed", "sizeof", "static", "struct", "entry", "switch", "typedef", "union", "unsigned",
    "void", "volatile", "while",
];
const RESERVED_C99: &[&str] = &["inline", "restrict"];
const RESERVED_CXX98: &[&str] = &[
    "and",
    "and_eq",
    "asm",
    "auto",
    "bitand",
    "bitor",
    "bool",
    "break",
    "case",
    "catch,",
    "char",
    "class",
    "compl",
    "const",
    "const_cast",
    "continue",
    "default",
    "delete",
    "do",
    "double",
    "dynamic_cast",
    "else",
    "enum",
    "explicit",
    "export",
    "extern",
    "false",
    "float",
    "for",
    "friend",
    "goto",
    "if",
    "inline",
    "int",
    "long",
    "mutable",
    "namespace",
    "new",
    "not",
    "not_eq",
    "operator",
    "or",
    "or_eq",
    "private",
    "protected",
    "public",
    "register",
    "reinterpret_cast",
    "return",
    "short",
    "signed",
    "sizeof",
    "static",
    "static_cast",
    "struct",
    "switch",
    "template",
    "this",
    "throw",
    "true",
    "try",
    "typedef",
    "typeid",
    "typename",
    "union",
    "unsigned",
    "using",
    "virtual",
    "void",
    "volatile",
    "wchar_t",
    "while",
    "xor",
    "xor_eq",
];
const RESERVED_CXX11: &[&str] = &[
    "alignas",
    "alignof",
    "char16_t",
    "char32_t",
    "constexpr",
    "decltype",
    "noexcept",
    "nullptr",
    "static_assert",
    "thread_local",
];

/// The class's `reserved_words`.
pub fn reserved_words(class: Class) -> Vec<&'static str> {
    match class {
        Class::C89 => RESERVED_C.to_vec(),
        Class::C99 | Class::C11 => [RESERVED_C, RESERVED_C99].concat(),
        Class::Cxx98 => RESERVED_CXX98.to_vec(),
        Class::Cxx11 => [RESERVED_CXX98, RESERVED_CXX11].concat(),
        _ => [RESERVED_CXX98, RESERVED_CXX11]
            .concat()
            .into_iter()
            .filter(|w| *w != "register")
            .collect(),
    }
}

/// `get_math_macros()`: the expressions `math.h` has macros for (without
/// the entries of `sympy.codegen.cfunctions`).
pub fn math_macros() -> Vec<(Expr, String)> {
    let c = Context::global();
    let try_macros = || -> crate::Result<Vec<(Expr, String)>> {
        let e = c.special(Special::E);
        let pi = c.special(Special::Pi);
        let two = c.int(2);
        let log = |x: &Expr| c.func(Func::Log, std::slice::from_ref(x));
        let inv = |x: &Expr| c.pow(x, &c.int(-1));
        let ln2 = log(&two)?;
        let sqrt_pi = c.sqrt(&pi)?;
        let sqrt2 = c.sqrt(&two)?;
        let half = c.rational(1, 2)?;
        let quarter = c.rational(1, 4)?;
        // `Sqrt` and `log2` of `sympy.codegen.cfunctions`.
        let csqrt = |x: &Expr| c.func(Func::CSqrt, std::slice::from_ref(x));
        let log2_e = c.func(Func::Log2, std::slice::from_ref(&e))?;
        Ok(vec![
            (e, "M_E".into()),
            (log2_e, "M_LOG2E".into()),
            (inv(&ln2)?, "M_LOG2E".into()),
            (ln2.clone(), "M_LN2".into()),
            (log(&c.int(10))?, "M_LN10".into()),
            (pi.clone(), "M_PI".into()),
            (c.mul([half, pi.clone()])?, "M_PI_2".into()),
            (c.mul([quarter, pi.clone()])?, "M_PI_4".into()),
            (inv(&pi)?, "M_1_PI".into()),
            (c.mul([two.clone(), inv(&pi)?])?, "M_2_PI".into()),
            (c.mul([two.clone(), inv(&sqrt_pi)?])?, "M_2_SQRTPI".into()),
            (
                c.mul([two.clone(), inv(&csqrt(&pi)?)?])?,
                "M_2_SQRTPI".into(),
            ),
            (sqrt2.clone(), "M_SQRT2".into()),
            (csqrt(&two)?, "M_SQRT2".into()),
            (inv(&sqrt2)?, "M_SQRT1_2".into()),
            (inv(&csqrt(&two)?)?, "M_SQRT1_2".into()),
        ])
    };
    try_macros().unwrap_or_default()
}
