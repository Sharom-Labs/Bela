//! The integrand with exponentials for its trigonometric and hyperbolic
//! functions.
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_polytools::prelude::*;
use num_bigint::BigInt;
use num_integer::Integer as _;
use num_rational::BigRational;
use num_traits::{One as _, Zero as _};

use super::polynomial::Gaussian;
use super::{Kind, Variable};
use crate::expr::{Context, Expr, Func, Node, Special};
use crate::has;
use crate::hash::ExprMap;
use crate::number::Number;
use crate::prde::{rational, rational_value};
use crate::risch::poly as P;
use crate::traverse::post_order;

/// `re + im*I` for a number written so.
pub(super) fn gaussian(c: &Context, e: &Expr) -> Option<Gaussian> {
    match e.node() {
        Node::Special(Special::ImaginaryUnit) => {
            Some(Gaussian::new(BigRational::zero(), BigRational::one()))
        }
        Node::Number(_) => rational_value(c, e).map(Gaussian::real),
        Node::Mul(a) => a
            .iter()
            .try_fold(Gaussian::one(), |p, k| Some(p.times(&gaussian(c, k)?))),
        Node::Add(a) => a
            .iter()
            .try_fold(Gaussian::real(BigRational::zero()), |s, k| {
                Some(s.plus(&gaussian(c, k)?))
            }),
        _ => None,
    }
}

/// One factor `exp(by*angle)` or `exp(I*by*angle)` of an exponential.
pub(super) struct Part {
    pub(super) kind: Kind,
    pub(super) angle: Expr,
    pub(super) by: BigRational,
}

/// The factors of `exp(e)`, for a sum `e` of Gaussian multiples of expressions
/// that count as real.
pub(super) fn parts(c: &Context, e: &Expr) -> Option<Vec<Part>> {
    let e = c.expand(e).ok()?;
    let terms = match e.node() {
        Node::Add(terms) => terms.to_vec(),
        _ if e.is_zero() => return Some(vec![]),
        _ => vec![e.clone()],
    };
    let mut out = vec![];
    for t in terms {
        let factors = match t.node() {
            Node::Mul(factors) => factors.to_vec(),
            _ => vec![t],
        };
        let is_number = |k: &Expr| gaussian(c, k).is_some();
        let (numbers, rest): (Vec<_>, Vec<_>) = factors.into_iter().partition(is_number);
        let k = gaussian(c, &c.mul_(numbers))?;
        let angle = c.mul_(rest);
        // exp(I*pi/4) is algebraic, and I in the angle isn't real.
        let is_special = |n: &Expr| {
            matches!(
                n.node(),
                Node::Special(Special::Pi | Special::ImaginaryUnit) | Node::Func(..)
            )
        };
        if crate::has_node(&angle, is_special) {
            return None;
        }
        for (kind, by) in [(Kind::Growth, k.re), (Kind::Phase, k.im)] {
            if !by.is_zero() {
                let angle = angle.clone();
                out.push(Part { kind, angle, by });
            }
        }
    }
    Some(out)
}

/// The variables for exponentials with these parts: one for each angle, with
/// the common denominator of its multiples.
pub(super) fn variables(c: &Context, exponents: &[Vec<Part>], x: &Expr) -> Option<Vec<Variable>> {
    let mut found: Vec<(Kind, Expr, BigInt)> = vec![];
    for part in exponents.iter().flatten() {
        let same = |v: &&mut (Kind, Expr, BigInt)| v.0 == part.kind && v.1 == part.angle;
        match found.iter_mut().find(same) {
            Some((_, _, d)) => *d = d.lcm(part.by.denom()),
            None => found.push((part.kind, part.angle.clone(), part.by.denom().clone())),
        }
    }
    let variable = |(kind, angle, d): (Kind, Expr, BigInt)| {
        Some(Variable {
            symbol: c.dummy(None, &[], None).ok()?,
            kind,
            has_x: has(&angle, x),
            angle: c.mul_(vec![
                rational(c, &BigRational::new(BigInt::one(), d)),
                angle,
            ]),
        })
    };
    found.into_iter().map(variable).collect()
}

