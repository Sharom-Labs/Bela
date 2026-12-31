//! Constants of the integrand as parameters.
//!
//! The algorithm counts constants such as `exp(5)`, `exp(9/2)`, `log(2)`,
//! and `log(4)` as unknowns of the coefficient field. The polynomials don't
//! know that `exp(9/2)**2` is `exp(9)`, or `log(4)` twice `log(2)`: then a
//! zero looks like a nonzero element and the algorithm divides by it, or it
//! doesn't find a common factor. Here the exponentials with rational multiples
//! of one exponent become integer powers of one symbol, and the logarithms of
//! rational numbers sums of symbols for the logarithms of coprime numbers,
//! which are linearly independent. Every other constant is a symbol of its own.
//!
//! An antiderivative with such symbols is one for all their values where it is
//! defined, so also for the constants. Only a claim that there is none may be
//! wrong for a special value.
use num_bigint::BigInt;
use num_integer::Integer as _;
use num_rational::BigRational;
use num_traits::{One as _, Signed as _, ToPrimitive as _, Zero as _};

use super::basics::big_expr;
use crate::assume::{Fact, ask};
use crate::error::Result;
use crate::expr::{Context, Expr, Func, Node, Special};
use crate::hash::ExprMap;
#[allow(unused_imports)]
use crate::prelude::*;
use crate::traverse::post_order;

/// The largest power of a symbol that stands for an exponential.
const LARGEST_POWER: i64 = 40;

/// An integrand with symbols for its constants.
pub(super) struct Generic {
    pub(super) integrand: Expr,
    /// The symbols and their values.
    values: Vec<(Expr, Expr)>,
}

impl Generic {
    /// `e` with the constants again; `None` where it has no value for them.
    pub(super) fn restore(&self, c: &Context, e: &Expr) -> Option<Expr> {
        let map: ExprMap<Expr> = self.values.iter().cloned().collect();
        let e = c.xreplace_one(e, &map);
        let failed = crate::build::take_pending_error().is_some();
        (!failed && !crate::interval::has_illegal(&e)).then_some(e)
    }
}

fn rational(e: &Expr) -> Option<BigRational> {
    e.as_number().filter(|n| n.is_exact())?.to_big_rational()
}

/// The constant under an exponential or logarithm, and which it is.
enum Kind<'a> {
    Exp(Vec<(Expr, BigRational)>),
    Log(&'a Expr),
    Other,
}

struct Builder<'a> {
    c: &'a Context,
    map: ExprMap<Expr>,
    values: Vec<(Expr, Expr)>,
}

impl Builder<'_> {
    /// A symbol for `value`, with what is known of its sign.
    fn symbol(&mut self, value: Expr) -> Result<Expr> {
        let known = [Fact::Positive, Fact::Negative, Fact::Real, Fact::Imaginary];
        let given = known.into_iter().find(|&f| ask(&value, f) == Some(true));
        let given: Vec<(Fact, bool)> = given.into_iter().map(|f| (f, true)).collect();
        let symbol = self.c.dummy(Some("k"), &given, None)?;
        self.values.push((symbol.clone(), value));
        Ok(symbol)
    }
}

/// `sum(k*m)` for an exponent, `m` without a rational factor.
fn exponent(c: &Context, e: &Expr) -> Vec<(Expr, BigRational)> {
    c.make_add_args(e)
        .iter()
        .map(|t| {
            if let Some(k) = rational(t) {
                return (c.one(), k);
            }
            let (k, m) = c.as_coeff_mul_expr(t);
            match rational(&k) {
                Some(k) => (m, k),
                None => (t.clone(), BigRational::one()),
            }
        })
        .collect()
}

