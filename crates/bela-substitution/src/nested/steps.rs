//! The changes of the variable that make a root rational.
use bela_core::traverse::{has, post_order};
use bela_core::{Expr, Node};
use bela_polytools::prelude::*;
use num_integer::Integer as _;

use super::product::{Product, Products, count, has_root, integer, is_fraction};

/// The largest index of a root that is made rational.
const INDEX: i64 = 12;

/// A new variable `s`: the integrand in it with its differential, and `s` as a
/// function of the old one.
pub(super) struct Step {
    pub(super) s: Expr,
    pub(super) integrand: Product,
    pub(super) back: Expr,
    /// A symbol that stands for the root of a parameter, and this root.
    pub(super) root: Option<(Expr, Expr)>,
}

/// The roots in an expression whose radicand has no other one, each with the
/// common denominator of its exponents.
pub(super) struct Roots {
    found: Vec<(Expr, i64)>,
    /// Whether they are inside of another root, or of a sum with one.
    pub(super) nested: bool,
}

/// The parts of `e` that have a root and are under another one, or are sums.
fn holders<'a>(e: &'a Expr, t: &Expr, found: &mut Vec<&'a Expr>) {
    if !has_root(e, t) {
        return;
    }
    match e.node() {
        Node::Add(_) => found.push(e),
        Node::Pow([base, power]) => {
            if integer(power).is_none() && has_root(base, t) {
                found.push(base);
            } else {
                holders(base, t, found);
            }
        }
        _ => e.args().iter().for_each(|a| holders(a, t, found)),
    }
}

fn collect(e: &Expr, t: &Expr, found: &mut Vec<(Expr, i64)>) -> Option<()> {
    for n in post_order(std::slice::from_ref(e)) {
        let Node::Pow([base, power]) = n.node() else {
            continue;
        };
        if !is_fraction(power) || !has(base, t) || has_root(base, t) {
            continue;
        }
        let q = match power.as_number()? {
            bela_core::number::Number::Rational(q) => q.denom().to_i64()?,
            _ => return None,
        };
        match found.iter_mut().find(|(b, _)| b == base) {
            Some((_, index)) => *index = index.lcm(&q),
            None => found.push((base.clone(), q)),
        }
    }
    Some(())
}

impl Roots {
    pub(super) fn of(e: &Expr, t: &Expr) -> Option<Self> {
        let mut inside = vec![];
        holders(e, t, &mut inside);
        let mut found = vec![];
        for e in &inside {
            collect(e, t, &mut found)?;
        }
        let nested = !inside.is_empty();
        if !nested {
            collect(e, t, &mut found)?;
        }
        Some(Self { found, nested })
    }
}

/// Every power of `t` in `e` has an exponent that is a multiple of the same
/// one, which is returned.
fn common_power(p: &Products, e: &Expr) -> Option<Expr> {
    fn collect<'a>(e: &'a Expr, t: &Expr, found: &mut Vec<Option<&'a Expr>>) {
        match e.node() {
            _ if e == t => found.push(None),
            Node::Pow([base, power]) if base == t => found.push(Some(power)),
            _ => e.args().iter().for_each(|a| collect(a, t, found)),
        }
    }
    let mut found = vec![];
    collect(e, p.t, &mut found);
    let exponents: Vec<&Expr> = found.into_iter().collect::<Option<_>>()?;
    let numbers = exponents.iter().map(|e| integer(e));
    if let Some(numbers) = numbers.collect::<Option<Vec<_>>>() {
        let k = numbers.into_iter().fold(0, |g, n| g.gcd(&n));
        return (k > 1).then(|| p.c.int(k));
    }
    // `n`, `2*n`, and so on.
    let ratio = |e: &Expr, k: &Expr| p.exponent(p.c.div_(e, k)).and_then(|q| integer(&q));
    let least = exponents.iter().find(|k| {
        let mut ratios = exponents.iter().map(|e| ratio(e, k));
        ratios.all(|q| q.is_some())
    })?;
    Some((*least).clone())
}

