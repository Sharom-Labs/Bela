//! Whether an algebraic number is zero, decided by a lower bound for those
//! that are not (Burnikel, Funke, Mehlhorn, Schirra, and Schmitt, "A
//! separation bound for real algebraic expressions", 2001).
//!
//! Every number built from integers by arithmetic and roots is `U/L` with
//! algebraic integers `U` and `L`. If all conjugates of `U` are at most `u`,
//! those of `L` at most `l`, and the degree of `U` is at most `D`, then a
//! number other than zero is at least `1/(u**(D - 1)*l)`: the product of the
//! conjugates of `U` is an integer. An enclosure below that is a proof of zero.
use std::collections::{HashMap, HashSet};

use bela_ball::{Ball, ComplexBall as C, Dyadic, Precision};
use bela_core::{Expr, Func, Node, Number, Special};

/// The largest precision, in bits, that a proof may need.
const MAX_BITS: f64 = 5_000.0;
/// The same for a question about a fact, which constructors ask.
const FACT_BITS: f64 = 1_000.0;
/// The precisions at which a number is tried that may not be zero.
const TRIED: [f64; 3] = [64.0, 256.0, 1024.0];
const MAX_NODES: usize = 600;

/// Binary logarithms of the bounds `u` and `l`.
#[derive(Clone, Copy)]
struct Bound {
    u: f64,
    l: f64,
}

impl Bound {
    fn integer(n: &bela_core::number::Integer) -> Self {
        let size = n.to_f64().abs();
        Self {
            // Rounded up, with an error far below what is added at the end.
            u: if size == 0.0 {
                0.0
            } else if size < 1e300 {
                size.log2()
            } else {
                n.bit_length() as f64
            },
            l: 0.0,
        }
    }
    fn inverse(self) -> Self {
        Self {
            u: self.l,
            l: self.u,
        }
    }
    fn times(self, b: Self) -> Self {
        Self {
            u: self.u + b.u,
            l: self.l + b.l,
        }
    }
    fn plus(self, b: Self) -> Self {
        Self {
            u: (self.u + b.l).max(self.l + b.u) + 1.0,
            l: self.l + b.l,
        }
    }
    fn power(self, p: &bela_core::number::Integer, q: f64) -> Option<Self> {
        let p = p.to_i64()?;
        let base = if p < 0 { self.inverse() } else { self };
        let (u, l) = (
            base.u * p.unsigned_abs() as f64,
            base.l * p.unsigned_abs() as f64,
        );
        // (U/L)**(1/q) is (U*L**(q-1))**(1/q)/L or U/(U**(q-1)*L)**(1/q).
        Some(if u >= l {
            Self {
                u: (u + (q - 1.0) * l) / q,
                l,
            }
        } else {
            Self {
                u,
                l: ((q - 1.0) * u + l) / q,
            }
        })
    }
}

/// Something adjoined to the rational numbers. Two different roots must never
/// be equal here: they would count as one, and the bound be too small.
#[derive(Clone, PartialEq, Eq, Hash)]
enum Generator {
    ImaginaryUnit,
    /// A root of the expression.
    Root(Expr),
    /// The absolute value of the expression, a root of its square.
    Abs(Expr),
    /// A root of `exp(I*angle)`.
    Phase(Expr),
}

/// What was adjoined to the rational numbers, with its degree, and whether it
/// is the conjugate instead.
type Adjoined = HashSet<(Generator, i64, bool)>;
const IMAGINARY_UNIT: (Generator, i64, bool) = (Generator::ImaginaryUnit, 2, false);

fn rational(e: &Expr) -> Option<(bela_core::number::Integer, i64)> {
    let (p, q) = match e.as_number()? {
        n @ (Number::Integer(_) | Number::Rational(_)) => n.as_fraction()?,
        _ => return None,
    };
    Some((p, q.to_i64()?))
}

