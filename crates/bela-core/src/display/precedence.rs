//! Precedence: when a printer parenthesizes a subexpression.
//!
//! The values and the class tables are SymPy's (`sympy.printing.precedence`),
//! so that printers and user code comparing against `PRECEDENCE["Mul"]`
//! agree with SymPy. [`precedence`] answers for a native expression;
//! the bindings answer for Python objects by looking their classes' names
//! up in [`by_class`] and [`traditional`].

use crate::build::num::Coeff;
use crate::expr::{Compound, Expr, Func, Node, Special};
use crate::number::Number;

pub const LAMBDA: u32 = 1;
pub const XOR: u32 = 10;
pub const OR: u32 = 20;
pub const AND: u32 = 30;
pub const RELATIONAL: u32 = 35;
pub const BITWISE_OR: u32 = 36;
pub const BITWISE_XOR: u32 = 37;
pub const BITWISE_AND: u32 = 38;
pub const ADD: u32 = 40;
pub const MUL: u32 = 50;
pub const POW: u32 = 60;
pub const FUNC: u32 = 70;
pub const NOT: u32 = 100;
pub const ATOM: u32 = 1000;

/// SymPy's `PRECEDENCE`: the precedence of each kind of operator.
pub const PRECEDENCE: &[(&str, u32)] = &[
    ("Lambda", LAMBDA),
    ("Xor", XOR),
    ("Or", OR),
    ("And", AND),
    ("Relational", RELATIONAL),
    ("Add", ADD),
    ("Mul", MUL),
    ("Pow", POW),
    ("Func", FUNC),
    ("Not", NOT),
    ("Atom", ATOM),
    ("BitwiseOr", BITWISE_OR),
    ("BitwiseXor", BITWISE_XOR),
    ("BitwiseAnd", BITWISE_AND),
];

/// SymPy's `PRECEDENCE_VALUES`: the precedence of instances of a class (or
/// of its subclasses) by class name, for the str printer.
pub const PRECEDENCE_VALUES: &[(&str, u32)] = &[
    ("Equivalent", XOR),
    ("Xor", XOR),
    ("Implies", XOR),
    ("Or", OR),
    ("And", AND),
    ("Add", ADD),
    ("Pow", POW),
    ("Relational", RELATIONAL),
    ("Sub", ADD),
    ("Not", NOT),
    ("Function", FUNC),
    ("NegativeInfinity", ADD),
    ("MatAdd", ADD),
    ("MatPow", POW),
    ("MatrixSolve", MUL),
    ("Mod", MUL),
    ("TensAdd", ADD),
    ("TensMul", MUL),
    ("HadamardProduct", MUL),
    ("HadamardPower", POW),
    ("KroneckerProduct", MUL),
    ("Equality", MUL),
    ("Unequality", MUL),
];

/// The classes whose precedence depends on the instance (SymPy's
/// `PRECEDENCE_FUNCTIONS`), in the order SymPy lists them.
pub const PRECEDENCE_FUNCTIONS: &[&str] = &[
    "Integer",
    "Mul",
    "Rational",
    "Float",
    "PolyElement",
    "FracElement",
    "UnevaluatedExpr",
];

/// The entries `PRECEDENCE_TRADITIONAL` adds to [`PRECEDENCE`]: the
/// precedence of a class in traditional notation (the LaTeX and pretty
/// printers).
pub const TRADITIONAL_EXTRA: &[(&str, u32)] = &[
    ("Integral", MUL),
    ("Sum", MUL),
    ("Product", MUL),
    ("Limit", MUL),
    ("Derivative", MUL),
    ("TensorProduct", MUL),
    ("Transpose", POW),
    ("Adjoint", POW),
    ("Dot", MUL - 1),
    ("Cross", MUL - 1),
    ("Gradient", MUL - 1),
    ("Divergence", MUL - 1),
    ("Curl", MUL - 1),
    ("Laplacian", MUL - 1),
    ("Union", XOR),
    ("Intersection", XOR),
    ("Complement", XOR),
    ("SymmetricDifference", XOR),
    ("ProductSet", XOR),
    ("DotProduct", MUL - 1),
];

fn lookup(table: &[(&str, u32)], name: &str) -> Option<u32> {
    table.iter().find(|(n, _)| *n == name).map(|&(_, v)| v)
}

/// `PRECEDENCE[name]`.
pub fn named(name: &str) -> Option<u32> {
    lookup(PRECEDENCE, name)
}

/// `PRECEDENCE_VALUES[name]`: the fixed precedence of a class.
pub fn by_class(name: &str) -> Option<u32> {
    lookup(PRECEDENCE_VALUES, name)
}

