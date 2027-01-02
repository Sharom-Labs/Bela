//! An antiderivative followed along the interval of integration.
//!
//! `F(b) - F(a)` is the integral only when `F` is continuous in between.
//! `log(u(x))`, `u(x)**p`, `atan(u(x))` and `atanh(u(x))` jump where `u(x)`
//! crosses the branch cut, although the integrand can be smooth there:
//! `integrate(1/(2 + I*cos(x)), (x, 0, 2*pi))` has logarithms whose argument
//! winds around the origin, and `F(2*pi) - F(0)` is 0.
//!
//! Along a path that stays away from zeros and poles each such function has
//! a continuous version, which is the principal one with `2*I*pi*k` added to
//! the logarithm, for one integer `k` at each end. Since `F' = f` is an
//! identity between analytic functions, it holds for the continuous version
//! as well, as long as `f` itself stays on its principal branch. The
//! integers are found with rectangle arithmetic that encloses `u(x)` over
//! whole subintervals ([`bela_ball_eval`]), so they are proved, not sampled;
//! the answer is then exact: the symbolic `F` with those multiples added.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_ball_eval::{Ball, ComplexBall, Dyadic, evaluate_complex_at};
use bela_polytools::prelude::RootsumContext as _;

use super::super::has;
use crate::assume::facts;
use crate::error::Result;
use crate::expr::{Compound, Context, Expr, Func, Node};
use crate::hash::ExprMap;
use crate::traverse::post_order;

const BITS: u32 = 80;
/// The most subintervals examined before giving up.
const MAX_BOXES: usize = 2000;
/// The most halvings of one subinterval.
const MAX_DEPTH: u32 = 40;

/// What is known about the antiderivative on the interval.
pub(crate) enum Continuation {
    /// Every function with a branch cut has a real argument on the interval,
    /// so it can only be discontinuous at a zero or pole.
    Real,
    /// `(left, right, p, q)`: on each piece `(p, q)` the integral is
    /// `right` at `q` minus `left` at `p`.
    Pieces(Vec<(Expr, Expr, Expr, Expr)>),
    /// The argument of a function with a branch cut could not be followed.
    Unknown,
    /// The integrand may cross a branch cut of its own, and the
    /// antiderivative can't be continued past it.
    Crossing,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Log,
    Pow,
    Atan,
    Atanh,
}

/// A function with a branch cut whose argument depends on `x`.
struct CutNode {
    kind: Kind,
    /// The expressions whose angle is followed (two for `atan`, `atanh`),
    /// with the earlier cut nodes in them replaced by their symbols.
    angles: Vec<Expr>,
    /// The exponent of a power.
    power: Option<Expr>,
    symbol: Expr,
    original: Expr,
    /// The argument is real for real `x`: no crossing, whatever its sign.
    real: bool,
}

/// The sector of each followed argument of each node.
type Sectors = Vec<Vec<i64>>;

/// A dense set of directions to rotate an argument by: `m*pi/4`.
fn direction(m: i64) -> (i64, i64) {
    [
        (1, 0),
        (1, 1),
        (0, 1),
        (-1, 1),
        (-1, 0),
        (-1, -1),
        (0, -1),
        (1, -1),
    ][m.rem_euclid(8) as usize]
}

fn midpoint(b: &Ball) -> f64 {
    b.midpoint().round_f64()
}

fn exact_zero(b: &Ball) -> bool {
    b.is_exact() && b.midpoint().is_zero()
}

/// Whether every point of `b` is positive.
fn positive(b: &Ball) -> bool {
    bela_ball_eval::ball_sign(b) == Ok(bela_ball_eval::Sign::Positive)
}

/// The logarithm of the points of `u` that is continuous on it, with the
/// direction `m*pi/4` (`m` any integer) within a quarter turn of them all.
struct Sector {
    m: i64,
    log_abs: Ball,
    angle: Ball,
}

struct Follower<'a> {
    nodes: &'a [CutNode],
    x: &'a Expr,
    precision: bela_ball::Precision,
}