/// Pairwise coprime numbers over 1 with every one of `numbers` a product of
/// powers of them.
fn coprime(numbers: Vec<BigInt>) -> Vec<BigInt> {
    let mut base: Vec<BigInt> = vec![];
    let mut open = numbers;
    while let Some(n) = open.pop() {
        if n.is_one() {
            continue;
        }
        match base.iter().position(|b| !b.gcd(&n).is_one()) {
            None => base.push(n),
            Some(i) if base[i] == n => {}
            Some(i) => {
                let b = base.swap_remove(i);
                let g = b.gcd(&n);
                open.extend([b / &g, n / &g, g]);
            }
        }
    }
    base.sort();
    base
}

/// Whether the usual coefficient field is slow or helpless with the constants
/// of `f`: with `I`, and with roots of exponentials.
pub(super) fn are_hard(c: &Context, f: &Expr) -> bool {
    post_order(std::slice::from_ref(f))
        .iter()
        .any(|e| match e.node() {
            Node::Special(Special::ImaginaryUnit) => true,
            Node::Func(Func::Exp, a) => {
                let constant = |m: &Expr| c.free_symbols(m).is_empty();
                let root = |(m, k): &(Expr, BigRational)| !k.is_integer() && constant(m);
                exponent(c, &a[0]).iter().any(root)
            }
            _ => false,
        })
}

/// `f` with `exp(a)*exp(k)` for every `exp(a + k)` with a rational number `k`.
pub(super) fn with_split_exponentials(c: &Context, f: &Expr) -> Result<Expr> {
    let mut map: ExprMap<Expr> = ExprMap::default();
    for e in post_order(std::slice::from_ref(f)) {
        if let Node::Func(Func::Exp, a) = e.node()
            && let terms = c.make_add_args(&a[0])
            && terms.len() > 1
            && let Some(k) = terms.iter().find(|t| rational(t).is_some())
        {
            let exp = |e: Expr| c.func_(Func::Exp, vec![e]);
            let split = c.mul_(vec![exp(c.sub_(&a[0], k)), exp(k.clone())]);
            map.insert(e.clone(), split);
        }
    }
    // An exponential may be inside another one.
    let mut f = f.clone();
    for _ in 0..map.len() {
        let next = c.xreplace_one(&f, &map);
        if next == f {
            break;
        }
        f = next;
    }
    Ok(f)
}

/// `f` with symbols for its constants: `None` where it has none, or has floats.
pub(super) fn generic(c: &Context, f: &Expr) -> Result<Option<Generic>> {
    let nodes = post_order(std::slice::from_ref(f));
    if nodes
        .iter()
        .any(|e| matches!(e.node(), Node::Number(n) if !n.is_exact()))
    {
        return Ok(None);
    }
    let mut constants: Vec<(Expr, Kind)> = vec![];
    for e in &nodes {
        let constant = matches!(e.node(), Node::Special(Special::E | Special::Pi))
            || matches!(e.node(), Node::Func(..));
        if !constant || !c.free_symbols(e).is_empty() {
            continue;
        }
        let kind = match e.node() {
            Node::Special(Special::E) => Kind::Exp(vec![(c.one(), BigRational::one())]),
            Node::Func(Func::Exp, a) => Kind::Exp(exponent(c, &a[0])),
            Node::Func(Func::Log, a) if a.len() == 1 && rational(&a[0]).is_some() => {
                Kind::Log(&a[0])
            }
            _ => Kind::Other,
        };
        constants.push((e.clone(), kind));
    }
    if constants.is_empty() {
        return Ok(None);
    }
    let mut b = Builder {
        c,
        map: ExprMap::default(),
        values: vec![],
    };
    exponentials(&mut b, &constants)?;
    logarithms(&mut b, &constants)?;
    let has_i = nodes
        .iter()
        .any(|e| matches!(e.node(), Node::Special(Special::ImaginaryUnit)));
    for (e, kind) in &constants {
        if !matches!(kind, Kind::Other) {
            continue;
        }
        let new = if has_i && matches!(e.node(), Node::Special(Special::Pi)) {
            // `log(3) + I*pi` is the logarithm of -3: one symbol for `I*pi`.
            let i = c.imaginary_unit();
            let symbol = b.symbol(c.mul_(vec![i.clone(), e.clone()]))?;
            c.mul_(vec![c.int(-1), i, symbol])
        } else {
            b.symbol(e.clone())?
        };
        b.map.insert(e.clone(), new);
    }
    // The outermost constants first: the inner ones are part of them.
    let integrand = c.xreplace_one(f, &b.map);
    if crate::build::take_pending_error().is_some() {
        return Ok(None);
    }
    Ok(Some(Generic {
        integrand,
        values: b.values,
    }))
}