/// The rational factor and the rest of a product.
fn split_rational(e: &Expr) -> Option<((bela_core::number::Integer, i64), Expr)> {
    let one = || (bela_core::number::Integer::from(1), 1);
    match e.node() {
        Node::Mul(a) => match a.as_ref() {
            [c, rest] if rational(c).is_some() => Some((rational(c)?, rest.clone())),
            _ => None,
        },
        _ => Some((one(), e.clone())),
    }
}

/// `angle` of the exponent `I*angle`.
fn angle(exponent: &Expr) -> Option<Expr> {
    let c = exponent.context();
    let terms = match exponent.node() {
        Node::Add(terms) => &terms[..],
        _ => std::slice::from_ref(exponent),
    };
    let is_i = |e: &Expr| matches!(e.node(), Node::Special(Special::ImaginaryUnit));
    let mut angles = vec![];
    for term in terms {
        let Node::Mul(factors) = term.node() else {
            return None;
        };
        let rest: Vec<Expr> = factors.iter().filter(|e| !is_i(e)).cloned().collect();
        if rest.len() + 1 != factors.len() {
            return None;
        }
        angles.push(c.mul_(rest));
    }
    Some(c.add_(angles))
}

/// Where a number is, as far as the way it is written shows.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Place {
    Plane,
    Line,
    /// Zero or positive.
    Ray,
}

struct Bounds {
    of: HashMap<Expr, (Bound, Adjoined)>,
    places: HashMap<Expr, Place>,
}

impl Bounds {
    fn get(&self, e: &Expr) -> Option<&(Bound, Adjoined)> {
        self.of.get(e)
    }

    fn place(&self, e: &Expr) -> Place {
        self.places.get(e).copied().unwrap_or(Place::Plane)
    }

    /// Whether every term of an angle is real.
    fn is_real_angle(&self, angle: &Expr) -> bool {
        let terms = match angle.node() {
            Node::Add(terms) => &terms[..],
            _ => std::slice::from_ref(angle),
        };
        terms.iter().all(|term| {
            split_rational(term).is_some_and(|(_, rest)| match rest.node() {
                Node::Special(Special::Pi) => true,
                Node::Func(Func::Atan, a) => self.place(&a[0]) >= Place::Line,
                _ => false,
            })
        })
    }

    /// Where `e` is, given the places of its arguments.
    fn placed(&self, e: &Expr) -> Place {
        let least = |a: &[Expr]| a.iter().map(|e| self.place(e)).min();
        match e.node() {
            Node::Number(n) if n.is_negative() => Place::Line,
            Node::Number(Number::Integer(_) | Number::Rational(_)) => Place::Ray,
            Node::Add(a) | Node::Mul(a) => least(a).unwrap_or(Place::Plane),
            Node::Pow([base, exponent]) => match (self.place(base), rational(exponent)) {
                (Place::Ray, Some(_)) => Place::Ray,
                (Place::Line, Some((n, 1))) if n.is_even() => Place::Ray,
                (Place::Line, Some((_, 1))) => Place::Line,
                _ => Place::Plane,
            },
            Node::Func(Func::Abs, _) => Place::Ray,
            Node::Func(Func::Re | Func::Im, _) => Place::Line,
            Node::Func(Func::Sin | Func::Cos | Func::Tan, a) if self.is_real_angle(&a[0]) => {
                Place::Line
            }
            _ => Place::Plane,
        }
    }

    /// Whether what was adjoined contains its conjugate: a real root, or a
    /// number `exp(I*t)` with a real `t`, of which the conjugate is the inverse.
    fn is_closed(&self, what: &Generator) -> bool {
        match what {
            Generator::ImaginaryUnit | Generator::Abs(_) => true,
            Generator::Root(base) => self.place(base) == Place::Ray,
            Generator::Phase(angle) => self.is_real_angle(angle),
        }
    }