impl Follower<'_> {
    /// `u` in the half-plane around one of the eight directions, and its
    /// angle from that direction; `None` when no half-plane holds it.
    fn sector(&self, u: &ComplexBall) -> Option<Sector> {
        let p = self.precision;
        let (re, im) = (midpoint(&u.re), midpoint(&u.im));
        let turn = im.atan2(re) / std::f64::consts::FRAC_PI_4;
        if !turn.is_finite() {
            return None;
        }
        let m = turn.round() as i64;
        let (a, b) = direction(m);
        let d = ComplexBall {
            re: Ball::integer(a).ok()?,
            im: Ball::integer(-b).ok()?,
        };
        let v = u.mul(&d, p).ok()?;
        if !positive(&v.re) {
            return None;
        }
        let rotated = v.log(p).ok()?;
        let scale = Ball::integer(a * a + b * b).ok()?;
        let half = Ball::rational(1.into(), 2.into(), p).ok()?;
        let log_abs = rotated
            .re
            .sub(&scale.log(p).ok()?.mul(&half, p).ok()?, p)
            .ok()?;
        Some(Sector {
            m,
            log_abs,
            angle: rotated.im,
        })
    }
    /// `log|u| + I*(m*pi/4 + angle)`.
    fn logarithm(&self, s: &Sector) -> Option<ComplexBall> {
        let p = self.precision;
        let quarter = Ball::pi(p)
            .ok()?
            .mul(&Ball::rational(s.m.into(), 4.into(), p).ok()?, p)
            .ok()?;
        Some(ComplexBall {
            re: s.log_abs.clone(),
            im: quarter.add(&s.angle, p).ok()?,
        })
    }
    /// The value of a power whose real base may be zero in the box: any
    /// direction, at most the largest magnitude.
    fn small_power(&self, u: &ComplexBall, power: &Expr) -> Option<ComplexBall> {
        let p = self.precision;
        let exponent = evaluate_complex_at(power, &[], BITS).ok()?;
        if !exact_zero(&exponent.im) || !positive(&exponent.re) {
            return None;
        }
        let (_, top) = u.re.abs().ok()?.bounds().ok()?;
        if top.is_zero() {
            return ComplexBall::integer(0).ok();
        }
        let largest = Ball::exact(top)
            .log(p)
            .ok()?
            .mul(&exponent.re, p)
            .ok()?
            .exp(p)
            .ok()?
            .bounds()
            .ok()?
            .1;
        let around = Ball::new(Dyadic::integer(0).ok()?, largest).ok()?;
        Some(ComplexBall {
            re: around.clone(),
            im: around,
        })
    }
    /// The angles of every followed argument on the box, nearest to those
    /// of `near` (the sectors of an adjoining box, or none to take the
    /// principal ones), and their values. With `principal`, an argument
    /// must stay off its cut.
    fn step(
        &self,
        t: &Ball,
        near: Option<&[Vec<i64>]>,
        principal: bool,
    ) -> Option<(Sectors, Vec<(Expr, ComplexBall)>)> {
        let p = self.precision;
        let mut bound = vec![(self.x.clone(), ComplexBall::real(t.clone()).ok()?)];
        let mut sectors = Vec::with_capacity(self.nodes.len());
        for (j, node) in self.nodes.iter().enumerate() {
            let mut found = vec![];
            let mut logs = vec![];
            let mut value = None;
            for (i, angle) in node.angles.iter().enumerate() {
                let mut u = evaluate_complex_at(angle, &bound, BITS).ok()?;
                if node.real && node.kind != Kind::Atan {
                    u.im = Ball::integer(0).ok()?;
                }
                let Some(mut s) = self.sector(&u) else {
                    // A real base changes sign without leaving its branch.
                    if node.real && node.kind == Kind::Pow {
                        value = Some(self.small_power(&u, node.power.as_ref()?)?);
                        found.push(0);
                        continue;
                    }
                    return None;
                };
                let on_cut = exact_zero(&u.im) && s.m.rem_euclid(8) == 4;
                if on_cut && node.real && node.kind == Kind::Atanh {
                    return None;
                }
                if principal && !on_cut && u.log(p).is_err() {
                    return None;
                }
                // The angle on the cut is `pi`; one below it starts at `-pi`.
                if on_cut {
                    s.m = 4;
                }
                if !node.real
                    && let Some(near) = near
                {
                    // Both boxes hold the point they share, whose angle is
                    // within a quarter turn of each direction.
                    let gap = near[j][i] - s.m;
                    let turns = (gap + 4).div_euclid(8);
                    if gap.rem_euclid(8) == 4 {
                        return None;
                    }
                    s.m += 8 * turns;
                }
                found.push(s.m);
                logs.push(self.logarithm(&s)?);
            }
            let value = match value {
                Some(v) => v,
                None => match node.kind {
                    Kind::Log => logs.remove(0),
                    Kind::Pow => {
                        let power = evaluate_complex_at(node.power.as_ref()?, &bound, BITS).ok()?;
                        logs[0].mul(&power, p).ok()?.exp(p).ok()?
                    }
                    // (I/2)*(log(1 - I*u) - log(1 + I*u))
                    Kind::Atan => logs[0]
                        .sub(&logs[1], p)
                        .ok()?
                        .mul(&ComplexBall::i().ok()?, p)
                        .ok()?
                        .scale(&Ball::rational(1.into(), 2.into(), p).ok()?, p)
                        .ok()?,
                    // (log(1 + u) - log(1 - u))/2
                    Kind::Atanh => logs[0]
                        .sub(&logs[1], p)
                        .ok()?
                        .scale(&Ball::rational(1.into(), 2.into(), p).ok()?, p)
                        .ok()?,
                },
            };
            bound.push((node.symbol.clone(), value));
            sectors.push(found);
        }
        Some((sectors, bound))
    }
    /// The sectors at `to`, followed from `from` where they are the
    /// principal ones.
    fn follow(&self, from: &Dyadic, to: &Dyadic, principal: bool) -> Option<Vec<Vec<i64>>> {
        let (mut near, _) = self.step(&Ball::exact(from.clone()), None, true)?;
        let two = Dyadic::new(1.into(), -1).ok()?;
        let mut pending = vec![(from.clone(), to.clone(), 0)];
        let mut boxes = 0;
        while let Some((s, t, depth)) = pending.pop() {
            boxes += 1;
            if boxes > MAX_BOXES {
                return None;
            }
            let hull = if s.compare(&t).ok()?.is_le() {
                Ball::from_bounds(s.clone(), t.clone())
            } else {
                Ball::from_bounds(t.clone(), s.clone())
            }
            .ok()?;
            if let Some((next, _)) = self.step(&hull, Some(&near), principal) {
                near = next;
                continue;
            }
            if depth == MAX_DEPTH {
                return None;
            }
            let half = s.add(&t).ok()?;
            let middle = Dyadic::new(
                half.coefficient() * two.coefficient(),
                half.exponent() + two.exponent(),
            )
            .ok()?;
            pending.push((middle.clone(), t, depth + 1));
            pending.push((s, middle, depth + 1));
        }
        Some(near)
    }
}