/// `s = t**k` for an integrand `t**m*g(t**k)`, where `k` has a symbol if only a
/// `symbolic` one is wanted.
fn power(p: &Products, integrand: &Product, symbolic: bool) -> Option<Step> {
    let c = p.c;
    let mut m = c.int(0);
    let mut rest = integrand.clone();
    rest.powers.retain(|(base, exponent)| {
        let here = base == p.t;
        if here {
            m = exponent.clone();
        }
        !here
    });
    // `t - 1` and `t + 1` have no common power, but their product has one.
    let mut groups: Vec<(Vec<Expr>, Expr)> = vec![];
    for (base, exponent) in &rest.powers {
        match groups.iter_mut().find(|(_, e)| e == exponent) {
            Some((bases, _)) => bases.push(base.clone()),
            None => groups.push((vec![base.clone()], exponent.clone())),
        }
    }
    let joined = |(bases, e): &(Vec<Expr>, Expr)| bases.len() > 1 && integer(e).is_none();
    let exact = !groups.iter().any(joined);
    let powers = groups.into_iter().map(|(bases, exponent)| {
        let (rest, bases): (Vec<_>, Vec<_>) = bases.into_iter().partition(|b| has_root(b, p.t));
        let product = match bases.len() {
            0 | 1 => c.mul_(bases),
            _ => c.expand_(&c.mul_(bases)),
        };
        c.mul_(vec![
            c.pow_(&product, &exponent),
            c.pow_(&c.mul_(rest), &exponent),
        ])
    });
    let g = c.mul_(powers.collect());
    let k = common_power(p, &g).filter(|k| !symbolic || k.as_number().is_none())?;
    let s = c.dummy(Some("s"), &[], None).ok()?;
    let mut map = bela_core::hash::ExprMap::default();
    for n in post_order(std::slice::from_ref(&g)) {
        if let Node::Pow([base, exponent]) = n.node()
            && base == p.t
        {
            let ratio = p.exponent(c.div_(exponent, &k))?;
            map.insert(n.clone(), c.pow_(&s, &ratio));
        }
    }
    let new = bela_core::subs::xreplace(std::slice::from_ref(&g), &map);
    let over = Products { c, t: &s };
    let mut out = over.of(&new.ok()?.pop()?, false)?;
    let back = c.pow_(p.t, &k);
    let mut turns = rest.turns;
    if !exact || !out.turns.is_empty() {
        let old = Product {
            constant: c.int(1),
            powers: rest.powers,
            turns: vec![],
        };
        let now = c.xreplace1(&over.expression(&out), &s, &back);
        p.insert(&mut turns, &c.div_(&p.expression(&old), &now), &c.int(1))?;
    }
    // `t**m dt` is `s**((m + 1)/k - 1)/k ds`, up to the turn.
    let up = c.add_(vec![m.clone(), c.int(1)]);
    let exponent = p.exponent(c.add_(vec![c.div_(&up, &k), c.int(-1)]))?;
    over.insert(&mut out.powers, &s, &exponent)?;
    out.constant = c.mul_(vec![out.constant, rest.constant, c.pow_(&k, &c.int(-1))]);
    let above = c.pow_(p.t, &p.exponent(c.add_(vec![up, c.neg_(&k)]))?);
    let turn = c.div_(&above, &c.pow_(&back, &exponent));
    p.insert(&mut turns, &turn, &c.int(1))?;
    out.turns = turns;
    Some(Step {
        s,
        integrand: out,
        back,
        root: None,
    })
}

/// A new variable `s` that makes a root rational.
struct Change<'a> {
    s: Expr,
    /// The old variable, as a function of `s`.
    x: Expr,
    /// The new one, as a function of the old variable.
    back: Expr,
    radicand: &'a Expr,
    index: i64,
    /// The root with this index, as a function of `s`.
    root: Expr,
}

/// The integrand in the new variable.
fn changed(p: &Products, integrand: &Product, change: Change) -> Option<Step> {
    let c = p.c;
    let Change { s, x, back, .. } = change;
    let x = &x;
    // The root itself, and not one of the two of its square.
    let mut map = bela_core::hash::ExprMap::default();
    let bases: Vec<Expr> = integrand.powers.iter().map(|(b, _)| b.clone()).collect();
    for n in post_order(&bases) {
        if let Node::Pow([base, power]) = n.node()
            && is_fraction(power)
            && base == change.radicand
        {
            let power = c.mul_(vec![power.clone(), c.int(change.index)]);
            map.insert(n.clone(), c.pow_(&change.root, &power));
        }
    }
    let over = Products { c, t: &s };
    let slope = bela_core::diff::diff(x, &s).ok()?;
    let mut parts = vec![over.of(&slope, false)?];
    let mut turns = integrand.turns.clone();
    for (old, exponent) in &integrand.powers {
        let mut base = bela_core::subs::xreplace(std::slice::from_ref(old), &map).ok()?;
        let base = c.xreplace1(&base.pop()?, p.t, x);
        let mut part = over.of(&c.pow_(&base, exponent), false)?;
        if !part.turns.is_empty() {
            // Most of these factors go away again with those of the next step.
            let now = c.xreplace1(&over.expression(&part), &s, &back);
            let turn = c.div_(&c.pow_(old, exponent), &now);
            p.insert(&mut turns, &turn, &c.int(1))?;
            part.turns.clear();
        }
        parts.push(part);
    }
    let mut out = over.times(parts)?;
    out.constant = c.mul_(vec![out.constant, integrand.constant.clone()]);
    out.turns = turns;
    Some(Step {
        s,
        integrand: out,
        back,
        root: None,
    })
}