    /// What `adjoined` generates, with the imaginary unit and all conjugates.
    fn with_conjugates(&self, adjoined: &Adjoined) -> Adjoined {
        let copies = adjoined
            .iter()
            .filter(|(what, _, _)| !self.is_closed(what))
            .map(|(what, k, conjugate)| (what.clone(), *k, !conjugate));
        let mut all: Adjoined = adjoined.iter().cloned().chain(copies).collect();
        all.insert(IMAGINARY_UNIT);
        all
    }

    /// The bounds of `exp(I*angle)` and of its inverse.
    fn phase(&self, angle: &Expr) -> Option<(Bound, Bound, Adjoined)> {
        let terms = match angle.node() {
            Node::Add(terms) => &terms[..],
            _ => std::slice::from_ref(angle),
        };
        let one = Bound { u: 0.0, l: 0.0 };
        let (mut phase, mut inverse) = (one, one);
        let mut adjoined: Adjoined = [IMAGINARY_UNIT].into_iter().collect();
        for term in terms {
            let ((p, q), rest) = split_rational(term)?;
            let (base, roots) = match rest.node() {
                Node::Special(Special::Pi) => (one, 1),
                // exp(2*I*atan(a)) = (1 + I*a)/(1 - I*a)
                Node::Func(Func::Atan, a) => {
                    let (a, more) = self.get(&a[0])?;
                    adjoined.extend(more.iter().cloned());
                    let part = one.plus(*a);
                    (part.times(part.inverse()), 2)
                }
                // exp(I*acos(a)) = a + I*sqrt(1 - a**2), and nearly so for asin.
                Node::Func(Func::Acos | Func::Asin, a) => {
                    let (b, more) = self.get(&a[0])?;
                    adjoined.extend(more.iter().cloned());
                    let square = one.plus(b.times(*b));
                    (b.plus(square.power(&1.into(), 2.0)?), 1)
                }
                _ => return None,
            };
            let k = q.checked_mul(roots)?;
            // The numerator of a root of unity is one.
            if let Node::Special(Special::Pi) = rest.node() {
                adjoined.insert((Generator::Phase(rest.clone()), q.checked_mul(2)?, false));
                continue;
            }
            // The square root in the second case has a degree, too.
            let degree = if roots == 1 { k.checked_mul(2)? } else { k };
            adjoined.insert((Generator::Phase(rest.clone()), degree, false));
            phase = phase.times(base.power(&p, k as f64)?);
            inverse = inverse.times(base.inverse().power(&p, k as f64)?);
        }
        Some((phase, inverse, adjoined))
    }

    fn add(&mut self, e: &Expr) -> Option<()> {
        let mut adjoined = Adjoined::new();
        let mut of = |e: &Expr| -> Option<Bound> {
            let (b, more) = self.of.get(e)?;
            adjoined.extend(more.iter().cloned());
            Some(*b)
        };
        let bound = match e.node() {
            Node::Number(n @ (Number::Integer(_) | Number::Rational(_))) => {
                let (p, q) = n.as_fraction()?;
                Bound::integer(&p).times(Bound::integer(&q).inverse())
            }
            Node::Special(Special::ImaginaryUnit) => {
                adjoined.insert(IMAGINARY_UNIT);
                Bound { u: 0.0, l: 0.0 }
            }
            Node::Add(a) => {
                let mut sum = of(&a[0])?;
                for t in &a[1..] {
                    sum = sum.plus(of(t)?);
                }
                sum
            }
            Node::Mul(a) => {
                let mut product = of(&a[0])?;
                for t in &a[1..] {
                    product = product.times(of(t)?);
                }
                product
            }
            Node::Pow([base, exponent]) => {
                let (p, q) = rational(exponent)?;
                let b = of(base)?;
                if q > 1 {
                    adjoined.insert((Generator::Root(base.clone()), q, false));
                }
                b.power(&p, q as f64)?
            }
            Node::Func(f @ (Func::Sin | Func::Cos | Func::Tan), a) => {
                let (phase, inverse, more) = self.phase(&a[0])?;
                adjoined = more;
                let two = Bound { u: 1.0, l: 0.0 };
                let sum = phase.plus(inverse);
                if *f == Func::Tan {
                    sum.times(sum.inverse())
                } else {
                    sum.times(two.inverse())
                }
            }
            Node::Func(Func::Exp, a) => {
                let (phase, _, more) = self.phase(&angle(&a[0])?)?;
                adjoined = more;
                phase
            }
            Node::Func(f @ (Func::Re | Func::Im | Func::Conjugate | Func::Abs), a) => {
                let b = of(&a[0])?;
                adjoined = self.with_conjugates(&adjoined);
                match f {
                    Func::Conjugate => b,
                    Func::Abs => {
                        adjoined.insert((Generator::Abs(a[0].clone()), 2, false));
                        b.times(b).power(&1.into(), 2.0)?
                    }
                    _ => b.plus(b).times(Bound { u: 0.0, l: 1.0 }),
                }
            }
            _ => return None,
        };
        self.of.insert(e.clone(), (bound, adjoined));
        Some(())
    }

