//! Exact fast paths for residual identities, before general simplification.

use crate::expr::{Compound, Context, Expr, Func, Node, Special};
use crate::number::Number;
use bela_polytools::prelude::PolyRationalContext as _;

const TERMS: usize = 65_536;

// Bound expansion by an overcount of the arithmetic terms. Functions and
// noninteger powers don't distribute, but their children can expand too.
fn unsafe_atom(e: &Expr) -> bool {
    matches!(
        e.node(),
        Node::Number(Number::Float(_))
            | Node::Special(
                Special::NaN
                    | Special::Infinity
                    | Special::NegativeInfinity
                    | Special::ComplexInfinity
            )
    )
}

fn affordable(e: &Expr, fuel: &mut usize, depth: usize) -> Option<usize> {
    *fuel = fuel.checked_sub(1)?;
    if depth > 128 || unsafe_atom(e) {
        return None;
    }
    let mut child = |x: &Expr| affordable(x, fuel, depth + 1);
    let n = match e.node() {
        Node::Add(a) => a
            .iter()
            .try_fold(0usize, |n, x| Some(n.saturating_add(child(x)?)))?,
        Node::Mul(a) => a
            .iter()
            .try_fold(1usize, |n, x| Some(n.saturating_mul(child(x)?)))?,
        Node::Pow([b, p]) => {
            let terms = child(b)?;
            child(p)?;
            if let Some(n) = p
                .as_number()
                .and_then(Number::as_integer)
                .and_then(|n| n.to_i64())
            {
                if terms <= 1 {
                    1
                } else {
                    // Even a reciprocal's denominator may expand. Use the
                    // number of multisets rather than n repeated products.
                    let n: usize = n.unsigned_abs().try_into().ok()?;
                    if n > 128 {
                        return None;
                    }
                    (1..=n).try_fold(1usize, |count, i| {
                        let count = count.checked_mul(terms + i - 1)? / i;
                        (count <= TERMS).then_some(count)
                    })?
                }
            } else {
                1
            }
        }
        _ => {
            for x in e.args() {
                child(x)?;
            }
            1
        }
    };
    (n <= TERMS).then_some(n)
}

fn expand_zero(c: &Context, e: &Expr) -> bool {
    e.is_zero() || (affordable(e, &mut 12_288, 0).is_some() && c.expand_(e).is_zero())
}

fn numerator(c: &Context, e: &Expr) -> Expr {
    c.as_numer_denom(&c.together_deep(e, false)).0
}

/// A zero numerator proves the residual is zero wherever defined. In the
/// piecewise case, prove both sides of one shared zero test. On the zero
/// side of a product test, at least one of its finite factors vanishes;
/// check the numerator separately under each of these substitutions.
pub(super) fn proves_zero(c: &Context, e: &Expr) -> bool {
    if e.is_zero() {
        return true;
    }
    if !crate::assume::commutes(e) {
        return false;
    }
    let mut choices = crate::hash::ExprSet::default();
    let mut pending = vec![(e, 0usize)];
    let mut fuel = 12_288usize;
    while let Some((node, depth)) = pending.pop() {
        if fuel == 0 || depth > 128 || unsafe_atom(node) {
            return false;
        }
        fuel -= 1;
        if matches!(node.node(), Node::Func(Func::Piecewise, _)) {
            choices.insert(node.clone());
            if choices.len() > 6 {
                return false;
            }
        }
        pending.extend(node.args().iter().map(|x| (x, depth + 1)));
    }
    if choices.is_empty() {
        return expand_zero(c, &numerator(c, e));
    }
    let mut test = None;
    let (mut nonzero, mut zero) = (
        crate::hash::ExprMap::default(),
        crate::hash::ExprMap::default(),
    );
    for choice in choices {
        let [first, otherwise] = choice.args() else {
            return false;
        };
        let ([a, guard], [b, unconditional]) = (first.args(), otherwise.args()) else {
            return false;
        };
        if !crate::set_node::is_true(unconditional) {
            return false;
        }
        let Node::Compound(Compound::Unequality, pair) = guard.node() else {
            return false;
        };
        let [l, r] = pair.as_ref() else {
            return false;
        };
        let target = if l.is_zero() {
            r
        } else if r.is_zero() {
            l
        } else {
            return false;
        };
        if test.as_ref().is_some_and(|t| t != target) {
            return false;
        }
        test = Some(target.clone());
        nonzero.insert(choice.clone(), a.clone());
        zero.insert(choice.clone(), b.clone());
    }
    let Some(test) = test else {
        return false;
    };
    let factors = match test.node() {
        Node::Mul(args) if args.len() <= 4 => args.as_ref(),
        _ => std::slice::from_ref(&test),
    };
    if factors
        .iter()
        .any(|f| f.is_number() || !crate::assume::commutes(f))
    {
        return false;
    }
    if !expand_zero(c, &numerator(c, &c.xreplace_one(e, &nonzero))) {
        return false;
    }
    let on_zero = c.xreplace_one(e, &zero);
    factors.iter().all(|f| {
        let mut roots: crate::hash::ExprMap<Expr> = [(f.clone(), c.zero())].into_iter().collect();
        if let Node::Pow([base, exp]) = f.node()
            && *exp == c.half()
        {
            // sqrt(base)=0 also implies base=0. Keep the radical itself
            // in the map so rebuilt fractional powers need not distribute.
            roots.insert(base.clone(), c.zero());
        }
        let specialized = c.xreplace_one(&on_zero, &roots);
        if affordable(&specialized, &mut 12_288, 0).is_some()
            && expand_zero(c, &numerator(c, &specialized))
        {
            return true;
        }
        // The ODE check is a residual identity on the expression's
        // defined domain, not an extension at poles. A common denominator
        // taken before specializing can keep cancellations visible on a
        // guard where rewriting every quotient first loses that identity.
        let num = numerator(c, &on_zero);
        affordable(&num, &mut 12_288, 0).is_some()
            && expand_zero(c, &c.xreplace_one(&c.expand_(&num), &roots))
    })
}
