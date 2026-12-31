//! Integrands with a root inside of another one, such as
//! `(c + d*sqrt(a + b*x**2))**p` or `sqrt(x**2 + sqrt(x**4 + 1))/x**3`.
//!
//! A change of the variable makes the innermost root rational: a power of the
//! variable, the root of a linear function or of a quotient of two, or one of
//! Euler's three substitutions for the square root of a quadratic polynomial.
//! Then the other roots have rational functions under them, and lose the factors
//! that are squares. That goes on until no root is inside of another one. The
//! rules integrate what is left, and the variables are put back.
mod product;
mod steps;
#[cfg(test)]
mod tests;

use bela_core::traverse::post_order;
use bela_core::{Context, Expr, Node};
use bela_integrals::prelude::*;
use bela_integrals::rule_based::{self, RuleAnswer};
use bela_integrals::{RatintFlags, is_integral};

use product::{Product, Products};
use steps::{Roots, Step};

/// How often the variable is changed one after another, and in total.
const DEPTH: usize = 5;
const STEPS: usize = 12;
/// How many integrals the rules are given.
const INTEGRALS: usize = 5;

/// The search for one integrand.
struct Search<'a> {
    c: &'a Context,
    steps: usize,
    integrals: usize,
}

/// An antiderivative and what it must be multiplied by, a function whose
/// derivative is zero.
struct Found {
    answer: RuleAnswer,
    turn: Expr,
}

impl Found {
    fn replaced(self, c: &Context, old: &Expr, new: &Expr) -> Self {
        let put = |e: &Expr| c.xreplace1(e, old, new);
        Self {
            turn: put(&self.turn),
            answer: RuleAnswer {
                primitive: put(&self.answer.primitive),
                nonzero: self.answer.nonzero.iter().map(put).collect(),
            },
        }
    }
}

impl Search<'_> {
    /// The integral of `integrand` over `t`, if `accepted` takes it.
    fn integral(
        &mut self,
        t: &Expr,
        integrand: &Product,
        depth: usize,
        accepted: &mut dyn FnMut(Found) -> Option<RuleAnswer>,
    ) -> Option<RuleAnswer> {
        let c = self.c;
        let products = Products { c, t };
        let e = products.expression(integrand);
        let roots = Roots::of(&e, t)?;
        if !roots.nested && depth < DEPTH && self.integrals > 0 {
            self.integrals -= 1;
            if let Some(answer) = integrated(c, &e, t) {
                let turn = products.turns(integrand);
                if let Some(answer) = accepted(Found { answer, turn }) {
                    return Some(answer);
                }
            }
        }
        if depth == 0 || bela_par::work::stop() {
            return None;
        }
        // The rules have seen the integrand itself and know its roots.
        let any = roots.nested || depth < DEPTH;
        for step in steps::steps(&products, integrand, any.then_some(&roots)) {
            self.steps = self.steps.checked_sub(1)?;
            let Step {
                s,
                integrand,
                back,
                root,
            } = step;
            // The turns are functions of `t` already.
            let turn = products.turns(&integrand);
            let integrand = Product {
                turns: vec![],
                ..integrand
            };
            let found = self.integral(&s, &integrand, depth - 1, &mut |found| {
                let mut found = found.replaced(c, &s, &back);
                found.turn = c.mul_(vec![found.turn, turn.clone()]);
                if let Some((symbol, value)) = &root {
                    found = found.replaced(c, symbol, value);
                }
                accepted(found)
            });
            if found.is_some() {
                return found;
            }
        }
        None
    }
}

/// The number of nodes.
fn size(e: &Expr) -> usize {
    post_order(std::slice::from_ref(e)).len()
}

