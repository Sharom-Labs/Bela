//! The class tables of the two printers: `mathml_tag`'s translations, the
//! `_print_<Class>` methods each printer defines, and the SymPy classes of
//! a native node they are looked up under.

use crate::expr::{Compound, Expr, Node};

use super::settings::{MathmlSettings, MulSymbol};

/// `MathMLContentPrinter.mathml_tag`'s table.
const CONTENT_TAGS: &[(&str, &str)] = &[
    ("Add", "plus"),
    ("Mul", "times"),
    ("Derivative", "diff"),
    ("Number", "cn"),
    ("int", "cn"),
    ("Pow", "power"),
    ("Max", "max"),
    ("Min", "min"),
    ("Abs", "abs"),
    ("And", "and"),
    ("Or", "or"),
    ("Xor", "xor"),
    ("Not", "not"),
    ("Implies", "implies"),
    ("Symbol", "ci"),
    ("MatrixSymbol", "ci"),
    ("RandomSymbol", "ci"),
    ("Integral", "int"),
    ("Sum", "sum"),
    ("sin", "sin"),
    ("cos", "cos"),
    ("tan", "tan"),
    ("cot", "cot"),
    ("csc", "csc"),
    ("sec", "sec"),
    ("sinh", "sinh"),
    ("cosh", "cosh"),
    ("tanh", "tanh"),
    ("coth", "coth"),
    ("csch", "csch"),
    ("sech", "sech"),
    ("asin", "arcsin"),
    ("asinh", "arcsinh"),
    ("acos", "arccos"),
    ("acosh", "arccosh"),
    ("atan", "arctan"),
    ("atanh", "arctanh"),
    ("atan2", "arctan"),
    ("acot", "arccot"),
    ("acoth", "arccoth"),
    ("asec", "arcsec"),
    ("asech", "arcsech"),
    ("acsc", "arccsc"),
    ("acsch", "arccsch"),
    ("log", "ln"),
    ("Equality", "eq"),
    ("Unequality", "neq"),
    ("GreaterThan", "geq"),
    ("LessThan", "leq"),
    ("StrictGreaterThan", "gt"),
    ("StrictLessThan", "lt"),
    ("Union", "union"),
    ("Intersection", "intersect"),
];

/// `MathMLPresentationPrinter.mathml_tag`'s table.
const PRESENTATION_TAGS: &[(&str, &str)] = &[
    ("Number", "mn"),
    ("Limit", "&#x2192;"),
    ("Derivative", "&dd;"),
    ("int", "mn"),
    ("Symbol", "mi"),
    ("Integral", "&int;"),
    ("Sum", "&#x2211;"),
    ("sin", "sin"),
    ("cos", "cos"),
    ("tan", "tan"),
    ("cot", "cot"),
    ("asin", "arcsin"),
    ("asinh", "arcsinh"),
    ("acos", "arccos"),
    ("acosh", "arccosh"),
    ("atan", "arctan"),
    ("atanh", "arctanh"),
    ("acot", "arccot"),
    ("atan2", "arctan"),
    ("Equality", "="),
    ("Unequality", "&#x2260;"),
    ("GreaterThan", "&#x2265;"),
    ("LessThan", "&#x2264;"),
    ("StrictGreaterThan", ">"),
    ("StrictLessThan", "<"),
    ("lerchphi", "&#x3A6;"),
    ("zeta", "&#x3B6;"),
    ("dirichlet_eta", "&#x3B7;"),
    ("elliptic_k", "&#x39A;"),
    ("lowergamma", "&#x3B3;"),
    ("uppergamma", "&#x393;"),
    ("gamma", "&#x393;"),
    ("totient", "&#x3D5;"),
    ("reduced_totient", "&#x3BB;"),
    ("primenu", "&#x3BD;"),
    ("primeomega", "&#x3A9;"),
    ("owens_t", "T"),
    ("fresnels", "S"),
    ("fresnelc", "C"),
    ("LambertW", "W"),
    ("Heaviside", "&#x398;"),
    ("BooleanTrue", "True"),
    ("BooleanFalse", "False"),
    ("NoneType", "None"),
    ("mathieus", "S"),
    ("mathieuc", "C"),
    ("mathieusprime", "S&#x2032;"),
    ("mathieucprime", "C&#x2032;"),
    ("Lambda", "lambda"),
];

