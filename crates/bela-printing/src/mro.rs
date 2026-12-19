//! The SymPy classes of a native node, most specific first: the names
//! `Printer._print` looks up `_print_<name>` methods under.

use crate::expr::{Compound, Expr, Func, Node, Special};
use crate::number::Number;
use bela_matrices::MatClass;

const ATOMIC: &[&str] = &["AtomicExpr", "Atom", "Expr", "Basic"];
const NUMBER: &[&str] = &["Number", "AtomicExpr", "Atom", "Expr", "Basic"];
const FUNCTION: &[&str] = &[
    "DefinedFunction",
    "Function",
    "Application",
    "Expr",
    "Basic",
];
const BOOLEAN_FUNCTION: &[&str] = &["BooleanFunction", "Application", "Boolean", "Basic"];
const MATRIX_EXPR: &[&str] = &["MatrixExpr", "Expr", "Basic"];

fn chain(head: &[&'static str], tail: &[&'static str]) -> Vec<&'static str> {
    head.iter().chain(tail).copied().collect()
}

/// The MRO class names of `e`.
pub fn mro(e: &Expr) -> Vec<&'static str> {
    if let Some(k) = bela_core::indexed::kind(e) {
        return chain(&[k.name()], ATOMIC);
    }
    match e.node() {
        Node::Number(Number::Integer(i)) => {
            let head: &[&str] = if i.is_zero() {
                &["Zero", "IntegerConstant"]
            } else if i.is_one() {
                &["One", "IntegerConstant"]
            } else if i.to_i64() == Some(-1) {
                &["NegativeOne", "IntegerConstant"]
            } else {
                &[]
            };
            chain(&chain(head, &["Integer", "Rational"]), NUMBER)
        }
        Node::Number(Number::Rational(r)) => {
            let half = r.numer().is_one() && r.denom().to_i64() == Some(2);
            let head: &[&str] = if half {
                &["Half", "RationalConstant", "Rational"]
            } else {
                &["Rational"]
            };
            chain(head, NUMBER)
        }
        Node::Number(Number::Float(_)) => chain(&["Float"], NUMBER),
        Node::Symbol(s) => {
            let head: &[&str] = if s.dummy_index().is_some() {
                &["Dummy", "Symbol"]
            } else {
                &["Symbol"]
            };
            chain(head, &["AtomicExpr", "Atom", "Expr", "Boolean", "Basic"])
        }
        Node::Special(s) => special(*s),
        Node::Str(_) => vec!["Str", "Atom", "Basic"],
        Node::Add(_) => vec!["Add", "Expr", "AssocOp", "Basic"],
        Node::Mul(_) => vec!["Mul", "Expr", "AssocOp", "Basic"],
        Node::Pow(_) => vec!["Pow", "Expr", "Basic"],
        Node::Func(f, _) => func(*f),
        Node::Apply(h, _) if h.is_undefined() => {
            vec!["AppliedUndef", "Function", "Application", "Expr", "Basic"]
        }
        Node::Apply(..) => vec!["Function", "Application", "Expr", "Basic"],
        Node::Compound(k, _) => compound(*k),
        Node::Opaque(c, _) if let Some(class) = MatClass::from_name(c.name()) => matrix(class),
        Node::Opaque(c, _) if c.name() == "ImmutableDenseNDimArray" => vec![
            "ImmutableDenseNDimArray",
            "DenseNDimArray",
            "ImmutableNDimArray",
            "NDimArray",
            "Basic",
        ],
        Node::Opaque(c, _) if c.name() == "ImmutableSparseNDimArray" => vec![
            "ImmutableSparseNDimArray",
            "SparseNDimArray",
            "ImmutableNDimArray",
            "NDimArray",
            "Basic",
        ],
        Node::Opaque(c, _) if c.def().assoc_is_mul() == Some(false) => {
            vec!["Add", "Expr", "AssocOp", "Basic"]
        }
        Node::Opaque(c, _) if c.def().assoc_is_mul() == Some(true) => {
            vec!["Mul", "Expr", "AssocOp", "Basic"]
        }
        Node::Opaque(c, _) if c.is_expr() => vec!["Expr", "Basic"],
        Node::Opaque(..) => vec!["Basic"],
        // `Node` is `#[non_exhaustive]` outside the kernel; every variant
        // is matched above.
        _ => unreachable!("unmatched Node variant"),
    }
}

