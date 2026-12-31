//! What `simplify` tries for its caller after its own steps: factoring,
//! rationalizing and denesting numbers, and recognizing zero. A step is taken
//! only when the measure gets smaller, and it holds for all values of the
//! symbols. The rest of the engine calls `simplify` without these.
#[allow(unused_imports)]
use crate::prelude::*;
use crate::simplify::SimplifyContextInternal;
use bela_core::hash::{ExprMap, ExprSet};
use bela_core::{Compound, Context, Error, Expr, Func, Node, Result, Special, interrupt};

/// Nothing is tried for a larger expression.
const NODES: usize = 400;
/// How many sums, and how many numbers, are tried.
const CANDIDATES: usize = 24;
/// The largest expanded polynomial that is factored.
const TERMS: u64 = 40;
const DEGREE: u64 = 16;
const BITS: u64 = 128;
/// Checkpoints for all steps together.
const WORK: usize = 4_096;

/// The result of `simplify`, or something shorter by the measure in use.
pub(crate) fn wider(c: &Context, e: &Expr) -> Result<Expr> {
    if e.args().is_empty() || e.needs_host() || e.has_opaque() {
        return Ok(e.clone());
    }
    let mut best = e.clone();
    let (result, _) = interrupt::with_work_limit(WORK, || search(c, &mut best));
    match result {
        Err(error @ Error::Foreign(_)) => Err(error),
        // Out of work: what was found stays.
        _ => Ok(best),
    }
}

fn search(c: &Context, best: &mut Expr) -> Result<()> {
    let (mut tried, mut left) = (ExprSet::default(), 2 * CANDIDATES);
    'again: loop {
        let Some(nodes) = parts(best) else {
            return Ok(());
        };
        for part in &nodes {
            if part.args().is_empty() || tried.contains(part) {
                continue;
            }
            let number = surd(part);
            if !number && !worth_factoring(part) {
                continue;
            }
            tried.insert(part.clone());
            if left == 0 {
                return Ok(());
            }
            left -= 1;
            let forms = if number {
                numbers(c, part)?
            } else {
                attempt(c.factor(part, &[]))?.into_iter().collect()
            };
            for form in forms.into_iter().filter(|form| form != part) {
                let Some(whole) = replaced(c, best, part, form) else {
                    continue;
                };
                let shorter = c.shorter(&[best.clone(), whole.clone()]);
                if shorter == whole && whole != *best {
                    *best = whole;
                    continue 'again;
                }
            }
        }
        return Ok(());
    }
}

/// The parts of `e`, each before those in it, or none if there are too many.
/// Objects such as points and transfer functions keep their own forms.
fn parts(e: &Expr) -> Option<Vec<Expr>> {
    let (mut found, mut seen) = (vec![e.clone()], ExprSet::default());
    let mut next = 0;
    while let Some(part) = found.get(next).cloned() {
        next += 1;
        if matches!(part.node(), Node::Compound(Compound::Ext(_), _)) {
            continue;
        }
        for arg in part.args() {
            if seen.insert(arg.clone()) {
                found.push(arg.clone());
            }
        }
        if found.len() > NODES {
            return None;
        }
    }
    Some(found)
}

/// The value, or none for an error that isn't the caller's.
fn attempt(value: Result<Expr>) -> Result<Option<Expr>> {
    match value {
        Err(error @ Error::Foreign(_)) => Err(error),
        value => {
            interrupt::check()?;
            Ok(value.ok())
        }
    }
}

fn replaced(c: &Context, e: &Expr, part: &Expr, form: Expr) -> Option<Expr> {
    let map: ExprMap<Expr> = [(part.clone(), form)].into_iter().collect();
    let earlier = bela_core::take_deferred_error();
    let whole = c.xreplace_one(e, &map);
    let failed = bela_core::take_deferred_error().is_some();
    if let Some(error) = earlier {
        bela_core::defer_error(error);
    }
    (!failed).then_some(whole)
}

/// A sum of numbers with roots, or a root of or a division by one.
fn surd(e: &Expr) -> bool {
    let sum = |e: &Expr| matches!(e.node(), Node::Add(_)) && e.is_constant();
    match e.node() {
        Node::Add(_) => sum(e),
        Node::Pow([base, exponent]) => sum(base) && exponent.as_number().is_some(),
        Node::Mul(args) => {
            e.is_constant()
                && args
                    .iter()
                    .any(|a| matches!(a.node(), Node::Pow([base, _]) if sum(base)))
        }
        _ => false,
    }
}