/// `e` with each tracked function replaced by a symbol, and the functions in
/// the order they must be evaluated. `None` when `e` has another function
/// whose branch cut a non-real argument may cross. `on_path` stands for `x`
/// with what is known of it on the path.
fn cut_nodes(
    c: &Context,
    e: &Expr,
    x: &Expr,
    on_path: Option<&Expr>,
) -> Result<Option<Vec<CutNode>>> {
    let mut nodes: Vec<CutNode> = vec![];
    let mut map: ExprMap<Expr> = ExprMap::default();
    let one = c.one();
    for n in post_order(std::slice::from_ref(e)) {
        if !has(&n, x) {
            continue;
        }
        // A pole of the argument is one of the points where jumps are sought.
        let real = |u: &Expr| {
            facts(u).extended_real() == Some(true)
                || on_path.is_some_and(|t| super::doit::real_where_finite(&c.xreplace1(u, x, t)))
        };
        let (kind, argument, power) = match n.node() {
            Node::Func(Func::Log, a) => (Kind::Log, &a[0], None),
            Node::Func(Func::Atan, a) => (Kind::Atan, &a[0], None),
            Node::Func(Func::Atanh, a) => (Kind::Atanh, &a[0], None),
            Node::Pow([b, p]) if has(b, x) && facts(p).integer() != Some(true) => {
                (Kind::Pow, b, Some(c.xreplace_one(p, &map)))
            }
            Node::Func(f, a) if has_cut(*f) && !a.iter().all(|u| !has(u, x) || real(u)) => {
                return Ok(None);
            }
            _ => continue,
        };
        let u = c.xreplace_one(argument, &map);
        let angles = match kind {
            Kind::Log | Kind::Pow => vec![u],
            Kind::Atan => {
                let iu = c.mul_(vec![c.imaginary_unit(), u]);
                vec![c.sub_(&one, &iu), c.add2_(&one, &iu)]
            }
            Kind::Atanh => vec![c.add2_(&one, &u), c.sub_(&one, &u)],
        };
        let symbol = c.dummy(Some("F"), &[], None)?;
        map.insert(n.clone(), symbol.clone());
        nodes.push(CutNode {
            kind,
            angles,
            power,
            symbol,
            real: real(argument),
            original: n,
        });
    }
    // A function of a real argument only matters inside another one.
    let mut needed: Vec<bool> = nodes.iter().map(|n| !n.real).collect();
    for j in (0..nodes.len()).rev() {
        needed[j] |= (j + 1..nodes.len()).any(|k| {
            needed[k]
                && nodes[k]
                    .angles
                    .iter()
                    .chain(&nodes[k].power)
                    .any(|u| has(u, &nodes[j].symbol))
        });
    }
    let mut keep = needed.into_iter();
    nodes.retain(|_| keep.next().unwrap_or(false));
    Ok(Some(nodes))
}