/// The variable for an exponential, and the power of it that this is.
fn power_of<'a>(
    c: &Context,
    part: &Part,
    variables: &'a [Variable],
) -> Option<(i64, &'a Variable)> {
    let whole = c.mul_(vec![rational(c, &part.by), part.angle.clone()]);
    let mut same_kind = variables.iter().filter(|v| v.kind == part.kind);
    same_kind.find_map(|v| match c.div_(&whole, &v.angle).as_number() {
        Some(Number::Integer(n)) => Some((n.to_i64()?, v)),
        _ => None,
    })
}

/// The product of the exponentials `parts` in the `variables`. Those for which
/// `kept` is true stay exponentials.
pub(super) fn product(
    c: &Context,
    parts: &[Part],
    variables: &[Variable],
    kept: impl Fn(&Variable) -> bool,
) -> Option<Expr> {
    let mut factors = vec![];
    for part in parts {
        let (n, v) = power_of(c, part, variables)?;
        let whole = c.mul_(vec![c.int(n), v.angle.clone()]);
        factors.push(if !kept(v) {
            c.pow_(&v.symbol, &c.int(n))
        } else if v.kind == Kind::Phase {
            let i = c.special(Special::ImaginaryUnit);
            c.func_(Func::Exp, vec![c.mul_(vec![i, whole])])
        } else {
            c.func_(Func::Exp, vec![whole])
        });
    }
    Some(c.mul_(factors))
}

/// An integrand of exponentials.
pub(super) struct Rewritten {
    pub(super) integrand: Expr,
    /// The variables in it for exponentials of constants.
    pub(super) constants: Vec<Variable>,
}

/// The functions that become exponentials.
fn is_periodic(f: Func) -> bool {
    use Func::*;
    matches!(
        f,
        Sin | Cos | Tan | Cot | Sec | Csc | Sinh | Cosh | Tanh | Coth | Sech | Csch
    )
}

fn is_circular(f: Func) -> bool {
    use Func::*;
    matches!(f, Sin | Cos | Tan | Cot | Sec | Csc) || is_inverse_circular(f)
}

fn is_inverse_circular(f: Func) -> bool {
    use Func::*;
    matches!(f, Asin | Acos | Atan | Acot | Asec | Acsc)
}

fn is_inverse(f: Func) -> bool {
    use Func::*;
    is_inverse_circular(f) || matches!(f, Asinh | Acosh | Atanh | Acoth | Asech | Acsch)
}

/// The largest power of one function; the numbers of terms grow with it.
const LARGEST_POWER: i64 = 12;

/// The largest multiple of one angle or inverse function, which becomes a
/// degree.
const LARGEST_MULTIPLE: i64 = 40;

/// Whether `f` is a rational function of `x`, exponentials, and trigonometric or
/// hyperbolic functions, one of them of `x`, with real coefficients. A refusal
/// here costs nothing. `Some(true)` if `x` also occurs outside of them.
pub(super) fn applies(f: &Expr, x: &Expr) -> Option<bool> {
    let (mut found, mut outside) = (false, false);
    let mut stack = vec![(f.clone(), false)];
    while let Some((e, mut inside)) = stack.pop() {
        if matches!(e.node(), Node::Special(Special::ImaginaryUnit)) {
            return None;
        }
        outside |= e == *x && !inside;
        if has(&e, x) {
            match e.node() {
                Node::Func(g, _) if is_periodic(*g) || *g == Func::Exp => {
                    if inside {
                        return None;
                    }
                    found |= *g != Func::Exp;
                    inside = true;
                }
                Node::Func(g, _) if inside && is_inverse(*g) => {}
                Node::Func(..) => return None,
                Node::Pow([base, n]) => match n.as_number() {
                    Some(Number::Integer(n))
                        if n.to_i64().is_some_and(|n| n.abs() <= LARGEST_POWER) || base == x => {}
                    _ => return None,
                },
                _ => {}
            }
        }
        stack.extend(e.args().iter().map(|a| (a.clone(), inside)));
    }
    found.then_some(outside)
}