/// The root of `e` if that is a square of a rational function.
fn square_root(p: &Products, e: &Expr) -> Option<Expr> {
    let c = p.c;
    let (above, below) = c.fraction(&c.together_(e), false);
    let half = c.rat(1.into(), 2.into());
    let mut out = vec![];
    for (part, sign) in [(above, 1), (below, -1)] {
        let (constant, factors) = c.factor_list(&part, &[]).ok()?;
        let root = c.pow_(&constant, &half);
        if !root.as_number().is_some_and(|n| n.is_exact()) {
            return None;
        }
        out.push(c.pow_(&root, &c.int(sign)));
        for (factor, times) in factors {
            let n = count(&times).filter(|n| n % 2 == 0)?;
            out.push(c.pow_(&factor, &c.int(sign * n / 2)));
        }
    }
    Some(c.mul_(out))
}

/// The two substitutions of Euler that need the root of a coefficient of
/// `a*t**2 + b*t + d`.
#[derive(Clone, Copy)]
enum Euler {
    /// `s = root(a)*t + r`.
    Leading,
    /// `r = root(d) + s*t`.
    Constant,
}

/// The new variable for the root `r` of a quadratic polynomial.
fn euler(
    p: &Products,
    integrand: &Product,
    radicand: &Expr,
    [a, b, d]: &[Expr; 3],
    which: Euler,
    root: &Expr,
) -> Option<Step> {
    let c = p.c;
    let s = c.dummy(Some("s"), &[], None).ok()?;
    let square = c.pow_(&s, &c.int(2));
    let twice = c.mul_(vec![c.int(2), root.clone(), s.clone()]);
    let r = c.pow_(radicand, &c.rat(1.into(), 2.into()));
    let (x, back, value) = match which {
        Euler::Leading => {
            let x = c.div_(&c.sub_(&square, d), &c.add_(vec![twice, b.clone()]));
            let value = c.sub_(&s, &c.mul_(vec![root.clone(), x.clone()]));
            let back = c.add_(vec![c.mul_(vec![root.clone(), p.t.clone()]), r]);
            (x, back, value)
        }
        Euler::Constant => {
            let x = c.div_(&c.sub_(&twice, b), &c.sub_(a, &square));
            let value = c.add_(vec![root.clone(), c.mul_(vec![s.clone(), x.clone()])]);
            (x, c.div_(&c.sub_(&r, root), p.t), value)
        }
    };
    let change = Change {
        s,
        x,
        back,
        radicand,
        index: 2,
        root: c.together_(&value),
    };
    changed(p, integrand, change)
}