/// The other functions with a branch cut, not followed here.
fn has_cut(f: Func) -> bool {
    matches!(
        f,
        Func::Asin
            | Func::Acos
            | Func::Acot
            | Func::Asec
            | Func::Acsc
            | Func::Asinh
            | Func::Acosh
            | Func::Acoth
            | Func::Asech
            | Func::Acsch
            | Func::Arg
            | Func::Ei
            | Func::LogIntegral
            | Func::Ci
            | Func::Chi
            | Func::Expint
            | Func::Uppergamma
            | Func::Lowergamma
            | Func::Polylog
            | Func::Hyper
            | Func::Appellf1
            | Func::Meijerg
            | Func::Bessely
            | Func::Besselk
            | Func::LogGamma
            | Func::LambertW
            | Func::EllipticF
            | Func::EllipticE
            | Func::EllipticK
            | Func::EllipticPi
            | Func::OwensT
    )
}

/// `F` at an end of a piece: the principal functions with the turns `k` of
/// each followed angle added. `None` when a turn can't be read off.
fn lifted(
    c: &Context,
    anti: &Expr,
    follower: &Follower,
    sectors: &[Vec<i64>],
    end: &Expr,
    ball: &Ball,
) -> Result<Option<Expr>> {
    let Some((principal, values)) = follower.step(ball, Some(sectors), false) else {
        return Ok(None);
    };
    let x = follower.x;
    let mut map: ExprMap<Expr> = ExprMap::default();
    let mut changed = false;
    let i_pi = c.mul_(vec![c.imaginary_unit(), c.pi()]);
    for (j, node) in follower.nodes.iter().enumerate() {
        let mut turns = vec![];
        for (i, angle) in node.angles.iter().enumerate() {
            if node.real {
                turns.push(0);
                continue;
            }
            let Ok(u) = evaluate_complex_at(angle, &values, BITS) else {
                return Ok(None);
            };
            let u = match u.log(follower.precision) {
                Ok(_) => u,
                // On the cut exactly, where the principal angle is `pi`, or
                // too close to tell.
                Err(_) => {
                    let undo: ExprMap<Expr> = follower
                        .nodes
                        .iter()
                        .map(|n| (n.symbol.clone(), n.original.clone()))
                        .collect();
                    let mut at = angle.clone();
                    for _ in 0..follower.nodes.len() {
                        at = c.xreplace_one(&at, &undo);
                    }
                    let im = c.im_(&c.subs_(&at, x, end)?);
                    let moved = follower.nodes[..j]
                        .iter()
                        .any(|n| map.contains_key(&n.original) && has(angle, &n.symbol));
                    if moved || facts(&im).zero() != Some(true) {
                        return Ok(None);
                    }
                    ComplexBall {
                        re: u.re,
                        im: match Ball::integer(0) {
                            Ok(zero) => zero,
                            Err(_) => return Ok(None),
                        },
                    }
                }
            };
            // The angle in eighths of a turn, continued and principal, both
            // of the same point.
            let angle_of = midpoint(&u.im).atan2(midpoint(&u.re)) / std::f64::consts::FRAC_PI_4;
            let exact = (principal[j][i] as f64 - angle_of) / 8.0;
            let k = exact.round();
            if (exact - k).abs() > 0.3 {
                return Ok(None);
            }
            turns.push(k as i64);
        }
        let before = if changed {
            c.xreplace_one(&node.original, &map)
        } else {
            node.original.clone()
        };
        let after = match node.kind {
            Kind::Log if turns[0] != 0 => {
                c.add2_(&before, &c.mul_(vec![c.int(2 * turns[0]), i_pi.clone()]))
            }
            Kind::Pow if turns[0] != 0 => {
                let Node::Pow([_, p]) = node.original.node() else {
                    unreachable!()
                };
                let p = c.xreplace_one(p, &map);
                let phase = c.mul_(vec![c.int(2 * turns[0]), i_pi.clone(), p]);
                c.mul_(vec![before, c.func_(Func::Exp, vec![phase])])
            }
            // (I/2)*2*I*pi*k = -pi*k
            Kind::Atan if turns[0] != turns[1] => {
                c.add2_(&before, &c.mul_(vec![c.int(turns[1] - turns[0]), c.pi()]))
            }
            Kind::Atanh if turns[0] != turns[1] => c.add2_(
                &before,
                &c.mul_(vec![c.int(turns[0] - turns[1]), i_pi.clone()]),
            ),
            _ => before,
        };
        if after != node.original {
            map.insert(node.original.clone(), after);
            changed = true;
        }
    }
    Ok(Some(if changed {
        c.xreplace_one(anti, &map)
    } else {
        anti.clone()
    }))
}