/// `PRECEDENCE_TRADITIONAL[name]`: [`PRECEDENCE`] (whose keys may also be
/// class names, as `Lambda`) and [`TRADITIONAL_EXTRA`].
pub fn traditional(name: &str) -> Option<u32> {
    lookup(TRADITIONAL_EXTRA, name).or_else(|| named(name))
}

/// The precedence of a number by its sign: `negative` below `positive`
/// (`precedence_Integer`, `precedence_Rational` and `precedence_Float`).
fn signed(negative: bool, positive: u32) -> u32 {
    if negative { ADD } else { positive }
}

/// `precedence(e)` for a native expression.
pub fn precedence(e: &Expr) -> u32 {
    match e.node() {
        Node::Number(Number::Integer(i)) => signed(i.is_negative(), ATOM),
        Node::Number(Number::Rational(r)) => signed(r.numer().is_negative(), MUL),
        Node::Number(Number::Float(f)) => signed(f.is_negative(), ATOM),
        Node::Special(Special::NegativeInfinity) => ADD,
        Node::Special(_) | Node::Symbol(_) | Node::Str(_) => ATOM,
        Node::Add(_) => ADD,
        Node::Pow(_) => POW,
        Node::Func(Func::Mod, _) => MUL,
        // `MinMaxBase` is no `Function`: PRECEDENCE["Atom"].
        Node::Func(Func::Min | Func::Max, _) => ATOM,
        Node::Func(..) => FUNC,
        // A Function subclass's `precedence` attribute, else
        // PRECEDENCE["Func"].
        Node::Apply(h, _) => h.def().and_then(|d| d.precedence()).unwrap_or(FUNC),
        // The class's `precedence` attribute, else PRECEDENCE["Atom"].
        Node::Opaque(c, _) => c
            .spec()
            .precedence
            .unwrap_or_else(|| match c.def().assoc_is_mul() {
                Some(true) => MUL,
                Some(false) => ADD,
                None => ATOM,
            }),
        Node::Compound(k, _) => match k {
            Compound::Equality | Compound::Unequality => MUL,
            Compound::StrictLessThan
            | Compound::LessThan
            | Compound::StrictGreaterThan
            | Compound::GreaterThan => RELATIONAL,
            Compound::And => AND,
            Compound::Or => OR,
            Compound::Not => NOT,
            Compound::Xor | Compound::Implies | Compound::Equivalent => XOR,
            // `precedence_UnevaluatedExpr`: its argument's less a half, so
            // it is parenthesized wherever its argument would be, even
            // where the comparison is strict (an integer below suffices,
            // the precedences compared being whole).
            Compound::UnevaluatedExpr => precedence(&e.args()[0]).saturating_sub(1),
            // An extension class's printer rules.
            Compound::Ext(h)
                if let Some(p) =
                    crate::display::rules::family(h.family).and_then(|r| r.precedence(e)) =>
            {
                p
            }
            Compound::VectorAdd | Compound::DyadicAdd => ADD,
            // `precedence_Mul`, by the sign of the coefficient.
            Compound::VectorMul | Compound::DyadicMul => signed(
                e.args()[0].as_number().is_some_and(Number::is_negative),
                MUL,
            ),
            _ => ATOM,
        },
        Node::Mul(a) => {
            // Held factors keep the product at multiplication precedence,
            // even with a leading minus sign (#29400). Preserve the same
            // existing rule for custom low-precedence Function factors.
            let low = |x: &Expr| {
                matches!(x.node(), Node::Compound(Compound::UnevaluatedExpr, _))
                    || matches!(x.node(), Node::Apply(h, _)
                        if h.def().and_then(|d| d.precedence()).is_some_and(|p| p < MUL))
            };
            if e.context().could_extract_minus_sign(e) && !a.iter().any(low) {
                ADD
            } else {
                MUL
            }
        }
    }
}

/// `precedence_traditional(e)` for a native expression: by class name in
/// `PRECEDENCE_TRADITIONAL`, else [`precedence`].
pub fn precedence_traditional(e: &Expr) -> u32 {
    if let Node::Compound(Compound::UnevaluatedExpr, a) = e.node() {
        return precedence_traditional(&a[0]);
    }
    traditional(crate::order::class_name(e)).unwrap_or_else(|| precedence(e))
}

/// Whether `e` is an instance of a `Number` class (not a number symbol).
pub fn is_number_class(e: &Expr) -> bool {
    Coeff::of(e).is_some_and(|c| c.is_number_class())
}