/// `e` times the `turn`, whose powers often cancel some in each term of `e`.
fn turned(c: &Context, e: &Expr, turn: &Expr) -> Expr {
    let whole = c.mul_(vec![e.clone(), turn.clone()]);
    let split = |e: &Expr| match e.node() {
        Node::Mul(factors) => factors.to_vec(),
        _ => vec![e.clone()],
    };
    let mut outside = split(e);
    let Some(at) = outside
        .iter()
        .position(|e| matches!(e.node(), Node::Add(_)))
    else {
        return whole;
    };
    let sum = outside.remove(at);
    let base = |e: &Expr| match e.node() {
        Node::Pow([base, _]) => base.clone(),
        _ => e.clone(),
    };
    let inside: Vec<Expr> = sum
        .args()
        .iter()
        .flat_map(split)
        .map(|e| base(&e))
        .collect();
    let (into, rest): (Vec<_>, Vec<_>) = split(turn)
        .into_iter()
        .partition(|p| inside.contains(&base(p)));
    let terms = sum.args().iter().map(|term| {
        let mut factors = into.clone();
        factors.push(term.clone());
        c.mul_(factors)
    });
    outside.push(c.add_(terms.collect()));
    outside.extend(rest);
    let other = c.mul_(outside);
    if size(&other) < size(&whole) {
        other
    } else {
        whole
    }
}

/// The integral of a rational function, with a sum over the roots of the
/// denominator if need be.
fn rational(c: &Context, f: &Expr, t: &Expr) -> Option<RuleAnswer> {
    if product::has_root(f, t) {
        return None;
    }
    let found = c.ratint(f, t, &RatintFlags::default()).ok()?;
    let nodes = post_order(std::slice::from_ref(&found));
    (!nodes.iter().any(is_integral)).then(|| RuleAnswer {
        primitive: found,
        nonzero: vec![],
    })
}

/// The largest total degree of the irreducible denominators beyond quadratic ones,
/// for a rational function with numbers for coefficients. Under a root there are
/// twice as many roots of them, and parameters make the coefficients long.
const DEGREE: usize = 16;

/// Whether the integral of `f` would be a sum over the roots of large
/// polynomials, which takes many seconds to find and to check.
fn has_large_denominator(c: &Context, f: &Expr, t: &Expr) -> bool {
    let products = Products { c, t };
    let mut most = DEGREE;
    let mut single = DEGREE / 2;
    if product::has_root(f, t) {
        (most, single) = (most / 2, single / 2);
    }
    if c.free_symbols(f).iter().any(|s| s != t) {
        most /= 2;
    }
    let mut total = 0;
    for n in post_order(std::slice::from_ref(f)) {
        if let Node::Pow([base, power]) = n.node()
            && let Some(times) = product::integer(power).filter(|n| *n < 0)
            && let Some(p) = products.coefficients(base)
        {
            let degree = p.len() - 1;
            if degree > single {
                return true;
            }
            if degree > 2 {
                total += degree * times.unsigned_abs() as usize;
            }
        }
    }
    total > most
}

/// The integral of `f` without nested roots by the rules, or by a substitution
/// if there is one root; unchecked.
fn integrated(c: &Context, f: &Expr, t: &Expr) -> Option<RuleAnswer> {
    let (constant, f) = c.as_independent_sym(f, t);
    if has_large_denominator(c, &f, t) {
        return None;
    }
    let mut found = rule_based::unchecked(c, &f, t)
        .or_else(|| crate::by_one_root(c, &f, t))
        .or_else(|| rational(c, &f, t))?;
    found.primitive = c.mul_(vec![constant, found.primitive]);
    Some(found)
}

/// The antiderivative of `f` with nested roots. It has passed the check.
pub(crate) fn antiderivative(c: &Context, f: &Expr, x: &Expr) -> Option<RuleAnswer> {
    if !product::has_root(f, x) {
        return None;
    }
    let products = Products { c, t: x };
    let integrand = products.of(f, false)?;
    let mut search = Search {
        c,
        steps: STEPS,
        integrals: INTEGRALS,
    };
    search.integral(x, &integrand, DEPTH, &mut |Found { answer, turn }| {
        let whole = turned(c, &answer.primitive, &turn);
        let mut forms = vec![answer.primitive];
        if whole != forms[0] {
            forms.push(whole);
        }
        let primitive = forms
            .into_iter()
            .find(|e| rule_based::is_antiderivative(c, f, x, e))?;
        Some(RuleAnswer {
            primitive,
            nonzero: answer.nonzero,
        })
    })
}