    /// The binary logarithm of the inverse of the smallest absolute value that
    /// `e` can have without being zero, and the same for its imaginary part.
    fn separation(&self, e: &Expr) -> Option<(f64, f64)> {
        let (b, adjoined) = self.get(e)?;
        let degree = |of: &Adjoined| of.iter().map(|(_, k, _)| *k as f64).product::<f64>();
        let bits = |b: Bound, degree: f64| (degree - 1.0) * b.u.max(0.0) + b.l + 2.0;
        let imaginary = b.plus(*b).times(Bound { u: 0.0, l: 1.0 });
        let with_conjugates = degree(&self.with_conjugates(adjoined));
        Some((bits(*b, degree(adjoined)), bits(imaginary, with_conjugates)))
    }
}

/// Why there is no value yet.
enum Stop {
    /// More bits can settle it.
    Bits(f64),
    Never,
}

impl From<bela_ball::Error> for Stop {
    fn from(_: bela_ball::Error) -> Self {
        Self::Never
    }
}

fn below(ball: &Ball, bits: f64) -> Result<bool, Stop> {
    let bound = Dyadic::new(1.into(), -(bits.ceil() as i64))?;
    let (low, high) = ball.bounds()?;
    let zero = Dyadic::integer(0)?;
    Ok(high.compare(&bound)?.is_lt() && low.compare(&zero.sub(&bound)?)?.is_gt())
}

fn excludes_zero(ball: &Ball) -> Result<bool, Stop> {
    let (low, high) = ball.bounds()?;
    let zero = Dyadic::integer(0)?;
    Ok(low.compare(&zero)?.is_gt() || high.compare(&zero)?.is_lt())
}

/// The value `v` of `e`, which is zero if it is below its bound.
fn is_zero(v: &C, separation: f64) -> Result<Option<bool>, Stop> {
    if excludes_zero(&v.re)? || excludes_zero(&v.im)? {
        return Ok(Some(false));
    }
    // Either part is at most the absolute value.
    Ok((below(&v.re, separation + 1.0)? && below(&v.im, separation + 1.0)?).then_some(true))
}