fn exponentials(b: &mut Builder, constants: &[(Expr, Kind)]) -> Result<()> {
    let c = b.c;
    // The multiples of each exponent.
    let mut groups: Vec<(Expr, Vec<BigRational>)> = vec![];
    for (_, kind) in constants {
        let Kind::Exp(terms) = kind else { continue };
        for (m, k) in terms {
            match groups.iter_mut().find(|(e, _)| e == m) {
                Some((_, ks)) => ks.push(k.clone()),
                None => groups.push((m.clone(), vec![k.clone()])),
            }
        }
    }
    let mut symbols = vec![];
    for (m, ks) in groups {
        let denominator = ks.iter().fold(BigInt::one(), |a, k| a.lcm(k.denom()));
        let whole = |k: &BigRational| (k * &denominator).to_integer();
        let factor = ks.iter().fold(BigInt::zero(), |a, k| a.gcd(&whole(k)));
        let largest = ks.iter().map(|k| (whole(k) / &factor).abs()).max();
        let unit = BigRational::new(factor, denominator);
        let small = largest.is_some_and(|k| k <= LARGEST_POWER.into());
        let symbol = if small {
            let k = c.div_(
                &big_expr(c, unit.numer().clone()),
                &big_expr(c, unit.denom().clone()),
            );
            Some(b.symbol(c.func_(Func::Exp, vec![c.mul_(vec![k, m.clone()])]))?)
        } else {
            None
        };
        symbols.push((m, unit, symbol));
    }
    for (e, kind) in constants {
        let Kind::Exp(terms) = kind else { continue };
        let mut factors = vec![];
        for (m, k) in terms {
            let known = symbols.iter().find(|(n, ..)| n == m);
            let Some((_, unit, Some(symbol))) = known else {
                break;
            };
            let Some(power) = (k / unit).to_integer().to_i64() else {
                break;
            };
            factors.push(c.pow_(symbol, &c.int(power)));
        }
        let new = if factors.len() == terms.len() {
            c.mul_(factors)
        } else {
            b.symbol(e.clone())?
        };
        b.map.insert(e.clone(), new);
    }
    Ok(())
}

fn logarithms(b: &mut Builder, constants: &[(Expr, Kind)]) -> Result<()> {
    let c = b.c;
    let logs: Vec<(&Expr, BigRational)> = constants
        .iter()
        .filter_map(|(e, kind)| match kind {
            Kind::Log(a) => Some((e, rational(a)?)),
            _ => None,
        })
        .collect();
    if let [(e, _)] = logs[..] {
        let symbol = b.symbol(e.clone())?;
        b.map.insert(e.clone(), symbol);
        return Ok(());
    }
    let numbers = logs
        .iter()
        .flat_map(|(_, q)| [q.numer().clone(), q.denom().clone()])
        .collect();
    let mut symbols = vec![];
    for n in coprime(numbers) {
        let log = c.func_(Func::Log, vec![big_expr(c, n.clone())]);
        symbols.push((n, b.symbol(log)?));
    }
    for (e, q) in logs {
        let mut terms = vec![];
        for (n, symbol) in &symbols {
            for (part, sign) in [(q.numer(), 1), (q.denom(), -1)] {
                let (mut part, mut k) = (part.clone(), 0);
                while (&part % n).is_zero() {
                    part /= n;
                    k += sign;
                }
                terms.push(c.mul_(vec![c.int(k), symbol.clone()]));
            }
        }
        b.map.insert(e.clone(), c.add_(terms));
    }
    Ok(())
}
