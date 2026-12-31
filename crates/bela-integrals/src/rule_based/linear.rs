//! Linear arguments in the one form that the rules match.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::expr::{Context, Expr, Node};
use crate::has;
use crate::hash::ExprMap;

/// An integrand with its linear arguments collected.
pub(super) struct Collected {
    pub form: Expr,
    /// What to replace in an answer to have the arguments as they were.
    pub back: ExprMap<Expr>,
}

/// `f` with `a + b*x` for every argument of a function that is linear in `x` but
/// written in another way, as `(2*x - 3)*(p - 5)` is. The rules match `a + b*x`
/// only, and expand anything else into polynomials whose coefficients they no
/// longer recognize.
pub(super) fn collected(c: &Context, f: &Expr, x: &Expr) -> Option<Collected> {
    let mut forms: ExprMap<Expr> = ExprMap::default();
    let mut back: ExprMap<Expr> = ExprMap::default();
    for n in crate::traverse::post_order(std::slice::from_ref(f)) {
        let Node::Func(_, args) = n.node() else {
            continue;
        };
        let [u] = &args[..] else { continue };
        if !has(u, x) || is_collected(u, x) {
            continue;
        }
        let Some([slope, rest]) = c
            .linear_coeffs(u, std::slice::from_ref(x))
            .and_then(|v| <[Expr; 2]>::try_from(v).ok())
        else {
            continue;
        };
        if slope.is_zero() {
            continue;
        }
        let form = c.add_(vec![rest, c.mul_(vec![slope, x.clone()])]);
        if form != *u && is_collected(&form, x) {
            back.insert(form.clone(), u.clone());
            forms.insert(u.clone(), form);
        }
    }
    let replaced = (!forms.is_empty()).then(|| replace(f, &forms)).flatten();
    let failed = crate::build::take_pending_error().is_some();
    replaced
        .filter(|_| !failed)
        .map(|form| Collected { form, back })
}

/// `e` with the replacements `with`.
pub(super) fn replace(e: &Expr, with: &ExprMap<Expr>) -> Option<Expr> {
    crate::subs::xreplace(std::slice::from_ref(e), with)
        .ok()
        .and_then(|mut e| e.pop())
}

/// Whether `u` is `a + b*x`, `b*x`, or `x` in one of these forms, with `a` and
/// `b` free of `x`.
fn is_collected(u: &Expr, x: &Expr) -> bool {
    let term = |t: &Expr| match t.node() {
        Node::Mul(factors) => {
            factors.iter().filter(|p| has(p, x)).count() == 1 && factors.contains(x)
        }
        _ => t == x,
    };
    match u.node() {
        Node::Add(terms) => {
            let mut with_x = terms.iter().filter(|t| has(t, x));
            with_x.next().is_some_and(term) && with_x.next().is_none()
        }
        _ => term(u),
    }
}