/// The `_print_<Class>` methods of `MathMLContentPrinter`.
pub const CONTENT_METHODS: &[&str] = &[
    "Add",
    "AssocOp",
    "Basic",
    "BooleanFalse",
    "BooleanTrue",
    "Complement",
    "Derivative",
    "EmptySet",
    "EulerGamma",
    "Exp1",
    "FiniteSet",
    "Float",
    "Function",
    "GoldenRatio",
    "ImaginaryUnit",
    "Implies",
    "Infinity",
    "Integral",
    "Lambda",
    "Limit",
    "MatrixBase",
    "MatrixSymbol",
    "Mul",
    "NaN",
    "NegativeInfinity",
    "Not",
    "Number",
    "Pi",
    "Piecewise",
    "Pow",
    "ProductSet",
    "RandomSymbol",
    "Rational",
    "Relational",
    "Sum",
    "Symbol",
    "Xor",
    "int",
    "list",
];

/// The `_print_<Class>` methods of `MathMLPresentationPrinter`.
pub const PRESENTATION_METHODS: &[&str] = &[
    "AccumulationBounds",
    "Abs",
    "Add",
    "Adjoint",
    "And",
    "AssocOp",
    "BaseScalar",
    "BaseVector",
    "Basic",
    "BasisDependent",
    "BooleanFalse",
    "BooleanTrue",
    "ComplexInfinity",
    "ComplexSpace",
    "Complement",
    "Complexes",
    "Contains",
    "Cross",
    "Curl",
    "Dagger",
    "Derivative",
    "Determinant",
    "Divergence",
    "Dot",
    "Ei",
    "EmptySet",
    "Equivalent",
    "EulerGamma",
    "Exp1",
    "FiniteSet",
    "Float",
    "FockSpace",
    "Function",
    "GoldenRatio",
    "Gradient",
    "HBar",
    "HadamardProduct",
    "HilbertSpace",
    "Identity",
    "ImaginaryUnit",
    "Implies",
    "Indexed",
    "IndexedBase",
    "Infinity",
    "Integers",
    "Integral",
    "Intersection",
    "Interval",
    "Inverse",
    "Lambda",
    "Laplacian",
    "Limit",
    "MatMul",
    "MatPow",
    "MatrixBase",
    "MatrixElement",
    "MatrixSymbol",
    "Max",
    "Min",
    "Mul",
    "NaN",
    "Naturals",
    "Naturals0",
    "NegativeInfinity",
    "NoneType",
    "Not",
    "Number",
    "OneMatrix",
    "Or",
    "Pi",
    "Pow",
    "ProductSet",
    "RandomSymbol",
    "Range",
    "Rational",
    "Reals",
    "Relational",
    "SingularityFunction",
    "Sum",
    "Symbol",
    "SymmetricDifference",
    "Transpose",
    "TribonacciConstant",
    "Tuple",
    "Union",
    "UniversalSet",
    "VectorZero",
    "Xor",
    "ZeroMatrix",
    "assoc_laguerre",
    "assoc_legendre",
    "bell",
    "bernoulli",
    "binomial",
    "bool",
    "catalan",
    "ceiling",
    "chebyshevt",
    "chebyshevu",
    "conjugate",
    "elliptic_e",
    "elliptic_f",
    "elliptic_pi",
    "euler",
    "exp",
    "expint",
    "factorial",
    "factorial2",
    "fibonacci",
    "floor",
    "frozenset",
    "gegenbauer",
    "hermite",
    "im",
    "int",
    "jacobi",
    "laguerre",
    "legendre",
    "lucas",
    "polylog",
    "re",
    "set",
    "stieltjes",
    "tribonacci",
    "tuple",
];