/// The points between `a` and `b` where the argument of a logarithm or power
/// in `f` is real, and so may cross its cut.
fn own_crossings(
    c: &Context,
    nodes: &[CutNode],
    x: &Expr,
    (end_a, a): (&Expr, &Ball),
    (end_b, b): (&Expr, &Ball),
) -> Option<Vec<(Expr, Ball)>> {
    let mut found: Vec<(Expr, Ball)> = vec![];
    for node in nodes.iter().filter(|n| !n.real) {
        for u in &node.angles {
            // A nested one is followed without being split.
            if nodes.iter().any(|n| has(u, &n.symbol)) {
                return None;
            }
            // On the path the variable is real: `im(exp(I*x))` is `sin(x)`.
            let t = c
                .dummy(Some("t"), &[(crate::assume::Fact::Real, true)], None)
                .ok()?;
            let im = c.im_(&c.subs_(u, x, &t).ok()?);
            let range = c.interval(end_a, end_b, false, false).ok()?;
            let set = crate::ext::solve::solveset(c, &im, &t, &range).ok()?;
            let points = crate::interval::finite_superset(c, &set)?;
            for s in points {
                if s == *end_a || s == *end_b {
                    continue;
                }
                let at = bela_ball_eval::evaluate_at(&s, BITS).ok()?;
                let before = |p: &Ball, q: &Ball| p.less_than(q);
                use bela_ball::Truth;
                // Only the negative axis is the cut.
                let value = evaluate_complex_at(
                    u,
                    &[(x.clone(), ComplexBall::real(at.clone()).ok()?)],
                    BITS,
                )
                .ok()?;
                if positive(&value.re) {
                    continue;
                }
                match (before(a, &at).ok()?, before(&at, b).ok()?) {
                    (Truth::True, Truth::True) => found.push((s, at)),
                    (Truth::False, _) | (_, Truth::False) => {}
                    _ => return None,
                }
            }
        }
    }
    found.sort_by(|p, q| midpoint(&p.1).total_cmp(&midpoint(&q.1)));
    found.dedup_by(|p, q| p.0 == q.0);
    found
        .windows(2)
        .all(|w| matches!(w[0].1.overlaps(&w[1].1), Ok(false)))
        .then_some(found)
}