/// Whether it consists of rational numbers, `I`, and roots, with some root.
fn radicals(e: &Expr) -> bool {
    let nodes = bela_core::traverse::post_order(std::slice::from_ref(e));
    let mut root = false;
    let known = nodes.iter().all(|n| match n.node() {
        Node::Number(n) => n.is_exact(),
        Node::Special(s) => *s == Special::ImaginaryUnit,
        Node::Add(_) | Node::Mul(_) => true,
        Node::Pow([_, exponent]) => {
            let number = exponent.as_number();
            root |= number.is_some_and(|n| n.as_integer().is_none());
            number.is_some()
        }
        _ => false,
    });
    known && root
}

/// Other forms of a number, proved to be equal to it.
fn numbers(c: &Context, e: &Expr) -> Result<Vec<Expr>> {
    let same = |form: &Expr| {
        let difference = c.sub_(e, form);
        difference.is_zero()
            || bela_core::ext::certified_sign::algebraic_zero(&difference) == Ok(Some(true))
    };
    let zero = c.zero();
    if matches!(e.node(), Node::Add(_)) && same(&zero) {
        return Ok(vec![zero]);
    }
    if !radicals(e) {
        return Ok(Vec::new());
    }
    let mut forms = Vec::new();
    let denested = attempt(c.sqrtdenest(e, 3))?;
    for form in [Some(e.clone()), denested].into_iter().flatten() {
        if let Some(rational) = attempt(c.radsimp(&form, false, 4))? {
            forms.push(rational);
        }
        forms.push(form);
    }
    forms.retain(|form| form != e && c.count_ops(form) <= c.count_ops(e) && same(form));
    Ok(forms)
}

/// Bounds of a polynomial written out.
#[derive(Clone, Copy)]
struct Size {
    terms: u64,
    degree: u64,
    /// The common denominator of the exponents.
    root: u64,
}

fn worth_factoring(e: &Expr) -> bool {
    if !matches!(e.node(), Node::Add(_)) || !bela_core::assume::commutes(e) {
        return false;
    }
    size(e, &mut 200).is_some_and(|s| {
        let degree = s.degree.saturating_mul(s.root);
        (3..=TERMS).contains(&s.terms) && (2..=DEGREE).contains(&degree)
    })
}

/// None if it is too large, or not exact.
fn size(e: &Expr, fuel: &mut u32) -> Option<Size> {
    *fuel = fuel.checked_sub(1)?;
    let one = |degree, root| Size {
        terms: 1,
        degree,
        root,
    };
    let fits = |s: Size| (s.terms <= TERMS && s.degree <= DEGREE && s.root <= DEGREE).then_some(s);
    let power = |exponent: &Expr| {
        let number = match exponent.node() {
            Node::Mul(args) => args[0].as_number(),
            _ => exponent.as_number(),
        };
        let Some(number) = number else {
            return Some((1, 1));
        };
        let (p, q) = number.as_fraction()?;
        Some((p.to_i64()?.unsigned_abs(), q.to_i64()?.unsigned_abs()))
    };
    match e.node() {
        Node::Number(n) => {
            let (p, q) = n.as_fraction()?;
            (p.bit_length().max(q.bit_length()) <= BITS).then_some(one(0, 1))
        }
        Node::Add(args) => args.iter().try_fold(
            Size {
                terms: 0,
                degree: 0,
                root: 1,
            },
            |all, a| {
                let a = size(a, fuel)?;
                fits(Size {
                    terms: all.terms + a.terms,
                    degree: all.degree.max(a.degree),
                    root: common(all.root, a.root),
                })
            },
        ),
        Node::Mul(args) => args.iter().try_fold(one(0, 1), |all, a| {
            let a = size(a, fuel)?;
            fits(Size {
                terms: all.terms * a.terms,
                degree: all.degree + a.degree,
                root: common(all.root, a.root),
            })
        }),
        Node::Pow([base, exponent]) => {
            let (p, q) = power(exponent)?;
            if q == 1 && exponent.as_number().is_some() {
                let base = size(base, fuel)?;
                let degree = base.degree.checked_mul(p).filter(|&d| d <= DEGREE)?;
                // The number of monomials of degree p in that many terms.
                let terms = match base.terms {
                    1 => 1,
                    _ => (0..p.min(TERMS)).try_fold(1, |all, i| {
                        let next = all * (base.terms + i) / (i + 1);
                        (next <= TERMS).then_some(next)
                    })?,
                };
                return fits(Size {
                    terms,
                    degree,
                    root: base.root,
                });
            }
            fits(one(p, q))
        }
        Node::Func(Func::Exp, args) => {
            let (p, q) = power(&args[0])?;
            fits(one(p, q))
        }
        Node::Compound(Compound::Order, _) => None,
        _ => Some(one(1, 1)),
    }
}

fn common(a: u64, b: u64) -> u64 {
    let (mut x, mut y) = (a, b);
    while y != 0 {
        (x, y) = (y, x % y);
    }
    a / x * b
}