fn special(s: Special) -> Vec<&'static str> {
    match s {
        Special::NaN | Special::Infinity | Special::NegativeInfinity => {
            chain(&[s.class_name()], NUMBER)
        }
        Special::ComplexInfinity | Special::ImaginaryUnit => chain(&[s.class_name()], ATOMIC),
        Special::True | Special::False => {
            vec![s.class_name(), "BooleanAtom", "Boolean", "Basic"]
        }
        _ => chain(&[s.class_name(), "NumberSymbol"], ATOMIC),
    }
}

fn func(f: Func) -> Vec<&'static str> {
    use Func::*;
    // The functions of `sympy.codegen` are plain `Function`s (the
    // Fortran ones `FFunction`s, `isnan` and `isinf` `BooleanFunction`s).
    if f.is_codegen_fn() {
        let mid: &[&str] = match f {
            Isnan | Isinf => return chain(&[f.name()], BOOLEAN_FUNCTION),
            FFunction => &[],
            F95Function => &["FFunction"],
            Merge => &["F95Function", "FFunction"],
            Isign | Dsign | Cmplx | FKind => &["FFunction"],
            _ => &[],
        };
        return chain(
            &chain(&[f.name()], mid),
            &["Function", "Application", "Expr", "Basic"],
        );
    }
    let mid: &[&str] = match f {
        Sin | Cos | Tan | Cot => &["TrigonometricFunction"],
        Sec | Csc => &["ReciprocalTrigonometricFunction", "TrigonometricFunction"],
        Asin | Acos | Atan | Acot | Asec | Acsc | Atan2 => &["InverseTrigonometricFunction"],
        Sinh | Cosh | Tanh | Coth => &["HyperbolicFunction"],
        Sech | Csch => &["ReciprocalHyperbolicFunction", "HyperbolicFunction"],
        Asinh | Acosh | Atanh | Acoth | Asech | Acsch => &["InverseHyperbolicFunction"],
        Exp => &["ExpBase"],
        MellinTransform | InverseMellinTransform | LaplaceTransform | InverseLaplaceTransform => {
            &["IntegralTransform"]
        }
        FourierTransform | InverseFourierTransform => {
            &["FourierTypeTransform", "IntegralTransform"]
        }
        SineTransform | InverseSineTransform | CosineTransform | InverseCosineTransform => {
            &["SineCosineTypeTransform", "IntegralTransform"]
        }
        HankelTransform | InverseHankelTransform => &["HankelTypeTransform", "IntegralTransform"],
        Floor | Ceiling => &["RoundFunction"],
        Factorial | Factorial2 | Binomial | RisingFactorial | FallingFactorial => {
            &["CombinatorialFunction"]
        }
        Jacobi | Gegenbauer | ChebyshevT | ChebyshevU | Legendre | Hermite | HermiteProb
        | Laguerre | AssocLaguerre => &["OrthogonalPolynomial"],
        Min | Max => {
            return vec![
                f.name(),
                "MinMaxBase",
                "Expr",
                "LatticeOp",
                "AssocOp",
                "Application",
                "Basic",
            ];
        }
        _ => &[],
    };
    chain(&chain(&[f.name()], mid), FUNCTION)
}

