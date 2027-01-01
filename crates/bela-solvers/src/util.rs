//! Small structural helpers shared by the solvers.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::error::Result;
use crate::expr::{Compound, Context, Expr, Func, Node, Special};
use crate::hash::ExprMap;
use crate::traverse::{any_post_order, post_order};

/// `e.has(x)`.
pub fn has(e: &Expr, x: &Expr) -> bool {
    // Atomic queries dominate polynomial/solver dispatch. No traversal storage
    // is needed for a root match or an atom that cannot contain the target.
    e == x || (!e.args().is_empty() && any_post_order(std::slice::from_ref(e), |n| n == x))
}

/// The `Dummy`s in `es`.
fn dummies(es: &[Expr]) -> crate::hash::ExprSet {
    post_order(es)
        .into_iter()
        .filter(|n| matches!(n.node(), Node::Symbol(s) if s.dummy_index().is_some()))
        .collect()
}

/// Whether `out` has a `Dummy` that `key` doesn't: an answer a memo must
/// not keep, since SymPy makes a new `Dummy` on each call.
#[doc(hidden)]
pub fn has_new_dummies(key: &Expr, out: &[Expr]) -> bool {
    let out = dummies(out);
    !out.is_empty() && !out.is_subset(&dummies(std::slice::from_ref(key)))
}

pub use crate::traverse::{atoms_where, has_where};

/// Whether a division by 0, or what became of it, is in `e`.
pub(crate) fn not_finite(e: &Expr) -> bool {
    has_where(e, |n| {
        matches!(
            n.node(),
            Node::Special(Special::ComplexInfinity | Special::NaN)
        )
    })
}

/// `e` with 0 for the sums of numbers in it that are zero in another form, such
/// as `log(6) - log(2) - log(3)`: nothing may be divided by one, and it is no
/// factor to drop.
pub(crate) fn without_hidden_zeros(c: &Context, e: &Expr) -> Result<Expr> {
    let mut zeros = ExprMap::default();
    let mut pending = vec![e];
    while let Some(part) = pending.pop() {
        if !matches!(part.node(), Node::Add(_)) || !crate::assume::is_number(part) {
            pending.extend(part.args());
        } else if !zeros.contains_key(part) && !crate::traverse::has_float(part) {
            if c.vanishes(part)? == Some(true) {
                zeros.insert(part.clone(), c.zero());
            } else {
                pending.extend(part.args());
            }
        }
    }
    Ok(if zeros.is_empty() {
        e.clone()
    } else {
        c.xreplace_one(e, &zeros)
    })
}

pub(crate) fn is_kind(e: &Expr, k: Compound) -> bool {
    matches!(e.node(), Node::Compound(c, _) if c.without_claim() == k)
}

pub(crate) fn is_func(e: &Expr, f: Func) -> bool {
    matches!(e.node(), Node::Func(g, _) if *g == f)
}

pub fn is_symbol(e: &Expr) -> bool {
    matches!(e.node(), Node::Symbol(_))
}

pub fn is_add(e: &Expr) -> bool {
    matches!(e.node(), Node::Add(_))
}

pub fn is_mul(e: &Expr) -> bool {
    matches!(e.node(), Node::Mul(_))
}

pub(crate) fn is_special(e: &Expr, s: Special) -> bool {
    matches!(e.node(), Node::Special(t) if *t == s)
}

/// `isinstance(f, exp) or (f.is_Pow and f.base == S.Exp1)`: the exponent.
pub(crate) fn exp_arg(e: &Expr) -> Option<Expr> {
    match e.node() {
        Node::Func(Func::Exp, a) => Some(a[0].clone()),
        Node::Pow([b, x]) if is_special(b, Special::E) => Some(x.clone()),
        _ => None,
    }
}

/// SymPy's `TrigonometricFunction` classes.
pub(crate) fn is_trig_func(f: Func) -> bool {
    matches!(
        f,
        Func::Sin | Func::Cos | Func::Tan | Func::Cot | Func::Sec | Func::Csc
    )
}

/// SymPy's `HyperbolicFunction` classes.
pub(crate) fn is_hyp_func(f: Func) -> bool {
    matches!(
        f,
        Func::Sinh | Func::Cosh | Func::Tanh | Func::Coth | Func::Sech | Func::Csch
    )
}

/// Whether `e` is a trigonometric or hyperbolic function application.
pub(crate) fn is_trig_or_hyp(e: &Expr) -> bool {
    matches!(e.node(), Node::Func(f, _) if is_trig_func(*f) || is_hyp_func(*f))
}

/// `f.inverse()` for the functions that have one.
pub(crate) fn func_inverse(f: Func) -> Option<Func> {
    use Func as F;
    Some(match f {
        F::Exp => F::Log,
        F::ExpPolar => F::Log,
        F::Log => F::Exp,
        F::Tan => F::Atan,
        F::Cot => F::Acot,
        F::Asin => F::Sin,
        F::Acos => F::Cos,
        F::Atan => F::Tan,
        F::Acot => F::Cot,
        F::Asec => F::Sec,
        F::Acsc => F::Csc,
        F::Sinh => F::Asinh,
        F::Tanh => F::Atanh,
        F::Coth => F::Acoth,
        F::Asinh => F::Sinh,
        F::Acosh => F::Cosh,
        F::Atanh => F::Tanh,
        F::Acoth => F::Coth,
        F::Asech => F::Sech,
        F::Acsch => F::Csch,
        F::Conjugate => F::Conjugate,
        F::Erf => F::Erfinv,
        F::Erfinv => F::Erf,
        F::Erfc => F::Erfcinv,
        F::Erfcinv => F::Erfc,
        _ => return None,
    })
}

/// `Add.make_args(f)` then `Mul.make_args` of each term (`_term_factors`).
pub(crate) fn term_factors(c: &crate::Context, f: &Expr) -> Vec<Expr> {
    let mut out = vec![];
    for t in c.make_add_args(f) {
        out.extend(c.make_mul_args(&t));
    }
    out
}
