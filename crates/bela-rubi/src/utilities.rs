//! Rubi's structural predicates and trig expansions that the evaluator of
//! rule conditions doesn't treat itself.
use bela_ball::{Ball, ComplexBall, Dyadic};
use bela_ball_eval::proves_complex_unequal;
use bela_core::{Context, Expr, Func, Node};

use crate::Fail;
use crate::eval::{Ev, Val, free_of, int_of, is_zero, poly_degree, rat_of, real};
use crate::{rearrangement, substitutions};
use bela_language::term::Term;

fn eng(e: bela_core::Error) -> Fail {
    Fail::Engine(e)
}

fn parts(u: &Expr, sum: bool) -> &[Expr] {
    match u.node() {
        Node::Add(terms) if sum => terms,
        Node::Mul(factors) if !sum => factors,
        _ => std::slice::from_ref(u),
    }
}

/// The exponent of `x` when `u` is literally `c*x^n`.
fn power_term(c: &Context, u: &Expr, x: &Expr) -> Option<Expr> {
    let mut exponent = None;
    for factor in parts(u, false) {
        if free_of(factor, x) {
            continue;
        }
        let n = match factor.node() {
            Node::Pow([b, n]) if b == x && free_of(n, x) => n.clone(),
            _ if factor == x => c.integer(1),
            _ => return None,
        };
        if exponent.replace(n).is_some() {
            return None;
        }
    }
    exponent
}

/// The exponents of the terms of `u` that depend on `x`, and whether there
/// are other terms; `None` unless `u` is literally a sum of `c*x^n`.
fn power_terms(c: &Context, u: &Expr, x: &Expr) -> Option<(Vec<Expr>, bool)> {
    let mut exponents = Vec::new();
    let mut constant = false;
    for term in parts(u, true) {
        if free_of(term, x) {
            constant = true;
        } else {
            exponents.push(power_term(c, term, x)?);
        }
    }
    Some((exponents, constant))
}