fn compound(k: Compound) -> Vec<&'static str> {
    use Compound::*;
    let name = k.name();
    match k {
        // An extension class's own MRO.
        Ext(h) if let Some(m) = bela_core::ext::family(h.family).mro(h) => m,
        Tuple => vec!["Tuple", "Basic"],
        TupleArg => vec!["TupleArg", "Tuple", "Basic"],
        ExprCondPair => vec!["ExprCondPair", "Tuple", "Basic"],
        Derivative | Subs | Order | Limit | AccumBounds => vec![name, "Expr", "Basic"],
        Equality | Unequality => vec![name, "Relational", "Boolean", "Basic"],
        StrictLessThan | LessThan => vec![
            name,
            "_Less",
            "_Inequality",
            "Relational",
            "Boolean",
            "Basic",
        ],
        StrictGreaterThan | GreaterThan => vec![
            name,
            "_Greater",
            "_Inequality",
            "Relational",
            "Boolean",
            "Basic",
        ],
        And | Or => chain(&[name, "LatticeOp", "AssocOp"], BOOLEAN_FUNCTION),
        Not | Xor | Implies | Equivalent | Nand | Nor | Xnor | ITE => {
            chain(&[name], BOOLEAN_FUNCTION)
        }
        Reals => vec!["Reals", "Interval", "Set", "Basic"],
        Naturals0 => vec!["Naturals0", "Naturals", "Set", "Basic"],
        Complexes => vec![
            "Complexes",
            "CartesianComplexRegion",
            "ComplexRegion",
            "Set",
            "Basic",
        ],
        Union | Intersection => vec![name, "Set", "LatticeOp", "AssocOp", "Basic"],
        Contains => vec!["Contains", "Boolean", "Basic"],
        Sum => vec![
            "Sum",
            "AddWithLimits",
            "ExprWithIntLimits",
            "ExprWithLimits",
            "Expr",
            "Basic",
        ],
        Product => vec![
            "Product",
            "ExprWithIntLimits",
            "ExprWithLimits",
            "Expr",
            "Basic",
        ],
        Integral => vec![
            "Integral",
            "AddWithLimits",
            "ExprWithLimits",
            "Expr",
            "Basic",
        ],
        NonElementaryIntegral => vec![
            "NonElementaryIntegral",
            "Integral",
            "AddWithLimits",
            "ExprWithLimits",
            "Expr",
            "Basic",
        ],
        _ if let Some(c) = MatClass::of(k) => matrix(c),
        _ if let Some(c) = bela_codegen::CodegenClass::of(k) => c.mro().to_vec(),
        _ if let Some(c) = bela_stats::StatsClass::of(k) => stats(c),
        _ if k.is_set() => vec![name, "Set", "Basic"],
        _ if k.is_boolean() => vec![name, "Boolean", "Basic"],
        _ => vec![name, "Basic"],
    }
}

/// The random symbols' classes (the others are `[name, "Basic"]` here).
fn stats(c: bela_stats::StatsClass) -> Vec<&'static str> {
    use bela_stats::StatsClass as S;
    match c {
        S::RandomSymbol => vec!["RandomSymbol", "Expr", "Basic"],
        S::RandomMatrixSymbol => chain(
            &["RandomMatrixSymbol", "RandomSymbol", "MatrixSymbol"],
            MATRIX_EXPR,
        ),
        S::RandomIndexedSymbol | S::JointRandomSymbol => {
            vec![c.name(), "RandomSymbol", "Expr", "Basic"]
        }
        _ => vec![c.name(), "Basic"],
    }
}

fn matrix(c: MatClass) -> Vec<&'static str> {
    use MatClass::*;
    let head: &[&str] = match c {
        ImmutableDenseMatrix => &[
            "ImmutableDenseMatrix",
            "DenseMatrix",
            "ImmutableRepMatrix",
            "RepMatrix",
            "MatrixBase",
        ],
        ImmutableSparseMatrix => &[
            "ImmutableSparseMatrix",
            "SparseRepMatrix",
            "ImmutableRepMatrix",
            "RepMatrix",
            "MatrixBase",
        ],
        MatMul => {
            return vec!["MatMul", "MatrixExpr", "Mul", "Expr", "AssocOp", "Basic"];
        }
        MatAdd => {
            return vec!["MatAdd", "MatrixExpr", "Add", "Expr", "AssocOp", "Basic"];
        }
        Inverse => &["Inverse", "MatPow"],
        GenericIdentity => &["GenericIdentity", "Identity"],
        GenericZeroMatrix => &["GenericZeroMatrix", "ZeroMatrix"],
        BlockDiagMatrix => &["BlockDiagMatrix", "BlockMatrix"],
        MatrixSolve => &["MatrixSolve", "Token", "CodegenAST"],
        c if c.is_scalar() => return vec![c.name(), "Expr", "Basic"],
        c => return chain(&[c.name()], MATRIX_EXPR),
    };
    chain(head, MATRIX_EXPR)
}

/// Canonical class metadata for a mathematical matrix value.
pub fn mro_of_matrix(class: MatClass) -> Vec<&'static str> {
    matrix(class)
}

/// The MRO class names of an application of `f`.
pub fn mro_of_func(f: Func) -> Vec<&'static str> {
    func(f)
}