/// Whether `anti` is an antiderivative of the principal `f` at a point
/// between `p` and `q`: that `log(exp(I*x))` has the antiderivative
/// `I*x**2/2` is true up to `pi` only.
fn differentiates_back(c: &Context, f: &Expr, anti: &Expr, x: &Expr, p: &Expr, q: &Expr) -> bool {
    let check = || -> Result<bool> {
        // Some fraction of the way that is no special point.
        let part = c.div_(&c.int(37), &c.int(89));
        let at = c.add2_(p, &c.mul_(vec![part, c.sub_(q, p)]));
        let slope = c.subs_(&c.diff1(anti, x)?, x, &at)?;
        let wanted = c.subs_(f, x, &at)?;
        let value = |e: &Expr| crate::numeric::complex_value_evalf_bounded(c, e, 64);
        Ok(matches!((value(&slope), value(&wanted)), (Some(s), Some(w))
            if (s - w).norm() <= 1e-9 * (1.0 + w.norm())))
    };
    let agrees = check().unwrap_or(false);
    crate::build::take_pending_error().is_none() && agrees
}

/// A point of a path along the real line with an infinite end: the finite end
/// and a positive distance from it. Such a path can't be followed in finitely
/// many steps, and need not be where every argument is real on it.
fn on_infinite_path(c: &Context, a: &Expr, b: &Expr) -> Result<Option<Expr>> {
    use crate::assume::Fact;
    if [a, b]
        .iter()
        .any(|e| facts(e).extended_real() != Some(true))
    {
        return Ok(None);
    }
    let infinite = |e: &Expr| facts(e).infinite() == Some(true);
    let (finite, far) = match (infinite(a), infinite(b)) {
        (false, true) => (a, b),
        (true, false) => (b, a),
        (true, true) => return Ok(Some(c.dummy(None, &[(Fact::Real, true)], None)?)),
        (false, false) => return Ok(None),
    };
    let distance = c.dummy(None, &[(Fact::Positive, true)], None)?;
    Ok(match facts(far).extended_positive() {
        Some(true) => Some(c.add2_(finite, &distance)),
        Some(false) => Some(c.sub_(finite, &distance)),
        None => None,
    })
}

/// Follow the antiderivative `anti` of `f` from `a` to `b` (real numbers).
pub(crate) fn continue_along(
    c: &Context,
    f: &Expr,
    anti: &Expr,
    x: &Expr,
    a: &Expr,
    b: &Expr,
) -> Result<Continuation> {
    let mut anti = anti.clone();
    if crate::has_node(&anti, |n| {
        matches!(n.node(), Node::Compound(Compound::RootSum, _)) && !real_shifts(n, x)
    }) {
        let mut map: ExprMap<Expr> = ExprMap::default();
        for n in post_order(std::slice::from_ref(&anti)) {
            if matches!(n.node(), Node::Compound(Compound::RootSum, _)) {
                let sum = c.rootsum_doit(&n)?;
                if crate::has_node(&sum, |n| {
                    matches!(n.node(), Node::Compound(Compound::RootSum, _))
                }) {
                    return Ok(Continuation::Unknown);
                }
                map.insert(n, sum);
            }
        }
        anti = c.xreplace_one(&anti, &map);
    }
    let on_path = on_infinite_path(c, a, b)?;
    let on_path = on_path.as_ref();
    let Some(nodes) = cut_nodes(c, &anti, x, on_path)? else {
        return Ok(Continuation::Unknown);
    };
    let own = cut_nodes(c, f, x, on_path)?;
    if nodes.is_empty() && own.as_ref().is_some_and(Vec::is_empty) {
        return Ok(Continuation::Real);
    }
    let Some(own) = own else {
        return Ok(Continuation::Crossing);
    };
    let lost = if own.is_empty() {
        Continuation::Unknown
    } else {
        Continuation::Crossing
    };
    let Ok(precision) = bela_ball::Precision::new(BITS) else {
        return Ok(lost);
    };
    let ball = |e: &Expr| bela_ball_eval::evaluate_at(e, BITS).ok();
    let (Some(ball_a), Some(ball_b)) = (ball(a), ball(b)) else {
        return Ok(lost);
    };
    if midpoint(&ball_a) > midpoint(&ball_b) {
        return Ok(match continue_along(c, f, &anti, x, b, a)? {
            Continuation::Pieces(pieces) => Continuation::Pieces(
                pieces
                    .into_iter()
                    .rev()
                    .map(|(l, r, p, q)| (r, l, q, p))
                    .collect(),
            ),
            other => other,
        });
    }
    let follower = Follower {
        nodes: &nodes,
        x,
        precision,
    };
    let own = Follower {
        nodes: &own,
        x,
        precision,
    };
    let Some(mut points) = own_crossings(c, own.nodes, x, (a, &ball_a), (b, &ball_b)) else {
        return Ok(lost);
    };
    points.insert(0, (a.clone(), ball_a));
    points.push((b.clone(), ball_b));
    let crossed = points.len() > 2;
    let mut pieces = vec![];
    for w in points.windows(2) {
        let [(p, at_p), (q, at_q)] = w else {
            unreachable!()
        };
        if crossed && !differentiates_back(c, f, &anti, x, p, q) {
            return Ok(lost);
        }
        let Some(piece) = follow_piece(c, &anti, &follower, &own, (p, at_p), (q, at_q))? else {
            return Ok(lost);
        };
        pieces.push((piece.0, piece.1, p.clone(), q.clone()));
    }
    Ok(Continuation::Pieces(pieces))
}

