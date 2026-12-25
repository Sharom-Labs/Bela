//! Forms of trigonometric and hyperbolic functions that the rules would leave
//! or meet in a clumsy way.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::expr::{Context, Expr, Func, Node};
use crate::has;
use crate::hash::ExprMap;
use crate::number::Number;

/// `f` with `tan(u)**n` for `sin(u)**n/cos(u)**n` and `cot(u)**n` for
/// `cos(u)**n/sin(u)**n` or `1/tan(u)**n`, and the same for the hyperbolic
/// functions: the rules for one function give shorter answers.
pub(super) fn quotients(c: &Context, f: &Expr, x: &Expr) -> Expr {
    let mut better: ExprMap<Expr> = ExprMap::default();
    for n in crate::traverse::post_order(std::slice::from_ref(f)) {
        let new = match n.node() {
            Node::Pow(_) => reciprocal(c, &n, x),
            Node::Mul(factors) => quotient(c, factors, x),
            _ => None,
        };
        if let Some(new) = new {
            better.insert(n, new);
        }
    }
    if better.is_empty() {
        return f.clone();
    }
    let replaced = crate::subs::xreplace(std::slice::from_ref(f), &better)
        .ok()
        .and_then(|mut e| e.pop());
    let failed = crate::build::take_pending_error().is_some();
    replaced.filter(|_| !failed).unwrap_or_else(|| f.clone())
}

/// `g(u)**n` as `(g, u, n)` for an integer `n`.
fn power<'a>(e: &'a Expr, x: &Expr) -> Option<(Func, &'a Expr, i64)> {
    let (base, n) = match e.node() {
        Node::Pow([base, n]) => match n.node() {
            Node::Number(Number::Integer(n)) => (base, n.to_i64()?),
            _ => return None,
        },
        _ => (e, 1),
    };
    match base.node() {
        Node::Func(g, u) if u.len() == 1 && has(&u[0], x) => Some((*g, &u[0], n)),
        _ => None,
    }
}

fn reciprocal(c: &Context, e: &Expr, x: &Expr) -> Option<Expr> {
    let (g, u, n) = power(e, x)?;
    let other = match g {
        Func::Tan => Func::Cot,
        Func::Cot => Func::Tan,
        Func::Tanh => Func::Coth,
        Func::Coth => Func::Tanh,
        _ => return None,
    };
    (n < 0).then(|| c.pow_(&c.func_(other, vec![u.clone()]), &c.int(-n)))
}

/// The product with one function for a quotient of two.
pub(super) fn quotient(c: &Context, factors: &[Expr], x: &Expr) -> Option<Expr> {
    for (i, sine) in factors.iter().enumerate() {
        let Some((g @ (Func::Sin | Func::Sinh), u, n)) = power(sine, x) else {
            continue;
        };
        let (cosine, tangent, cotangent) = if g == Func::Sin {
            (Func::Cos, Func::Tan, Func::Cot)
        } else {
            (Func::Cosh, Func::Tanh, Func::Coth)
        };
        let Some(j) = factors
            .iter()
            .position(|e| power(e, x) == Some((cosine, u, -n)))
        else {
            continue;
        };
        let g = if n > 0 { tangent } else { cotangent };
        let mut out = vec![c.pow_(&c.func_(g, vec![u.clone()]), &c.int(n.abs()))];
        out.extend(
            factors
                .iter()
                .enumerate()
                .filter(|(k, _)| *k != i && *k != j)
                .map(|(_, e)| e.clone()),
        );
        return Some(c.mul_(out));
    }
    None
}

/// `n*log(g(u))` for the logarithm of `1 - sin(u)**2`, `tan(u)**2 + 1`, and
/// the other sums that are the square of one function `g` or of `1/g`.
pub(super) fn logarithm_of_square(c: &Context, argument: &Expr, x: &Expr) -> Option<Expr> {
    let Node::Add(terms) = argument.node() else {
        return None;
    };
    let [a, b] = &terms[..] else {
        return None;
    };
    let (one, square) = if a.as_number().is_some() {
        (a, b)
    } else {
        (b, a)
    };
    let one = one.as_number()?.as_integer()?.to_i64()?;
    let (sign, square) = match square.node() {
        Node::Mul(t) if t.len() == 2 && t[0] == c.int(-1) => (-1, &t[1]),
        _ => (1, square),
    };
    let (g, u, 2) = power(square, x)? else {
        return None;
    };
    let (g, n) = match (one, sign, g) {
        (1, -1, Func::Sin) => (Func::Cos, 2),
        (1, -1, Func::Cos) => (Func::Sin, 2),
        (1, 1, Func::Tan) => (Func::Cos, -2),
        (1, 1, Func::Cot) => (Func::Sin, -2),
        (1, 1, Func::Sinh) => (Func::Cosh, 2),
        (-1, 1, Func::Cosh) => (Func::Sinh, 2),
        (1, -1, Func::Tanh) => (Func::Cosh, -2),
        _ => return None,
    };
    let log = c.func_(Func::Log, vec![c.func_(g, vec![u.clone()])]);
    Some(c.mul_(vec![c.int(n), log]))
}

/// Whether `e` divides by a sum with both the sine and the cosine of `x`: such
/// a quotient can be `0/0` where the antiderivative has a value. Of a
/// `Piecewise` only the generic case counts.
pub(super) fn mixed_denominator(e: &Expr, x: &Expr) -> bool {
    let e = match e.node() {
        Node::Func(Func::Piecewise, cases) => match cases.last().and_then(|c| c.args().first()) {
            Some(generic) => generic,
            None => return false,
        },
        _ => e,
    };
    super::super::has_node(e, |n| {
        let Node::Pow([base, exponent]) = n.node() else {
            return false;
        };
        let Node::Add(terms) = base.node() else {
            return false;
        };
        let with = |g: Func| {
            terms.iter().any(|t| {
                super::super::has_node(
                    t,
                    |n| matches!(n.node(), Node::Func(h, u) if *h == g && has(&u[0], x)),
                )
            })
        };
        exponent.as_number().is_some_and(|n| n.is_negative()) && with(Func::Sin) && with(Func::Cos)
    })
}