/// The steps that make a root of a quadratic polynomial rational, those without
/// a new root first.
fn quadratic(p: &Products, integrand: &Product, radicand: &Expr, c3: [Expr; 3]) -> Vec<Step> {
    let c = p.c;
    let [a, b, d] = &c3;
    let mut out = vec![];
    let ways = [(Euler::Leading, a), (Euler::Constant, d)];
    for (which, of) in ways {
        if let Some(root) = square_root(p, of).filter(|r| !r.is_zero()) {
            out.extend(euler(p, integrand, radicand, &c3, which, &root));
        }
    }
    let products = c.mul_(vec![c.int(4), a.clone(), d.clone()]);
    let discriminant = c.sub_(&c.pow_(b, &c.int(2)), &products);
    if let Some(root) = square_root(p, &c.expand_(&discriminant)).filter(|r| !r.is_zero()) {
        // `r = s*(t - one)`, for `a*(t - one)*(t - other)`.
        let zero = |sign: i64| {
            let above = c.sub_(&c.mul_(vec![c.int(sign), root.clone()]), b);
            c.together_(&c.div_(&above, &c.mul_(vec![c.int(2), a.clone()])))
        };
        let (one, other) = (zero(1), zero(-1));
        if let Ok(s) = c.dummy(Some("s"), &[], None) {
            let square = c.pow_(&s, &c.int(2));
            let above = c.sub_(
                &c.mul_(vec![a.clone(), other]),
                &c.mul_(vec![square.clone(), one.clone()]),
            );
            let x = c.div_(&above, &c.sub_(a, &square));
            let r = c.pow_(radicand, &c.rat(1.into(), 2.into()));
            let back = c.div_(&r, &c.sub_(p.t, &one));
            let root = c.together_(&c.mul_(vec![s.clone(), c.sub_(&x, &one)]));
            let change = Change {
                s,
                x,
                back,
                radicand,
                index: 2,
                root,
            };
            out.extend(changed(p, integrand, change));
        }
    }
    if out.is_empty() {
        out.extend(ways.iter().find_map(|(which, of)| {
            // A symbol for the root of a parameter.
            matches!(of.node(), Node::Symbol(_)).then_some(())?;
            let root = c.dummy(Some("a"), &[], None).ok()?;
            let square = c.pow_(&root, &c.int(2));
            let with = |e: &Expr| c.xreplace1(e, of, &square);
            let powers = integrand.powers.iter().map(|(b, e)| (with(b), with(e)));
            let integrand = Product {
                constant: with(&integrand.constant),
                powers: powers.collect(),
                turns: integrand.turns.clone(),
            };
            let c3 = c3.each_ref().map(with);
            let step = euler(p, &integrand, &with(radicand), &c3, *which, &root)?;
            let value = c.pow_(of, &c.rat(1.into(), 2.into()));
            Some(Step {
                root: Some((root, value)),
                ..step
            })
        }));
    }
    out
}

/// The new variables that make one of the `roots` rational, and a power of the
/// variable. Without roots, only a power with a symbol: the rules know the others.
pub(super) fn steps(p: &Products, integrand: &Product, roots: Option<&Roots>) -> Vec<Step> {
    let c = p.c;
    let mut out: Vec<Step> = power(p, integrand, roots.is_none()).into_iter().collect();
    // The radicand of least degree first.
    let mut best: Option<(usize, i64, Expr, [Vec<Expr>; 2])> = None;
    for (radicand, index) in roots.iter().flat_map(|roots| &roots.found) {
        let (above, below) = c.fraction(&c.together_(radicand), false);
        let (Some(above), Some(below)) = (p.coefficients(&above), p.coefficients(&below)) else {
            continue;
        };
        let degree = above.len().max(below.len()) - 1;
        if best.as_ref().is_none_or(|(least, ..)| degree < *least) {
            best = Some((degree, *index, radicand.clone(), [above, below]));
        }
    }
    let Some((degree, index, radicand, [above, below])) = best else {
        return out;
    };
    if degree == 1 && index <= INDEX {
        // `s**index = (a1*t + a0)/(b1*t + b0)`.
        let two = |p: &[Expr]| match p {
            [one, zero] => [one.clone(), zero.clone()],
            _ => [c.int(0), p[0].clone()],
        };
        let ([a1, a0], [b1, b0]) = (two(&above), two(&below));
        let Ok(s) = c.dummy(Some("s"), &[], None) else {
            return out;
        };
        let power = c.pow_(&s, &c.int(index));
        let x = c.div_(
            &c.sub_(&c.mul_(vec![b0, power.clone()]), &a0),
            &c.sub_(&a1, &c.mul_(vec![b1, power])),
        );
        let back = c.pow_(&radicand, &c.rat(1.into(), index.into()));
        let change = Change {
            root: s.clone(),
            s,
            x,
            back,
            radicand: &radicand,
            index,
        };
        out.extend(changed(p, integrand, change));
    } else if degree == 2 && index == 2 && below.len() == 1 && above.len() == 3 {
        let scaled = |e: &Expr| c.expand_(&c.div_(e, &below[0]));
        let c3 = [scaled(&above[0]), scaled(&above[1]), scaled(&above[2])];
        out.extend(quadratic(p, integrand, &radicand, c3));
    }
    out
}