/// The value of a root, also of a negative number or of a hidden zero.
fn root(
    bounds: &Bounds,
    base: &Expr,
    value: &C,
    exponent: (i64, i64),
    bits: f64,
    p: Precision,
) -> Result<C, Stop> {
    let degree = u32::try_from(exponent.1).map_err(|_| Stop::Never)?;
    if let Ok(root) = value.root(degree, p) {
        return Ok(root.pow_integer(exponent.0, p)?);
    }
    let (separation, imaginary) = bounds.separation(base).ok_or(Stop::Never)?;
    let need = |more: f64| {
        if more + 64.0 > bits {
            Stop::Bits(more + 128.0)
        } else {
            Stop::Never
        }
    };
    match is_zero(value, separation)? {
        Some(true) if exponent.0 > 0 => return Ok(C::integer(0)?),
        Some(true) => return Err(Stop::Never),
        Some(false) => {}
        None => return Err(need(separation)),
    }
    if excludes_zero(&value.im)? {
        return Err(Stop::Never);
    }
    let exact = value.im.is_exact() && value.im.midpoint().is_zero();
    if !exact && !below(&value.im, imaginary + 1.0)? {
        return Err(need(imaginary));
    }
    // A negative number, on the cut.
    let root = C::root_of_negative(&value.re, degree, p)?;
    Ok(root.pow_integer(exponent.0, p)?)
}

/// `exp(I*angle)` for a rational multiple of pi: a power of a root of -1.
fn root_of_unity(angle: &Expr, p: Precision) -> Result<Option<C>, Stop> {
    let turn = match split_rational(angle) {
        Some((turn, rest)) if matches!(rest.node(), Node::Special(Special::Pi)) => turn,
        _ => return Ok(None),
    };
    let (Some(n), Ok(degree)) = (turn.0.to_i64(), u32::try_from(turn.1)) else {
        return Ok(None);
    };
    let n = n.rem_euclid(2 * i64::from(degree));
    let minus_one = Ball::integer(-1)?;
    let root = match degree {
        1 => C::real(minus_one)?,
        _ => C::root_of_negative(&minus_one, degree, p)?,
    };
    Ok(Some(root.pow_integer(n, p)?))
}

fn value(nodes: &[Expr], bounds: &Bounds, bits: f64) -> Result<C, Stop> {
    let p = Precision::new(bits.ceil() as u32)?;
    let mut values: HashMap<&Expr, C> = HashMap::new();
    for e in nodes {
        // About the cost of an elementary function.
        bela_par::work::charge_with(|| {
            let words = 1 + bits as usize / 64;
            8 * words * words
        });
        if bela_par::work::stop_now() {
            return Err(Stop::Never);
        }
        let get = |e: &Expr| values.get(e).ok_or(Stop::Never);
        let v = match e.node() {
            Node::Number(n) => {
                let (a, b) = n.as_fraction().ok_or(Stop::Never)?;
                C::real(Ball::rational(a.to_big().into(), b.to_big().into(), p)?)?
            }
            Node::Special(Special::ImaginaryUnit) => C::i()?,
            Node::Special(Special::Pi) => C::real(Ball::pi(p)?)?,
            Node::Add(a) => {
                let mut sum = C::integer(0)?;
                for t in a {
                    sum = sum.add(get(t)?, p)?;
                }
                sum
            }
            Node::Mul(a) => {
                let mut product = C::integer(1)?;
                for t in a {
                    product = product.mul(get(t)?, p)?;
                }
                product
            }
            Node::Pow([base, exponent]) => {
                let (n, q) = rational(exponent).ok_or(Stop::Never)?;
                let n = n.to_i64().ok_or(Stop::Never)?;
                if q == 1 {
                    get(base)?.pow_integer(n, p)?
                } else {
                    root(bounds, base, get(base)?, (n, q), bits, p)?
                }
            }
            Node::Func(f, a) => {
                let x = get(&a[0])?;
                let turned = match f {
                    Func::Sin | Func::Cos => root_of_unity(&a[0], p)?,
                    Func::Exp => match angle(&a[0]) {
                        Some(angle) => root_of_unity(&angle, p)?,
                        None => None,
                    },
                    _ => None,
                };
                match f {
                    Func::Exp if let Some(z) = turned => z,
                    Func::Cos if let Some(z) = turned => C::real(z.re)?,
                    Func::Sin if let Some(z) = turned => C::real(z.im)?,
                    Func::Sin => x.sin(p)?,
                    Func::Cos => x.cos(p)?,
                    Func::Tan => x.sin(p)?.div(&x.cos(p)?, p)?,
                    Func::Exp => x.exp(p)?,
                    Func::Atan => x.atan(p)?,
                    Func::Acos => x.acos(p)?,
                    Func::Asin => x.asin(p)?,
                    Func::Re => C::real(x.re.clone())?,
                    Func::Im => C::real(x.im.clone())?,
                    Func::Conjugate => x.conj(),
                    Func::Abs => C::real(x.abs(p)?)?,
                    _ => return Err(Stop::Never),
                }
            }
            _ => return Err(Stop::Never),
        };
        values.insert(e, v);
    }
    values.remove(&nodes[nodes.len() - 1]).ok_or(Stop::Never)
}

