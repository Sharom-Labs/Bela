//! Which of two answers to give: the one by rules or the one by the other
//! methods.
#[allow(unused_imports)]
use crate::prelude::*;

use super::special_cases;
use crate::error::Result;
use crate::expr::{Context, Expr, Func, Node};

/// An answer up to this size is given without comparing, and beyond it one up
/// to so many times the size of the integrand.
const SHORT: usize = 60;
const GROWTH: usize = 8;
/// Sizes from here on are not told apart.
const MEASURED: usize = 100_000;
/// The work the other methods may do while the rules already have an answer.
const OTHER_WORK: u64 = 1_000_000;
/// The same when that answer may be missing a special case. The one with all
/// cases for `1/(x**(3/2)*(a + b*x)**3)` takes 4,018,000.
const OTHER_WORK_FOR_CASES: u64 = 4_050_000;
/// The work for the check of their answer, and for the comparison.
const CHECK: u64 = 1_000_000;

/// The number of nodes of `e` as printed, counted up to `MEASURED`.
pub(crate) fn size(e: &Expr) -> usize {
    let mut stack = vec![e];
    let mut count = 0;
    while let Some(e) = stack.pop() {
        count += 1;
        if count >= MEASURED {
            break;
        }
        stack.extend(e.args());
    }
    count
}

/// Functions other than elementary ones that `f` does not have itself.
fn new_functions(f: &Expr, e: &Expr) -> bool {
    let functions = |e: &Expr| -> Vec<Func> {
        crate::traverse::post_order(std::slice::from_ref(e))
            .iter()
            .filter_map(|n| match n.node() {
                Node::Func(g, _) if !super::elementary(*g) && *g != Func::Piecewise => Some(*g),
                _ => None,
            })
            .collect()
    };
    let known = functions(f);
    functions(e).iter().any(|g| !known.contains(g)) || has_root_sum(e) && !has_root_sum(f)
}

/// Whether `e` has a sum over the roots of a polynomial, which a formula in
/// elementary functions is better than.
fn has_root_sum(e: &Expr) -> bool {
    super::super::has_node(e, |n| {
        matches!(n.node(), Node::Compound(crate::expr::Compound::RootSum, _))
    })
}

/// Whether `e` has the imaginary unit and `f` doesn't: an antiderivative of a
/// real function through complex exponentials.
fn new_imaginary_unit(f: &Expr, e: &Expr) -> bool {
    let has = |e: &Expr| {
        super::super::has_node(e, |n| {
            matches!(n.node(), Node::Special(crate::expr::Special::ImaginaryUnit))
        })
    };
    has(e) && !has(f)
}

/// Whether `e` can be given without asking the other methods.
pub(super) fn plainly_good(c: &Context, f: &Expr, x: &Expr, e: &Expr) -> bool {
    !new_functions(f, e)
        && !new_imaginary_unit(f, e)
        && !super::trigonometric::mixed_denominator(e, x)
        && size(e) <= SHORT.max(GROWTH * size(f))
        && !super::verify::leaves_the_reals(c, f, x, e)
}

/// The better one of the verified answer `rules` and what `others` returns.
/// `open` says that `rules` may be missing a special case.
pub(super) fn choose(
    c: &Context,
    f: &Expr,
    x: &Expr,
    rules: Expr,
    open: bool,
    others: impl FnOnce() -> Result<Expr>,
) -> Result<Expr> {
    let other = super::within(
        if open {
            OTHER_WORK_FOR_CASES
        } else {
            OTHER_WORK
        },
        others,
    );
    let other = match other {
        Some(Ok(e)) if !super::super::has_integral(&e) => e,
        // The user stopped it, or the integrand is nested too deeply.
        Some(Err(e @ crate::error::Error::Foreign(_))) => return Err(e),
        Some(Err(e)) if crate::recursion::is_recursion_error(&e) => return Err(e),
        _ => {
            let _ = crate::build::take_pending_error();
            return Ok(rules);
        }
    };
    // Neither the check nor the comparison may take longer than the answers.
    let right = super::within(CHECK, || right(c, f, x, &other));
    if right != Some(true) {
        return Ok(rules);
    }
    let better = super::within(CHECK, || other_is_better(c, f, x, &rules, &other));
    Ok(if better.unwrap_or(true) { other } else { rules })
}

/// Whether the answer `other` of the other methods is better in some respect.
/// One is enough: it is the answer without the rules, and theirs is given only
/// where nothing gets worse.
fn other_is_better(c: &Context, f: &Expr, x: &Expr, rules: &Expr, other: &Expr) -> bool {
    let (rules_new, other_new) = (new_functions(f, rules), new_functions(f, other));
    if rules_new && !other_new || new_imaginary_unit(f, rules) && !new_imaginary_unit(f, other) {
        return true;
    }
    let plain = polar_free(c, other);
    let more_cases = special_cases::covers_more(c, f, x, rules, &plain);
    if (rules_new || !other_new) && !more_cases && size(other) < size(rules) {
        return true;
    }
    let more_often_real = if new_imaginary_unit(f, other) && !new_imaginary_unit(f, rules) {
        // Its imaginary parts only cancel.
        false
    } else if has_root_sum(other) && !has_root_sum(rules) {
        // The roots come in conjugate pairs. Their logarithms take long to
        // evaluate one by one.
        !more_cases && super::verify::leaves_the_reals(c, f, x, rules)
    } else {
        // Where each is real at points where the other isn't, a case decides.
        let (only_other, only_rules) = super::verify::only_one_real(c, f, x, &plain, rules);
        only_other > only_rules && !(more_cases && only_rules > 0)
    };
    more_often_real || special_cases::covers_more(c, f, x, &plain, rules)
}

/// `e` with its polar numbers as ordinary ones, which is the value of a
/// `hyper` or `meijerg` on the principal sheet.
pub(crate) fn polar_free(c: &Context, e: &Expr) -> Expr {
    let mut plain: crate::hash::ExprMap<Expr> = Default::default();
    for n in crate::traverse::post_order(std::slice::from_ref(e)) {
        if let Node::Func(Func::ExpPolar, a) = n.node()
            && let Ok(value) = c.func(Func::Exp, a)
        {
            plain.insert(n, value);
        }
    }
    if plain.is_empty() {
        return e.clone();
    }
    crate::subs::xreplace(std::slice::from_ref(e), &plain)
        .ok()
        .and_then(|mut e| e.pop())
        .unwrap_or_else(|| e.clone())
}

/// Whether an answer of the other methods passes the check the rules' answers
/// pass; a `Piecewise` is checked by its generic piece.
pub(crate) fn right(c: &Context, f: &Expr, x: &Expr, e: &Expr) -> bool {
    super::verify::antiderivative(c, f, x, &polar_free(c, e))
}