/// An inverse function in an argument, with a symbol `w` for the exponential of
/// it (with `I` for the circular ones), where `w**2 = linear*w + constant`.
struct Inverse {
    function: Expr,
    circular: bool,
    symbol: Expr,
    /// Rational functions of a symbol for the function's argument, which
    /// keeps the polynomials short.
    linear: Expr,
    constant: Expr,
    argument: (Expr, Expr),
}

/// The inverse functions of `x` among `nodes`.
fn inverses(c: &Context, nodes: &[Expr], x: &Expr) -> Option<Vec<Inverse>> {
    let (i, zero, one) = (c.special(Special::ImaginaryUnit), c.zero(), c.one());
    let quotient = |p: &Expr, q: &Expr| c.div_(&c.add2_(p, q), &c.sub_(p, q));
    let mut out = vec![];
    for n in nodes {
        let Node::Func(g, a) = n.node() else { continue };
        if !is_inverse(*g) || !has(n, x) {
            continue;
        }
        let u = &c.dummy(None, &[], None).ok()?;
        let twice = |k: Expr| c.mul_(vec![c.int(2), k]);
        let below = c.pow_(u, &c.int(-1));
        let with_i = |k: &Expr| c.mul_(vec![i.clone(), k.clone()]);
        // From w - 1/w = 2*sinh(..), w + 1/w = 2*cosh(..), and for the
        // tangents and cotangents their definition.
        let (linear, constant) = match g {
            Func::Asin => (twice(with_i(u)), one.clone()),
            Func::Acsc => (twice(with_i(&below)), one.clone()),
            Func::Asinh => (twice(u.clone()), one.clone()),
            Func::Acsch => (twice(below), one.clone()),
            Func::Acos | Func::Acosh => (twice(u.clone()), c.int(-1)),
            Func::Asec | Func::Asech => (twice(below), c.int(-1)),
            Func::Atan => (zero.clone(), quotient(&one, &with_i(u))),
            Func::Acot => (zero.clone(), quotient(u, &i)),
            Func::Atanh => (zero.clone(), quotient(&one, u)),
            _ => (zero.clone(), quotient(u, &one)),
        };
        out.push(Inverse {
            function: n.clone(),
            circular: is_circular(*g),
            symbol: c.dummy(None, &[], None).ok()?,
            linear,
            constant,
            argument: (u.clone(), a[0].clone()),
        });
    }
    Some(out)
}

/// A function of the integrand with the powers of inverse functions' symbols
/// that are factors of its exponential.
struct Rewriting {
    node: Expr,
    function: Func,
    algebraic: Vec<Expr>,
}