/// Whether the algebraic number `e`, written with roots, sines of rational
/// multiples of pi and the like, is zero. `Err` for other expressions, and
/// `Ok(None)` when a proof needs too many digits.
pub fn algebraic_zero(e: &Expr) -> std::result::Result<Option<bool>, ()> {
    let nodes = bela_core::traverse::post_order(std::slice::from_ref(e));
    if nodes.last() != Some(e) || nodes.len() > MAX_NODES {
        return Err(());
    }
    let mut bounds = Bounds {
        of: HashMap::new(),
        places: HashMap::new(),
    };
    for n in &nodes {
        let place = bounds.placed(n);
        bounds.places.insert(n.clone(), place);
        // An angle has no bounds of its own, but may be used in a sine.
        let _ = bounds.add(n);
    }
    let (separation, _) = bounds.separation(e).ok_or(())?;
    let most = if bela_core::ext::certified_sign::asked_for_a_fact() {
        FACT_BITS
    } else {
        MAX_BITS
    };
    // A number that is not zero shows it long before.
    let mut tried = TRIED.iter().filter(|bits| **bits < separation + 128.0);
    let mut next = || tried.next().copied().unwrap_or(separation + 128.0);
    let mut bits = next();
    loop {
        if !(bits <= most) {
            return Ok(None);
        }
        match value(&nodes, &bounds, bits) {
            Ok(v) => match is_zero(&v, separation).map_err(|_| ())? {
                Some(zero) => return Ok(Some(zero)),
                None => bits = next().max(1.5 * bits),
            },
            Err(Stop::Bits(more)) if more > bits => bits = more,
            Err(_) => return Err(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bela_core::Context;

    fn root(c: &Context, e: &Expr, q: i64) -> Expr {
        c.pow_(e, &c.rational(1, q).unwrap())
    }

    /// Its value isn't real, though a proof for one that is would take more
    /// bits than there may be.
    #[test]
    fn a_number_that_is_not_zero_shows_it_at_once() {
        let c = Context::new();
        let part = |n, i| c.mul_(vec![c.rational(n, 13).unwrap(), i]);
        let z = c.add_(vec![part(5, c.int(1)), part(4, c.imaginary_unit())]);
        let e = c.pow_(&z, &c.rational(27, 1009).unwrap());
        let im = c.intern(Node::Func(Func::Im, vec![e].into()));
        let (zero, used) = bela_par::work::limited(100_000, || algebraic_zero(&im));
        assert_eq!(zero, Ok(Some(false)));
        assert!(used.is_some());
        let (_, used) = bela_par::work::limited(10, || algebraic_zero(&im));
        assert!(used.is_none());
    }

    #[test]
    fn exponentials_of_angles() {
        // exp(I*asin(38/11)) is imaginary, and exp(I*atan(3/4)) = (4 + 3*I)/5.
        let c = Context::new();
        let i = c.imaginary_unit();
        let turned = |f: Func, n, d| {
            let angle = c.func_(f, vec![c.rational(n, d).unwrap()]);
            c.func_(Func::Exp, vec![c.mul_(vec![i.clone(), angle])])
        };
        let e = turned(Func::Asin, 38, 11);
        let re = c.intern(Node::Func(Func::Re, vec![e].into()));
        assert_eq!(algebraic_zero(&re), Ok(Some(true)));
        let e = turned(Func::Atan, 3, 4);
        let part = |n| c.rational(n, 5).unwrap();
        let sum = c.add_(vec![e.clone(), part(-4), c.mul_(vec![part(-3), i.clone()])]);
        assert_eq!(algebraic_zero(&sum), Ok(Some(true)));
        let sum = c.add_(vec![e, part(-4), c.mul_(vec![part(-2), i])]);
        assert_eq!(algebraic_zero(&sum), Ok(Some(false)));
    }

    #[test]
    fn roots_of_unity() {
        let c = Context::new();
        let turn = |n, d| c.mul_(vec![c.rational(n, d).unwrap(), c.pi()]);
        let raw = |f, x: Expr| c.intern(Node::Func(f, vec![x].into()));
        // exp(I*t) = cos(t) + I*sin(t), also for turns beyond a full one.
        for (n, d) in [(1, 7), (-3, 7), (9, 5), (-23, 9), (5, 1), (1, 2), (17, 2)] {
            let power = raw(Func::Exp, c.mul_(vec![c.imaginary_unit(), turn(n, d)]));
            let sine = c.mul_(vec![c.imaginary_unit(), raw(Func::Sin, turn(n, d))]);
            let terms = vec![power, c.neg_(&raw(Func::Cos, turn(n, d))), c.neg_(&sine)];
            assert_eq!(algebraic_zero(&c.add_(terms)), Ok(Some(true)), "{n}/{d}");
        }
        // cos(2*pi/5) = (sqrt(5) - 1)/4, and cos(4*pi/5) is negative.
        let four_cos = |n| c.mul_(vec![c.int(4), raw(Func::Cos, turn(n, 5))]);
        let root = root(&c, &c.int(5), 2);
        let zero = c.add_(vec![four_cos(2), c.neg_(&root), c.one()]);
        assert_eq!(algebraic_zero(&zero), Ok(Some(true)));
        let other = c.add_(vec![four_cos(4), root.clone(), c.one()]);
        assert_eq!(algebraic_zero(&other), Ok(Some(true)));
        let wrong = c.add_(vec![four_cos(4), c.neg_(&root), c.one()]);
        assert_eq!(algebraic_zero(&wrong), Ok(Some(false)));
    }

    #[test]
    fn nested_roots() {
        let c = Context::new();
        // sqrt(5 + 2*sqrt(6)) = sqrt(2) + sqrt(3)
        let two = root(&c, &c.int(2), 2);
        let three = root(&c, &c.int(3), 2);
        let six = root(&c, &c.int(6), 2);
        let nested = root(&c, &c.add_(vec![c.int(5), c.mul_(vec![c.int(2), six])]), 2);
        let zero = c.add_(vec![nested, c.neg_(&two), c.neg_(&three)]);
        assert_eq!(algebraic_zero(&zero), Ok(Some(true)));
        let tiny = c.pow_(&c.int(10), &c.int(-200));
        assert_eq!(algebraic_zero(&c.add_(vec![zero, tiny])), Ok(Some(false)));
    }

    #[test]
    fn roots_of_negative_numbers_and_of_hidden_zeros() {
        let c = Context::new();
        let two = root(&c, &c.int(2), 2);
        let square = c.pow_(&c.add_(vec![c.one(), two.clone()]), &c.int(2));
        let hidden = c.add_(vec![
            square,
            c.int(-3),
            c.mul_(vec![c.int(-2), two.clone()]),
        ]);
        assert_eq!(algebraic_zero(&root(&c, &hidden, 2)), Ok(Some(true)));
        // The principal cube root of a negative number is not real.
        let negative = c.add_(vec![c.one(), c.neg_(&two)]);
        let cube = c.pow_(&negative, &c.int(3));
        let difference = c.add_(vec![root(&c, &cube, 3), c.neg_(&negative)]);
        assert_eq!(algebraic_zero(&difference), Ok(Some(false)));
    }

    #[test]
    fn trigonometric_form_of_a_cubic_root() {
        let c = Context::new();
        // With x = 2*cos(t), x**3 - 3*x = 2*cos(3*t).
        let angle = c.func_(
            Func::Atan,
            vec![c.mul_(vec![c.rational(1, 5).unwrap(), root(&c, &c.int(11), 2)])],
        );
        let third = c.mul_(vec![c.rational(1, 3).unwrap(), angle.clone()]);
        let x = c.mul_(vec![c.int(2), c.func_(Func::Cos, vec![third])]);
        // cos(atan(sqrt(11)/5)) = 5/6
        let zero = c.add_(vec![
            c.pow_(&x, &c.int(3)),
            c.mul_(vec![c.int(-3), x]),
            c.rational(-5, 3).unwrap(),
        ]);
        assert_eq!(algebraic_zero(&zero), Ok(Some(true)));
    }

    #[test]
    fn parts_and_size_of_a_cubic_root() {
        let c = Context::new();
        // Cardano's formula for the root 2 of x**3 - 7*x + 6.
        let i = c.imaginary_unit();
        let radical = c.mul_(vec![c.rational(10, 9).unwrap(), root(&c, &c.int(3), 2), i]);
        let u = root(&c, &c.add_(vec![c.int(-3), radical]), 3);
        let other = c.div_(&c.rational(7, 3).unwrap(), &u);
        let x = c.add_(vec![u, other]);
        let part = |f: Func| c.intern(Node::Func(f, Box::new([x.clone()])));
        assert_eq!(algebraic_zero(&part(Func::Im)), Ok(Some(true)));
        assert_eq!(algebraic_zero(&part(Func::Re)), Ok(Some(false)));
        for f in [Func::Re, Func::Abs] {
            assert_eq!(algebraic_zero(&c.sub_(&part(f), &c.int(2))), Ok(Some(true)));
            assert_eq!(
                algebraic_zero(&c.sub_(&part(f), &c.int(3))),
                Ok(Some(false))
            );
        }
    }

    #[test]
    fn absolute_values_and_their_roots_are_different_generators() {
        let c = Context::new();
        // A combination of the powers of 5**(1/4) and 13**(1/4) near -2.7e-226.
        let coefficients: [i64; 16] = [
            -153483694053939,
            -147689370320968,
            19163805386328,
            204343322974297,
            414812401664864,
            -227400806955274,
            240860477792955,
            -382164617620246,
            -368700274535374,
            593910248110831,
            -41345837973071,
            -4488664365110,
            -337854192369843,
            -267623734972003,
            128492828853828,
            69440663072150,
        ];
        let i = c.imaginary_unit();
        let fourth_root = |n: i64, m: i64| {
            let z = c.add_(vec![c.int(n), c.mul_(vec![c.int(m), i.clone()])]);
            root(&c, &c.intern(Node::Func(Func::Abs, Box::new([z]))), 2)
        };
        let (a, b) = (fourth_root(1, 2), fourth_root(2, 3));
        let terms = coefficients.iter().zip(0..).map(|(k, n)| {
            let (p, q) = (c.pow_(&a, &c.int(n / 4)), c.pow_(&b, &c.int(n % 4)));
            c.mul_(vec![c.int(*k), p, q])
        });
        assert_eq!(algebraic_zero(&c.add_(terms.collect())), Ok(Some(false)));
    }

    #[test]
    fn transcendental_numbers_are_left_alone() {
        let c = Context::new();
        assert_eq!(algebraic_zero(&c.sub_(&c.pi(), &c.int(3))), Err(()));
    }
}