fn all(v: &Val, test: &mut dyn FnMut(&Expr) -> Result<bool, Fail>) -> Result<bool, Fail> {
    match v {
        Val::L(items) => {
            for item in items {
                if !all(item, test)? {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        Val::E(e) => test(e),
        Val::B(_) => Ok(false),
    }
}

/// `r = 2n - q` for the exponents of a generalized trinomial.
fn in_progression(c: &Context, exponents: &[Expr]) -> Result<bool, Fail> {
    for middle in 0..3 {
        let (a, b) = ((middle + 1) % 3, (middle + 2) % 3);
        let sum = c
            .add(vec![
                exponents[a].clone(),
                exponents[b].clone(),
                c.mul(vec![c.integer(-2), exponents[middle].clone()])
                    .map_err(eng)?,
            ])
            .map_err(eng)?;
        if is_zero(c, &sum)? {
            return Ok(true);
        }
    }
    Ok(false)
}

fn match_form(c: &Context, head: &str, u: &Expr, x: &Expr) -> Result<bool, Fail> {
    let Some((n, constant)) = power_terms(c, u, x) else {
        return Ok(false);
    };
    let degrees: Vec<Option<_>> = n.iter().map(int_of).collect();
    let has = |k: i64| degrees.iter().flatten().any(|d| *d == k.into());
    let only = |ks: &[i64]| {
        degrees.iter().all(|d| {
            d.as_ref()
                .is_some_and(|d| ks.iter().any(|k| *d == (*k).into()))
        })
    };
    Ok(match head {
        "QuadraticMatchQ" => has(2) && only(&[1, 2]),
        "CubicMatchQ" => has(3) && only(&[1, 2, 3]),
        "BinomialMatchQ" => n.len() == 1,
        "GeneralizedBinomialMatchQ" => n.len() == 2 && !constant,
        "TrinomialMatchQ" => {
            if n.len() != 2 {
                return Ok(false);
            }
            for (a, b) in [(0, 1), (1, 0)] {
                let twice = c.mul(vec![c.integer(2), n[a].clone()]).map_err(eng)?;
                if is_zero(c, &c.sub(&n[b], &twice).map_err(eng)?)? {
                    return Ok(true);
                }
            }
            false
        }
        _ => n.len() == 3 && !constant && in_progression(c, &n)?,
    })
}

fn algebraic_function(u: &Expr, x: &Expr, symbolic: bool) -> bool {
    if u == x || free_of(u, x) {
        return true;
    }
    match u.node() {
        Node::Pow([b, n]) => {
            (rat_of(n).is_some() || symbolic && free_of(n, x)) && algebraic_function(b, x, symbolic)
        }
        Node::Add(args) | Node::Mul(args) => {
            args.iter().all(|a| algebraic_function(a, x, symbolic))
        }
        _ => false,
    }
}

/// The degree, at most two, of `u` as a polynomial written out in one inert
/// function of a linear argument; `generator` is that function.
fn degree_in_function(
    u: &Expr,
    x: &Expr,
    heads: &[&str],
    generator: &mut Option<Expr>,
) -> Option<u8> {
    let mut highest = 0;
    for term in parts(u, true) {
        let mut degree = 0;
        for factor in parts(term, false) {
            if free_of(factor, x) {
                continue;
            }
            let (base, d) = match factor.node() {
                Node::Pow([b, n]) if int_of(n) == Some(2.into()) => (b, 2),
                _ => (factor, 1),
            };
            let Node::Apply(head, args) = base.node() else {
                return None;
            };
            if degree != 0
                || args.len() != 1
                || !heads.contains(&head.name())
                || poly_degree(&args[0], x) != Some(1)
                || generator.get_or_insert_with(|| base.clone()) != base
            {
                return None;
            }
            degree = d;
        }
        highest = highest.max(degree);
    }
    (highest > 0).then_some(highest)
}

/// Rubi's `KnownTrigIntegrandQ`: `(a+b f)^m` times at most a quadratic in `f`.
fn known_trig_integrand(u: &Expr, x: &Expr, heads: &[&str]) -> bool {
    if u.is_one() {
        return true;
    }
    let mut generator = None;
    if degree_in_function(u, x, heads, &mut generator).is_some() {
        return true;
    }
    let factors: Vec<&Expr> = parts(u, false).iter().collect();
    if factors.len() > 2 {
        return false;
    }
    let power = |u: &Expr, generator: &mut Option<Expr>| {
        let base = match u.node() {
            Node::Pow([b, n]) if free_of(n, x) => b,
            _ => u,
        };
        degree_in_function(base, x, heads, generator) == Some(1)
    };
    let attempt = |first: &Expr, second: Option<&Expr>| {
        let mut generator = None;
        power(first, &mut generator)
            && second.is_none_or(|v| degree_in_function(v, x, heads, &mut generator).is_some())
    };
    match factors.as_slice() {
        [one] => attempt(one, None),
        [a, b] => attempt(a, Some(b)) || attempt(b, Some(a)),
        _ => false,
    }
}

/// A sum of `coefficient * f(argument)`, with `f` one of sine, cosine,
/// hyperbolic sine, and hyperbolic cosine, or absent.
type Harmonics = Vec<(Vec<Expr>, Option<(Func, Expr)>)>;

/// The product of two functions as half a sum of two functions.
fn product_to_sum(
    c: &Context,
    (f, a): &(Func, Expr),
    (g, b): &(Func, Expr),
) -> Result<Option<[(i64, Func, Expr); 2]>, Fail> {
    use Func::{Cos, Cosh, Sin, Sinh};
    let minus = c.expand(&c.sub(a, b).map_err(eng)?).map_err(eng)?;
    let plus = c
        .expand(&c.add(vec![a.clone(), b.clone()]).map_err(eng)?)
        .map_err(eng)?;
    Ok(Some(match (f, g) {
        (Sin, Sin) => [(1, Cos, minus), (-1, Cos, plus)],
        (Cos, Cos) => [(1, Cos, minus), (1, Cos, plus)],
        (Sin, Cos) => [(1, Sin, minus), (1, Sin, plus)],
        (Cos, Sin) => [(-1, Sin, minus), (1, Sin, plus)],
        (Sinh, Sinh) => [(-1, Cosh, minus), (1, Cosh, plus)],
        (Cosh, Cosh) => [(1, Cosh, minus), (1, Cosh, plus)],
        (Sinh, Cosh) => [(1, Sinh, minus), (1, Sinh, plus)],
        (Cosh, Sinh) => [(-1, Sinh, minus), (1, Sinh, plus)],
        _ => return Ok(None),
    }))
}

const LARGEST_REDUCED_POWER: i64 = 32;

/// Products and positive integer powers of sines and cosines written as
/// sums of single functions, term by term.
pub(crate) fn trig_reduce(c: &Context, u: &Expr) -> Result<Expr, Fail> {
    let expanded = c.expand(u).map_err(eng)?;
    let half = c.rational(1, 2).map_err(eng)?;
    let mut out = Vec::new();
    for term in parts(&expanded, true) {
        let mut sum: Harmonics = vec![(vec![], None)];
        for factor in parts(term, false) {
            let (base, count) = match factor.node() {
                Node::Pow([b, n]) => (
                    b,
                    int_of(n)
                        .and_then(|n| i64::try_from(n).ok())
                        .filter(|n| (1..=LARGEST_REDUCED_POWER).contains(n)),
                ),
                _ => (factor, Some(1)),
            };
            let function = match (base.node(), count) {
                (
                    Node::Func(f @ (Func::Sin | Func::Cos | Func::Sinh | Func::Cosh), args),
                    Some(n),
                ) => Some(((*f, args[0].clone()), n)),
                _ => None,
            };
            let Some((function, count)) = function else {
                for (coefficient, _) in &mut sum {
                    coefficient.push(factor.clone());
                }
                continue;
            };
            for _ in 0..count {
                bela_core::interrupt::check_work().map_err(eng)?;
                let mut next: Harmonics = Vec::new();
                for (coefficient, old) in sum {
                    let Some(old) = old else {
                        next.push((coefficient, Some(function.clone())));
                        continue;
                    };
                    let Some(pair) = product_to_sum(c, &old, &function)? else {
                        // A circular times a hyperbolic function stays a product.
                        let mut coefficient = coefficient;
                        coefficient.push(c.func(old.0, &[old.1]).map_err(eng)?);
                        next.push((coefficient, Some(function.clone())));
                        continue;
                    };
                    for (sign, f, arg) in pair {
                        let mut coefficient = coefficient.clone();
                        coefficient.push(half.clone());
                        coefficient.push(c.integer(sign));
                        if arg.is_zero() {
                            if matches!(f, Func::Cos | Func::Cosh) {
                                next.push((coefficient, None));
                            }
                        } else {
                            next.push((coefficient, Some((f, arg))));
                        }
                    }
                }
                sum = combine(c, next)?;
            }
        }
        for (mut coefficient, function) in sum {
            if let Some((f, arg)) = function {
                coefficient.push(c.func(f, &[arg]).map_err(eng)?);
            }
            out.push(c.mul(coefficient).map_err(eng)?);
        }
    }
    c.add(out).map_err(eng)
}

/// Adds the coefficients of equal functions, so that a power produces a
/// linear and not an exponential number of terms.
fn combine(c: &Context, terms: Harmonics) -> Result<Harmonics, Fail> {
    let mut out: Vec<(Vec<Expr>, Option<(Func, Expr)>)> = Vec::new();
    for (coefficient, function) in terms {
        let coefficient = c.mul(coefficient).map_err(eng)?;
        match out.iter_mut().find(|(_, f)| *f == function) {
            Some((old, _)) => {
                old.push(coefficient);
                *old = vec![c.add(std::mem::take(old)).map_err(eng)?];
            }
            None => out.push((vec![coefficient], function)),
        }
    }
    Ok(out)
}

fn trig_to_exp(c: &Context, u: &Expr) -> Result<Expr, Fail> {
    c.rewrite_(u, bela_core::rewrite::Target::Exp).map_err(eng)
}

/// Differentiable without a large result, as Rubi judges it.
fn easy_derivative(c: &Context, u: &Expr, x: &Expr) -> bool {
    if u.args().is_empty() || free_of(u, x) {
        return true;
    }
    match u.node() {
        Node::Func(_, args) if args.len() == 1 => easy_derivative(c, &args[0], x),
        Node::Pow([b, n]) if b == x && free_of(n, x) => true,
        Node::Mul(factors) => {
            let mut rest = factors
                .iter()
                .filter(|f| !free_of(f, x) && power_term(c, f, x).is_none());
            match (rest.next(), rest.next()) {
                (None, _) => true,
                (Some(one), None) => easy_derivative(c, one, x),
                _ => false,
            }
        }
        Node::Add(terms) => terms.iter().all(|t| easy_derivative(c, t, x)),
        Node::Pow([b, n]) => {
            (free_of(n, x) || free_of(b, x)) && easy_derivative(c, b, x) && easy_derivative(c, n, x)
        }
        _ => false,
    }
}

/// Whether `e` has provably different values at two neighboring points `x`, for
/// one choice of its parameters. This takes far less than simplifying it.
fn varies(c: &Context, e: &Expr, x: &Expr) -> bool {
    let point = |sixteenths: i64, im: i64| -> Option<Vec<(Expr, ComplexBall)>> {
        let part = |n: i64| Some(Ball::exact(Dyadic::new(n.into(), -4).ok()?));
        let mut at = vec![(
            x.clone(),
            ComplexBall {
                re: part(sixteenths)?,
                im: part(im)?,
            },
        )];
        let parameters = c.free_symbols(e).into_iter().filter(|s| s != x);
        for (parameter, n) in parameters.zip([3, 5, 2, 7, 11, 13, 17, 19].into_iter().cycle()) {
            at.push((parameter, ComplexBall::integer(n).ok()?));
        }
        Some(at)
    };
    crate::identity::varies(e, x, || {
        // Small ones for towers of exponentials.
        [(18, 20, 6), (1, 2, 1)]
            .into_iter()
            .any(|(a, b, im)| match (point(a, im), point(b, im)) {
                (Some(a), Some(b)) => proves_complex_unequal(e, &a, e, &b),
                _ => false,
            })
    })
}

/// `u/y'` when it doesn't depend on `x`.
fn derivative_divides(c: &Context, y: &Expr, u: &Expr, x: &Expr) -> Result<Option<Expr>, Fail> {
    if power_term(c, y, x).is_some_and(|n| n.is_one()) {
        return Ok(None);
    }
    let fits = match poly_degree(y, x) {
        Some(d) => poly_degree(u, x).is_some_and(|e| e == d - 1),
        None => easy_derivative(c, y, x),
    };
    if !fits {
        return Ok(None);
    }
    let y = crate::trig::activate(c, y)?;
    let u = crate::trig::activate(c, u)?;
    let derivative = bela_core::diff::diff(&y, x).map_err(eng)?;
    if derivative.is_zero() {
        return Ok(None);
    }
    let ratio = c.div(&u, &derivative).map_err(eng)?;
    // By value first: the symbolic test expands the whole derivative.
    if varies(c, &ratio, x) || is_zero(c, &derivative)? {
        return Ok(None);
    }
    let ratio = if free_of(&ratio, x) {
        ratio
    } else {
        c.simplify(&ratio, Default::default()).map_err(eng)?
    };
    Ok(free_of(&ratio, x).then_some(ratio))
}

fn piecewise_linear(u: &Expr, x: &Expr) -> bool {
    use Func::{Acot, Acoth, Atan, Atanh, Cot, Coth, Exp, Log, Tan, Tanh};
    if poly_degree(u, x) == Some(1) {
        return true;
    }
    let Node::Func(f, outer) = u.node() else {
        return false;
    };
    if *f == Log {
        // log(c F^v)
        let mut powers = parts(&outer[0], false).iter().filter(|a| !free_of(a, x));
        let (Some(power), None) = (powers.next(), powers.next()) else {
            return false;
        };
        return match power.node() {
            Node::Pow([b, v]) => free_of(b, x) && poly_degree(v, x) == Some(1),
            Node::Func(Exp, v) => poly_degree(&v[0], x) == Some(1),
            _ => false,
        };
    }
    let Some(Node::Func(g, inner)) = outer.first().map(|a| a.node()) else {
        return false;
    };
    matches!(
        (f, g),
        (Atanh | Acoth, Tanh | Coth) | (Atan | Acot, Tan | Cot)
    ) && poly_degree(&inner[0], x) == Some(1)
}

/// Rubi's order of preference between square roots of `u` and `v`.
fn simpler_square_root(c: &Context, u: &Expr, v: &Expr) -> Result<bool, Fail> {
    let negative = |e: &Expr| real(c, e).is_some_and(|r| r < 0.0);
    if negative(u) != negative(v) {
        return Ok(negative(v));
    }
    let root = |e: &Expr| crate::eval::rt(c, e, &c.integer(2));
    let (p, q) = (root(u)?, root(v)?);
    let rank = |e: &Expr| {
        if int_of(e).is_some() {
            0
        } else if rat_of(e).is_some() {
            1
        } else {
            2
        }
    };
    if rank(&p) != rank(&q) {
        return Ok(rank(&p) < rank(&q));
    }
    if let (Some(p), Some(q)) = (rat_of(&p), rat_of(&q)) {
        return Ok(p < q);
    }
    Ok(crate::eval::simpler_q(c, u, v))
}

fn inert_free(u: &Expr) -> bool {
    !crate::trig::contains_inert(u)
}

/// Evaluates the utilities of this module; `None` for any other name.
pub(crate) fn apply(ev: &mut Ev, head: &str, args: &[Term]) -> Result<Option<Val>, Fail> {
    let c = ev.c;
    let yes = |b: bool| Ok(Some(Val::B(b)));
    let value = |e: Expr| Ok(Some(Val::E(e)));
    let or_false = |e: Option<Expr>| Ok(Some(e.map_or(Val::B(false), Val::E)));
    match (head, args.len()) {
        (
            "QuadraticMatchQ"
            | "CubicMatchQ"
            | "BinomialMatchQ"
            | "GeneralizedBinomialMatchQ"
            | "TrinomialMatchQ"
            | "GeneralizedTrinomialMatchQ",
            2,
        ) => {
            let u = ev.eval(&args[0])?;
            let x = ev.expr(&args[1])?;
            yes(all(&u, &mut |u| match_form(c, head, u, &x))?)
        }
        ("PolynomialQ", 1 | 2) => {
            let u = ev.expr(&args[0])?;
            let Some(x) = args.get(1) else {
                return yes(true);
            };
            let x = ev.expr(x)?;
            yes(poly_degree(&u, &x).is_some())
        }
        ("AlgebraicFunctionQ", 2 | 3) => {
            let u = ev.eval(&args[0])?;
            let x = ev.expr(&args[1])?;
            let symbolic = match args.get(2) {
                Some(flag) => ev.truth(flag)?,
                None => false,
            };
            yes(all(&u, &mut |u| Ok(algebraic_function(u, &x, symbolic)))?)
        }
        ("FalseQ", 1) => {
            let u = ev.eval(&args[0])?;
            yes(matches!(u, Val::B(false)))
        }
        ("HalfIntegerQ", _) => {
            let us = ev.exprs(args)?;
            yes(us
                .iter()
                .all(|u| rat_of(u).is_some_and(|r| *r.denom() == 2.into())))
        }
        ("IndependentQ", 2) => {
            let u = ev.eval(&args[0])?;
            let x = ev.expr(&args[1])?;
            yes(all(&u, &mut |u| Ok(free_of(u, &x)))?)
        }
        ("HyperbolicQ" | "InverseTrigQ" | "InverseHyperbolicQ" | "CalculusQ", 1) => {
            let u = ev.expr(&args[0])?;
            let f = match u.node() {
                Node::Func(f, _) => Some(*f),
                Node::Symbol(s) => bela_language::functions::func_of(s.name()),
                _ => None,
            };
            use Func::*;
            yes(match (head, f) {
                ("HyperbolicQ", Some(Sinh | Cosh | Tanh | Coth | Sech | Csch)) => true,
                ("InverseTrigQ", Some(Asin | Acos | Atan | Acot | Asec | Acsc)) => true,
                ("InverseHyperbolicQ", Some(Asinh | Acosh | Atanh | Acoth | Asech | Acsch)) => true,
                _ => false,
            })
        }
        ("InertTrigFreeQ", 1) => {
            let u = ev.expr(&args[0])?;
            yes(inert_free(&u))
        }
        (
            "KnownSineIntegrandQ"
            | "KnownTangentIntegrandQ"
            | "KnownCotangentIntegrandQ"
            | "KnownSecantIntegrandQ",
            2,
        ) => {
            let u = ev.expr(&args[0])?;
            let x = ev.expr(&args[1])?;
            let heads: &[&str] = match head {
                "KnownSineIntegrandQ" => &["Rubi`sin", "Rubi`cos"],
                "KnownTangentIntegrandQ" => &["Rubi`tan"],
                "KnownCotangentIntegrandQ" => &["Rubi`cot"],
                _ => &["Rubi`sec", "Rubi`csc"],
            };
            yes(known_trig_integrand(&u, &x, heads))
        }
        ("PiecewiseLinearQ", 2 | 3) => {
            let us = ev.exprs(args)?;
            let (x, us) = us.split_last().expect("at least two arguments");
            yes(us.iter().all(|u| piecewise_linear(u, x)))
        }
        ("SimplerSqrtQ", 2) => {
            let us = ev.exprs(args)?;
            yes(simpler_square_root(c, &us[0], &us[1])?)
        }
        ("TryPureTanSubst", 2) => {
            let us = ev.exprs(args)?;
            yes(!inverse_of_tangent(&us[0], &us[1]))
        }
        ("DerivativeDivides", 3) => {
            let us = ev.exprs(args)?;
            or_false(derivative_divides(c, &us[0], &us[1], &us[2])?)
        }
        ("Cancel", 1) => {
            let u = ev.expr(&args[0])?;
            value(c.cancel(&u, &[]).map_err(eng)?)
        }
        ("TrigReduce", 1) => {
            let u = ev.expr(&args[0])?;
            value(trig_reduce(c, &u)?)
        }
        ("ExpandTrigReduce", 2 | 3) => {
            let us = ev.exprs(args)?;
            let reduced = trig_reduce(c, &us[us.len() - 2])?;
            if us.len() == 2 {
                return value(reduced);
            }
            distribute(c, &us[0], &reduced).map(|e| Some(Val::E(e)))
        }
        ("ExpandTrig", 2 | 3) => {
            let us = ev.exprs(args)?;
            let x = &us[us.len() - 1];
            let expanded =
                crate::trig::activate(c, &crate::eval::expand_integrand(c, &us[us.len() - 2], x)?)?;
            if us.len() == 2 {
                return value(expanded);
            }
            let factor = crate::trig::activate(c, &us[0])?;
            distribute(c, &factor, &expanded).map(|e| Some(Val::E(e)))
        }
        ("TrigToExp", 1) => {
            let u = ev.expr(&args[0])?;
            value(trig_to_exp(c, &u)?)
        }
        ("ExpandTrigToExp", 2 | 3) => {
            let us = ev.exprs(args)?;
            let x = &us[us.len() - 1];
            let w = trig_to_exp(c, &us[us.len() - 2])?;
            let w = crate::eval::expand_preserving_algebraic_poles(c, &w, x)?;
            let w = if us.len() == 3 {
                distribute(c, &us[0], &w)?
            } else {
                w
            };
            value(crate::eval::expand_integrand(c, &w, x)?)
        }
        ("TrigExpand", 1) => {
            let u = ev.expr(&args[0])?;
            let hints = bela_core::Hints {
                trig: true,
                ..Default::default()
            };
            value(c.expand_hints(&u, &hints).map_err(eng)?)
        }
        ("FunctionOfTrig" | "FunctionOfHyperbolic", 2) => {
            let us = ev.exprs(args)?;
            let u = crate::trig::activate(c, &us[0])?;
            or_false(crate::trig_field::common_argument(
                c,
                &u,
                &us[1],
                head == "FunctionOfHyperbolic",
            )?)
        }
        ("FunctionOfQ", 3 | 4) => {
            let us = ev.exprs(&args[..3])?;
            let pure = match args.get(3) {
                Some(flag) => ev.truth(flag)?,
                None => false,
            };
            let (v, u, x) = (&us[0], &us[1], &us[2]);
            yes(!free_of(u, x) && in_terms_of(c, v, u, x, x, pure)?.is_some())
        }
        ("SubstForFractionalPowerOfLinear" | "SubstForFractionalPowerOfQuotientOfLinears", 2) => {
            let us = ev.exprs(args)?;
            let quotient = head.ends_with("QuotientOfLinears");
            let found = substitutions::root_of_linear(c, &us[0], &us[1], quotient)?;
            Ok(Some(found.unwrap_or(Val::B(false))))
        }
        ("FunctionOfSquareRootOfQuadratic", 2) => {
            let us = ev.exprs(args)?;
            Ok(Some(
                substitutions::euler(c, &us[0], &us[1])?.unwrap_or(Val::B(false)),
            ))
        }
        ("EulerIntegrandQ", 2) => {
            let us = ev.exprs(args)?;
            yes(substitutions::euler_applies(c, &us[0], &us[1])?)
        }
        ("InverseFunctionOfLinear", 2) => {
            let us = ev.exprs(args)?;
            or_false(substitutions::inverse_function_of_linear(&us[0], &us[1]))
        }
        ("SubstForInverseFunction", 3) => {
            let us = ev.exprs(args)?;
            match substitutions::replace_inverse_function(c, &us[0], &us[1], &us[2])? {
                Some(e) => value(e),
                None => Err(Fail::Unsupported("SubstForInverseFunction".into())),
            }
        }
        ("TrigSimplifyQ", 1) => {
            let u = ev.expr(&args[0])?;
            yes(rearrangement::trig_simplify(c, &u)?.is_some())
        }
        ("TrigSimplify", 1) => {
            let u = ev.expr(&args[0])?;
            value(rearrangement::trig_simplify(c, &u)?.unwrap_or(u))
        }
        ("SubstPower", 3) => {
            let us = ev.exprs(args)?;
            value(rearrangement::power_for_variable(
                c, &us[0], &us[1], &us[2],
            )?)
        }
        ("PolynomialInQ", 3) => {
            let us = ev.exprs(args)?;
            yes(rearrangement::polynomial_in(c, &us[0], &us[1], &us[2])?)
        }
        ("PolynomialInSubst", 3) => {
            let us = ev.exprs(args)?;
            value(rearrangement::polynomial_in_subst(
                c, &us[0], &us[1], &us[2],
            )?)
        }
        ("SimplerIntegrandQ", 3) => {
            let us = ev.exprs(args)?;
            yes(rearrangement::simpler_integrand(&us[0], &us[1], &us[2]))
        }
        ("InverseFunctionQ", 1) => {
            let u = ev.expr(&args[0])?;
            yes(matches!(u.node(), Node::Func(f, _) if substitutions::inverse_of(*f).is_some()))
        }
        ("FunctionOfLog", 2) => {
            let us = ev.exprs(args)?;
            Ok(Some(
                substitutions::function_of_log(c, &us[0], &us[1])?.unwrap_or(Val::B(false)),
            ))
        }
        ("FunctionOfLinear", 2) => {
            let us = ev.exprs(args)?;
            Ok(Some(
                substitutions::function_of_linear(c, &us[0], &us[1])?.unwrap_or(Val::B(false)),
            ))
        }
        ("PowerVariableExpn", 3) => {
            let us = ev.exprs(args)?;
            Ok(Some(
                substitutions::power_variable(c, &us[0], &us[1], &us[2])?.unwrap_or(Val::B(false)),
            ))
        }
        ("QuotientOfLinearsQ", 2) => {
            let u = ev.eval(&args[0])?;
            let x = ev.expr(&args[1])?;
            yes(all(&u, &mut |u| {
                Ok(match substitutions::quotient_of_linears(c, u, &x)? {
                    Some([_, b, _, d]) => !is_zero(c, &b)? && !is_zero(c, &d)?,
                    None => false,
                })
            })?)
        }
        ("QuotientOfLinearsParts", 2) => {
            let us = ev.exprs(args)?;
            match substitutions::quotient_of_linears(c, &us[0], &us[1])? {
                Some(parts) => Ok(Some(Val::L(parts.into_iter().map(Val::E).collect()))),
                None => Err(Fail::Unsupported("QuotientOfLinearsParts".into())),
            }
        }
        ("Discriminant", 2) => {
            let us = ev.exprs(args)?;
            match substitutions::discriminant(c, &us[0], &us[1])? {
                Some(e) => value(e),
                None => Err(Fail::Unsupported("Discriminant".into())),
            }
        }
        ("GeneralizedBinomialQ" | "GeneralizedTrinomialQ", 2) => {
            let u = ev.eval(&args[0])?;
            let x = ev.expr(&args[1])?;
            yes(all(&u, &mut |u| {
                Ok(generalized_exponents(c, head, u, &x)?.is_some())
            })?)
        }
        ("GeneralizedBinomialDegree" | "GeneralizedTrinomialDegree", 2) => {
            let us = ev.exprs(args)?;
            let form = if head.contains("Binomial") {
                "GeneralizedBinomialQ"
            } else {
                "GeneralizedTrinomialQ"
            };
            match generalized_exponents(c, form, &us[0], &us[1])? {
                Some((q, n)) => value(c.sub(&n, &q).map_err(eng)?),
                None => Err(Fail::Unsupported(head.into())),
            }
        }
        ("RationalFunctionExpand" | "ExpandExpression", 2) => {
            let us = ev.exprs(args)?;
            value(crate::eval::expand_integrand(c, &us[0], &us[1])?)
        }
        ("NormalizeIntegrand", 2) => {
            let us = ev.exprs(args)?;
            value(crate::normalize::simplify_integrand(c, &us[0], &us[1])?)
        }
        ("ComplexFreeQ", 1) => {
            let u = ev.expr(&args[0])?;
            fn complex_free(u: &Expr) -> bool {
                !matches!(u.node(), Node::Special(bela_core::Special::ImaginaryUnit))
                    && u.args().iter().all(complex_free)
            }
            yes(complex_free(&u))
        }
        _ => crate::rare_utilities::apply(ev, head, args),
    }
}

/// The lowest exponent `q` and the next one `n` of `a x^q + b x^n`, or of
/// `a x^q + b x^n + c x^(2n-q)`, after expansion.
fn generalized_exponents(
    c: &Context,
    form: &str,
    u: &Expr,
    x: &Expr,
) -> Result<Option<(Expr, Expr)>, Fail> {
    let count = if form == "GeneralizedBinomialQ" { 2 } else { 3 };
    let Some(terms) = crate::eval::power_sum_parts(c, u, x)? else {
        return Ok(None);
    };
    let exponents: Vec<Expr> = terms.into_iter().map(|(n, _)| n).collect();
    if exponents.len() != count || exponents.iter().any(Expr::is_zero) {
        return Ok(None);
    }
    if count == 3 && !in_progression(c, &exponents)? {
        return Ok(None);
    }
    let mut known: Vec<(num_rational::BigRational, Expr)> = Vec::new();
    for n in &exponents {
        let Some(r) = rat_of(n) else {
            return Ok(Some((exponents[0].clone(), exponents[1].clone())));
        };
        known.push((r, n.clone()));
    }
    known.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(Some((known[0].1.clone(), known[1].1.clone())))
}

/// `u` written with `t` in place of `v`, up to factors of `v` free of `x`.
pub(crate) fn in_terms_of(
    c: &Context,
    v: &Expr,
    u: &Expr,
    x: &Expr,
    t: &Expr,
    pure: bool,
) -> Result<Option<Expr>, Fail> {
    let (free, rest): (Vec<Expr>, Vec<Expr>) =
        parts(v, false).iter().cloned().partition(|f| free_of(f, x));
    let generator = c.mul(rest).map_err(eng)?;
    let u = crate::trig::activate(c, u)?;
    let t = if free.is_empty() {
        t.clone()
    } else {
        c.div(t, &c.mul(free).map_err(eng)?).map_err(eng)?
    };
    if let Node::Func(f, args) = generator.node()
        && args.len() == 1
        && crate::trig_field::is_field_function(*f)
    {
        return crate::trig_field::as_function_of(c, &u, *f, &args[0], x, &t, pure);
    }
    crate::trig_field::replace_generator(c, &u, &generator, x, &t)
}

fn distribute(c: &Context, factor: &Expr, sum: &Expr) -> Result<Expr, Fail> {
    let terms = parts(sum, true)
        .iter()
        .map(|t| c.mul(vec![factor.clone(), t.clone()]))
        .collect::<bela_core::Result<Vec<_>>>()
        .map_err(eng)?;
    c.add(terms).map_err(eng)
}

/// Whether `u` is an inverse tangent of a linear function of a tangent.
fn inverse_of_tangent(u: &Expr, x: &Expr) -> bool {
    use Func::{Acot, Acoth, Atan, Atanh, Cot, Coth, Tan, Tanh};
    let Node::Func(Atan | Acot | Atanh | Acoth, args) = u.node() else {
        return false;
    };
    let mut found = 0;
    fn scan(u: &Expr, x: &Expr, found: &mut usize) -> bool {
        if free_of(u, x) {
            return true;
        }
        match u.node() {
            Node::Add(args) | Node::Mul(args) => args.iter().all(|a| scan(a, x, found)),
            Node::Func(Tan | Cot | Tanh | Coth, args) if poly_degree(&args[0], x) == Some(1) => {
                *found += 1;
                true
            }
            _ => false,
        }
    }
    scan(&args[0], x, &mut found) && found == 1
}