/// `(left, right)` for one piece, on which the integrand is analytic.
fn follow_piece(
    c: &Context,
    anti: &Expr,
    follower: &Follower,
    own: &Follower,
    (p, at_p): (&Expr, &Ball),
    (q, at_q): (&Expr, &Ball),
) -> Result<Option<(Expr, Expr)>> {
    let ends = (|| {
        let (lo, hi) = (at_p.bounds().ok()?.0, at_q.bounds().ok()?.1);
        // A start where every function is off its cut: some fraction of the
        // way that isn't a special point of the integrand.
        for (k, shift) in [
            (37i64, 6i64),
            (27, 6),
            (45, 6),
            (13, 6),
            (53, 6),
            (5, 6),
            (59, 6),
        ] {
            let width = hi.sub(&lo).ok()?;
            let start = lo
                .add(&Dyadic::new(width.coefficient() * k, width.exponent() - shift).ok()?)
                .ok()?;
            let start = Dyadic::from_f64(start.round_f64())?;
            let left = follower.follow(&start, &lo, false);
            let (Some(left), Some(right)) = (left, follower.follow(&start, &hi, false)) else {
                continue;
            };
            return Some((left, right, start, lo, hi));
        }
        None
    })();
    let Some((left, right, start, lo, hi)) = ends else {
        return Ok(None);
    };
    // The integrand may reach its cut only at the ends (`f` at one point
    // doesn't matter), where its continuous version is the principal one's
    // one-sided limit.
    if !own_stays(own, &start, &lo) || !own_stays(own, &start, &hi) {
        return Ok(None);
    }
    let left = lifted(c, anti, follower, &left, p, at_p)?;
    let right = lifted(c, anti, follower, &right, q, at_q)?;
    Ok(left.zip(right))
}

/// Whether the integrand's functions stay on their principal branch from
/// `start` up to (not at) `end`.
fn own_stays(own: &Follower, start: &Dyadic, end: &Dyadic) -> bool {
    if own.nodes.is_empty() {
        return true;
    }
    // Between consecutive crossings the argument can't be real (they were
    // all solved for), so one principal interior point and a continuous
    // path are enough.
    own.follow(start, end, false).is_some()
}

/// Whether a `RootSum` only has logarithms of `x` plus a constant: for real
/// `x` those cross no cut unless the constant is real (a pole).
fn real_shifts(sum: &Expr, x: &Expr) -> bool {
    let Node::Compound(Compound::RootSum, args) = sum.node() else {
        return false;
    };
    post_order(std::slice::from_ref(&args[1])).iter().all(|n| {
        if !has(n, x) {
            return true;
        }
        match n.node() {
            Node::Func(Func::Log, a) => match a[0].node() {
                Node::Add(terms) => terms.iter().all(|t| t == x || !has(t, x)),
                _ => a[0] == *x,
            },
            Node::Func(_, _) | Node::Pow(_) => false,
            _ => true,
        }
    })
}