/// `mathml_tag` of an object of the class `name`, whose bases are `mro`
/// (most specific first): the first class with a translation, else (for a
/// product, the presentation printer's multiplication symbol) the class
/// name in lower case. None for a `mul_symbol` that isn't a string.
pub fn tag_from_mro(
    presentation: bool,
    name: &str,
    mro: &[&str],
    s: &MathmlSettings,
) -> Option<String> {
    let table = if presentation {
        PRESENTATION_TAGS
    } else {
        CONTENT_TAGS
    };
    for n in std::iter::once(&name).chain(mro) {
        if let Some((_, t)) = table.iter().find(|(k, _)| k == n) {
            return Some(t.to_string());
        }
    }
    if presentation && name == "Mul" {
        return mul_symbol(s).map(str::to_string);
    }
    Some(name.to_lowercase())
}

/// The presentation printer's multiplication symbol.
pub fn mul_symbol(s: &MathmlSettings) -> Option<&str> {
    Some(match &s.mul_symbol {
        MulSymbol::Invisible => "&InvisibleTimes;",
        MulSymbol::Str(m) if m == "None" => "&InvisibleTimes;",
        MulSymbol::Str(m) if m == "times" => "&#xD7;",
        MulSymbol::Str(m) if m == "dot" => "&#xB7;",
        MulSymbol::Str(m) if m == "ldot" => "&#x2024;",
        MulSymbol::Str(m) => m,
        MulSymbol::Invalid => return None,
    })
}

/// The SymPy classes of a native node, most specific first: those of the
/// code printers' table, with the bases of the vector classes and of
/// `Lambda`.
pub fn mro(e: &Expr) -> Vec<&'static str> {
    let mut m = crate::mro::mro(e);
    // `sympy.physics.quantum.dagger` renames `adjoint` to `Dagger`.
    if let Node::Func(f @ crate::Func::Adjoint, _) = e.node() {
        let name = bela_core::ext::func_name(*f);
        for n in m.iter_mut().filter(|n| **n == "adjoint") {
            *n = name;
        }
    }
    if let Node::Compound(k, _) = e.node() {
        let bases: &[&str] = match k {
            Compound::BaseVector => &["Vector", "BasisDependent", "AtomicExpr", "Atom", "Expr"],
            Compound::BaseDyadic => &["Dyadic", "BasisDependent", "AtomicExpr", "Atom", "Expr"],
            Compound::VectorAdd => &[
                "BasisDependentAdd",
                "Vector",
                "BasisDependent",
                "Add",
                "Expr",
                "AssocOp",
            ],
            Compound::DyadicAdd => &[
                "BasisDependentAdd",
                "Dyadic",
                "BasisDependent",
                "Add",
                "Expr",
                "AssocOp",
            ],
            Compound::VectorMul => &[
                "BasisDependentMul",
                "Vector",
                "BasisDependent",
                "Mul",
                "Expr",
                "AssocOp",
            ],
            Compound::DyadicMul => &[
                "BasisDependentMul",
                "Dyadic",
                "BasisDependent",
                "Mul",
                "Expr",
                "AssocOp",
            ],
            Compound::VectorZero => &["BasisDependentZero", "Vector", "BasisDependent", "Expr"],
            Compound::DyadicZero => &["BasisDependentZero", "Dyadic", "BasisDependent", "Expr"],
            Compound::Cross => &["Vector", "BasisDependent", "Expr"],
            Compound::BaseScalar => &["AtomicExpr", "Atom", "Expr"],
            Compound::Dot | Compound::Lambda => &["Expr"],
            Compound::IdentityFunction => &["Lambda", "Expr"],
            Compound::Curl | Compound::Divergence | Compound::Gradient | Compound::Laplacian => {
                &["_Operator", "Expr"]
            }
            _ => return m,
        };
        let name = m[0];
        m = std::iter::once(name)
            .chain(bases.iter().copied())
            .chain(std::iter::once("Basic"))
            .collect();
    }
    m
}

/// The first of `mro` the printer has a method for (`Basic` if none).
pub fn method_of<'m>(presentation: bool, mro: &[&'m str]) -> &'m str {
    let methods = if presentation {
        PRESENTATION_METHODS
    } else {
        CONTENT_METHODS
    };
    mro.iter()
        .find(|n| methods.contains(n))
        .copied()
        .unwrap_or("Basic")
}