/// `f` with exponentials for its trigonometric and hyperbolic functions. `sec`,
/// `csc`, `sech`, and `csch` are reciprocals.
pub(super) fn rewritten(c: &Context, f: &Expr, x: &Expr) -> Option<Rewritten> {
    let nodes = post_order(std::slice::from_ref(f));
    let inverses = inverses(c, &nodes, x)?;
    let i = c.special(Special::ImaginaryUnit);
    let (mut functions, mut exponents) = (vec![], vec![]);
    for n in &nodes {
        let Node::Func(g, a) = n.node() else { continue };
        if !is_periodic(*g) && *g != Func::Exp {
            continue;
        }
        let circular = is_circular(*g);
        let mut argument = c.expand(&a[0]).ok()?;
        let mut algebraic = vec![];
        for v in &inverses {
            if !has(&argument, &v.function) {
                continue;
            }
            let own = std::slice::from_ref(&v.function);
            let (rest, multiple) = c.as_independent(&argument, own, Some(true));
            let k = c.div_(&multiple, &v.function);
            let Some(Number::Integer(n)) = k.as_number() else {
                return None;
            };
            let short = n.to_i64().is_some_and(|n| n.abs() <= LARGEST_MULTIPLE);
            if circular != v.circular || !short {
                return None;
            }
            algebraic.push(c.pow_(&v.symbol, &k));
            argument = rest;
        }
        if circular {
            argument = c.mul_(vec![i.clone(), argument]);
        }
        exponents.push(parts(c, &argument)?);
        functions.push(Rewriting {
            node: n.clone(),
            function: *g,
            algebraic,
        });
    }
    let table = variables(c, &exponents, x)?;
    for part in exponents.iter().flatten() {
        if power_of(c, part, &table)?.0.abs() > LARGEST_MULTIPLE {
            return None;
        }
    }
    let mut replaced: ExprMap<Expr> = ExprMap::default();
    let two = c.int(2);
    let with_i = |e: &Expr| c.mul_(vec![i.clone(), e.clone()]);
    for (mut g, parts) in functions.into_iter().zip(&exponents) {
        g.algebraic.push(product(c, parts, &table, |v| v.has_x)?);
        let w = c.mul_(g.algebraic);
        let back = c.pow_(&w, &c.int(-1));
        let (sum, difference) = (c.add2_(&w, &back), c.sub_(&w, &back));
        let new = match g.function {
            Func::Exp => w,
            Func::Sin => c.div_(&difference, &with_i(&two)),
            Func::Cos | Func::Cosh => c.div_(&sum, &two),
            Func::Tan => c.div_(&difference, &with_i(&sum)),
            Func::Cot => c.div_(&with_i(&sum), &difference),
            Func::Sec | Func::Sech => c.div_(&two, &sum),
            Func::Csc => c.div_(&with_i(&two), &difference),
            Func::Sinh => c.div_(&difference, &two),
            Func::Tanh => c.div_(&difference, &sum),
            Func::Coth => c.div_(&sum, &difference),
            _ => c.div_(&two, &difference),
        };
        replaced.insert(g.node, new);
    }
    let mut integrand = c.xreplace_one(f, &replaced);
    for v in &inverses {
        integrand = without_symbol(c, &integrand, v)?;
        let (symbol, argument) = v.argument.clone();
        let mut back: ExprMap<Expr> = ExprMap::default();
        back.insert(symbol, argument);
        integrand = c.xreplace_one(&c.cancel(&integrand, &[]).ok()?, &back);
    }
    let integrand = c.cancel(&integrand, &[]).ok()?;
    if crate::build::take_pending_error().is_some() || crate::undefined(&integrand) {
        return None;
    }
    let constants = table.into_iter().filter(|v| !v.has_x).collect();
    Some(Rewritten {
        integrand,
        constants,
    })
}

/// `e` without an inverse function's symbol, if the relation for its square
/// cancels it.
fn without_symbol(c: &Context, e: &Expr, v: &Inverse) -> Option<Expr> {
    let cancel = |e: Expr| c.cancel(&e, &[]).ok();
    let (n, d) = c.as_numer_denom(&c.cancel(e, &[]).ok()?);
    // The polynomial as a + b*w.
    let reduced = |p: &Expr| -> Option<[Expr; 2]> {
        let p = P::poly(c, p, std::slice::from_ref(&v.symbol)).ok()?;
        let mut terms = P::terms(c, &p);
        terms.sort_by_key(|(n, _)| n[0]);
        let (mut at, mut a, mut b) = (0, c.one(), c.zero());
        let (mut constants, mut linears) = (vec![], vec![]);
        for (n, k) in terms {
            while at < n[0] {
                let next = c.add2_(&a, &c.mul_(vec![b.clone(), v.linear.clone()]));
                a = cancel(c.mul_(vec![b, v.constant.clone()]))?;
                b = cancel(next)?;
                at += 1;
            }
            constants.push(c.mul_(vec![k.clone(), a.clone()]));
            linears.push(c.mul_(vec![k, b.clone()]));
        }
        Some([cancel(c.add_(constants))?, cancel(c.add_(linears))?])
    };
    let ([a, b], [p, q]) = (reduced(&n)?, reduced(&d)?);
    let crossed = c.sub_(
        &c.mul_(vec![a.clone(), q.clone()]),
        &c.mul_(vec![b.clone(), p.clone()]),
    );
    if !cancel(crossed)?.is_zero() {
        return None;
    }
    Some(if p.is_zero() {
        c.div_(&b, &q)
    } else {
        c.div_(&a, &p)
    })
}
