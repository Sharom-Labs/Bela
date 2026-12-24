//! SymPy's class tests on native nodes (`is_Function`, `is_Atom`,
//! `is_Boolean`, ...), as the LaTeX printer asks them, and its bracket
//! rules (`_needs_brackets` and friends).

use crate::display::precedence::MUL;
use crate::display::precedence::precedence_traditional;
use crate::expr::{Compound, Expr, Func, Node};
use crate::number::Number;
use crate::opaque::hooks;

use crate::expr::classes::is_logic_function;
pub use crate::expr::classes::{is_atom, is_boolean, is_relational};

/// `e.is_Function`: an applied function, including `Min`/`Max`, the
/// logic functions and `Lambda`.
pub fn is_function(e: &Expr) -> bool {
    match e.node() {
        Node::Func(..) | Node::Apply(..) => true,
        Node::Compound(Compound::Lambda | Compound::IdentityFunction, _) => true,
        Node::Compound(k, _) => is_logic_function(*k),
        // A subsystem's class that is a `Function` (`Wavefunction`).
        Node::Opaque(c, _) => c.ext_flags() & bela_core::ext::opaque_flags::FUNCTION != 0,
        _ => false,
    }
}

/// `isinstance(e, AssocOp)`: sums, products and lattice operations.
pub fn is_assoc_op(e: &Expr) -> bool {
    match e.node() {
        Node::Add(_) | Node::Mul(_) => true,
        Node::Func(f, _) => matches!(f, Func::Min | Func::Max),
        Node::Compound(k, _) => matches!(
            k,
            Compound::And | Compound::Or | Compound::Union | Compound::Intersection
        ),
        Node::Opaque(c, _) => c.has(hooks::LATTICE),
        _ => false,
    }
}

/// Whether some node of `e` (itself included) satisfies `f`
/// (`e.has(Class)`).
pub fn has(e: &Expr, f: &impl Fn(&Expr) -> bool) -> bool {
    f(e) || e
        .args()
        .iter()
        .any(|a| bela_core::recursion::with_stack(|| has(a, f)))
}

/// `e.has(Mod)`.
fn has_mod(e: &Expr) -> bool {
    has(e, &|x| matches!(x.node(), Node::Func(Func::Mod, _)))
}

/// `e.has(Integral, Product, Sum)`.
fn has_limits(e: &Expr) -> bool {
    has(e, &|x| match x.node() {
        Node::Compound(k, _) => k.has_limits(),
        Node::Opaque(c, _) => c.name() == "Integral",
        _ => false,
    })
}

/// `_needs_brackets(e)`: whether `e` needs brackets around it as an
/// operand (everything but non-negative integers and atoms other than
/// rationals and -1).
pub fn needs_brackets(e: &Expr) -> bool {
    let nonneg_integer = matches!(e.as_number(), Some(Number::Integer(i)) if !i.is_negative());
    let plain_atom = is_atom(e)
        && !e
            .as_number()
            .is_some_and(|n| n.is_minus_one() && n.is_exact())
        && !matches!(
            e.as_number(),
            Some(Number::Integer(_) | Number::Rational(_))
        );
    !(nonneg_integer || plain_atom)
}

/// `_needs_function_brackets(e)`: whether a function's argument needs
/// its brackets (a clean product or power doesn't).
pub fn needs_function_brackets(e: &Expr) -> bool {
    if !needs_brackets(e) {
        return false;
    }
    match e.node() {
        Node::Mul(_) => !mul_is_clean(e),
        Node::Pow([b, _]) => needs_brackets(b),
        Node::Add(_) => true,
        _ => is_function(e),
    }
}

/// `_mul_is_clean(e)`: no factor is a function.
fn mul_is_clean(e: &Expr) -> bool {
    !e.args().iter().any(is_function)
}

/// `_needs_mul_brackets(e, first, last)`: whether `e` needs brackets as a
/// factor of a product.
pub fn needs_mul_brackets(e: &Expr, first: bool, last: bool) -> bool {
    if let Node::Compound(Compound::UnevaluatedExpr, a) = e.node()
        && matches!(a[0].node(), Node::Mul(_))
        && e.context().could_extract_minus_sign(&a[0])
    {
        return true;
    }
    if matches!(e.node(), Node::Mul(_)) {
        if !first && e.context().could_extract_minus_sign(e) {
            return true;
        }
    } else if precedence_traditional(e) < MUL || is_relational(e) {
        return true;
    }
    if matches!(e.node(), Node::Func(Func::Piecewise, _)) || has_mod(e) {
        return true;
    }
    !last && has_limits(e)
}

/// `_needs_add_brackets(e)`: whether `e` needs brackets as a term of a
/// sum.
pub fn needs_add_brackets(e: &Expr) -> bool {
    is_relational(e)
        || has_mod(e)
        || matches!(e.node(), Node::Compound(Compound::UnevaluatedExpr, a) if matches!(a[0].node(), Node::Add(_)))
        || matches!(e.node(), Node::Add(_))
        || bela_matrices::expressions::is(e, bela_matrices::MatClass::MatAdd)
}
