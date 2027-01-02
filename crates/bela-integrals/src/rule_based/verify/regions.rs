//! The parts of the real line between the points where an integrand or the
//! derivative of its antiderivative can have a pole, a branch point, or a jump.
use num_complex::Complex64;

use crate::expr::{Context, Expr, Func, Node};
use crate::traverse::post_order;

/// Where the points of the check lie, and the steps in which it is searched.
const RANGE: (f64, f64) = (-51.0 / 7.0, 41.0 / 7.0);
const STEPS: usize = 192;
/// The number of steps where fewer have to do.
const FEW: usize = 60;
/// How many steps go outside of the range on each side, and how much each one
/// is farther out than the one before.
const OUTSIDE: i32 = 14;
const GROWTH: f64 = 1.4;
/// A value this small next to its neighbors is a zero without a change of
/// sign.
const TOUCHES: f64 = 1e-6;

/// The expressions whose real zeros are where something in `e` may be
/// singular or jump.
pub(super) fn critical(c: &Context, e: &Expr, x: &Expr) -> Vec<Expr> {
    let mut found: Vec<Expr> = vec![];
    let one = c.one();
    let less = |a: &Expr, b: &Expr| c.add_(vec![a.clone(), c.neg_(b)]);
    for n in post_order(std::slice::from_ref(e)) {
        let mut add = |list: Vec<Expr>| {
            for e in list {
                if crate::has(&e, x) && !found.contains(&e) {
                    found.push(e);
                }
            }
        };
        match n.node() {
            Node::Pow([base, exponent]) => {
                let natural = exponent
                    .as_number()
                    .is_some_and(|n| n.as_integer().is_some() && !n.is_negative());
                if !natural {
                    add(vec![base.clone()]);
                }
            }
            Node::Func(f, a) => match f {
                Func::Exp | Func::Sin | Func::Cos | Func::Sinh | Func::Cosh => (),
                Func::Tan | Func::Sec => add(vec![c.func_(Func::Cos, vec![a[0].clone()])]),
                Func::Cot | Func::Csc => add(vec![c.func_(Func::Sin, vec![a[0].clone()])]),
                Func::Hyper => add(vec![a[2].clone(), less(&a[2], &one)]),
                Func::Appellf1 => add(vec![less(&a[4], &one), less(&a[5], &one)]),
                Func::OwensT => {
                    let square = c.pow_(&a[1], &c.integer(2));
                    add(vec![a[1].clone(), c.add_(vec![one.clone(), square])]);
                }
                Func::Polylog => add(vec![a[1].clone(), less(&a[1], &one)]),
                Func::EllipticF | Func::EllipticE | Func::EllipticPi if a.len() >= 2 => {
                    let (phi, m) = (&a[a.len() - 2], &a[a.len() - 1]);
                    let sine = c.func_(Func::Sin, vec![phi.clone()]);
                    let square = c.pow_(&sine, &c.integer(2));
                    let mut list = vec![
                        c.func_(Func::Cos, vec![phi.clone()]),
                        less(&one, &c.mul_(vec![m.clone(), square.clone()])),
                    ];
                    if a.len() == 3 {
                        list.push(less(&one, &c.mul_(vec![a[0].clone(), square])));
                    }
                    add(list);
                }
                // The inverse functions and the rest: cuts end at -1, 0, or 1.
                _ => {
                    for a in a.iter() {
                        add(vec![
                            a.clone(),
                            less(a, &one),
                            c.add_(vec![a.clone(), one.clone()]),
                        ]);
                    }
                }
            },
            _ => (),
        }
    }
    found
}

/// The sign of a real value, and 2 off the real line; `None` without a value.
fn side(z: Option<Complex64>) -> Option<i8> {
    let z = z?;
    Some(if z.im.abs() > 1e-9 * z.norm() {
        2
    } else {
        i8::from(z.re > 0.0) - i8::from(z.re < 0.0)
    })
}

/// Zeros closer than this are one: where a function only touches zero, rounding
/// leaves the place open to about the root of the precision.
const SAME: f64 = 1e-6;

/// Whether a value only comes so close to the positive real axis that it counts
/// as real: it has no zero there, and the cuts of roots and logarithms lie on
/// the other side.
fn stays_beside_the_positive_axis(left: Option<Complex64>, right: Option<Complex64>) -> bool {
    let (Some(l), Some(r)) = (left, right) else {
        return false;
    };
    l.re > 0.0 && r.re > 0.0 && (l - r).norm() <= 1e-6 * l.norm()
}

/// The places to look for the ends of regions, close to each other in the
/// range of the check.
pub(super) fn close_places() -> Vec<f64> {
    let step = (RANGE.1 - RANGE.0) / STEPS as f64;
    (0..=STEPS).map(|i| RANGE.0 + step * i as f64).collect()
}

/// Fewer places there, and more outside of it with growing distances if `far`.
pub(super) fn wide_places(far: bool) -> Vec<f64> {
    let step = (RANGE.1 - RANGE.0) / FEW as f64;
    let outside = |end: f64| (1..=if far { OUTSIDE } else { 0 }).map(move |i| end * GROWTH.powi(i));
    let mut places: Vec<f64> = outside(RANGE.0).collect();
    places.reverse();
    places.extend((0..=FEW).map(|i| RANGE.0 + step * i as f64));
    places.extend(outside(RANGE.1));
    places
}

/// The intervals between zero and the zeros of the critical expressions, as far
/// as the `places` go: `value` gives that of one of the `count` at a real point.
pub(super) fn between(
    places: &[f64],
    allowed: impl Fn(f64) -> bool,
    count: usize,
    mut value: impl FnMut(usize, f64) -> Option<Complex64>,
) -> Vec<(f64, f64)> {
    let mut cuts = vec![places[0], 0.0, places[places.len() - 1]];
    // As much as `count / 8` for each place, and one for each search.
    bela_par::work::charge(places.len() * (count / 8));
    for k in 0..count {
        let there: Vec<_> = places.iter().map(|u| value(k, *u)).collect();
        for i in 1..places.len() {
            let (left, right) = (side(there[i - 1]), side(there[i]));
            if left != right {
                // Bisection for the place where it changes.
                bela_par::work::charge(1);
                let (mut a, mut b) = (places[i - 1], places[i]);
                for _ in 0..40 {
                    let m = f64::midpoint(a, b);
                    if side(value(k, m)) == left {
                        a = m;
                    } else {
                        b = m;
                    }
                }
                if !stays_beside_the_positive_axis(value(k, a), value(k, b)) {
                    cuts.push(b);
                }
                continue;
            }
            let size = |i: usize| there[i].map(|z| z.norm());
            if i + 1 < places.len()
                && let (Some(l), Some(m), Some(r)) = (size(i - 1), size(i), size(i + 1))
                && m <= l
                && m <= r
                && side(there[i + 1]) == right
            {
                // It may touch zero between the neighbors.
                bela_par::work::charge(1);
                let (mut a, mut b) = (places[i - 1], places[i + 1]);
                let mut at = |u: f64| value(k, u).map_or(f64::INFINITY, |z| z.norm());
                for _ in 0..60 {
                    let third = (b - a) / 3.0;
                    if at(a + third) < at(b - third) {
                        b -= third;
                    } else {
                        a += third;
                    }
                }
                if at(f64::midpoint(a, b)) <= TOUCHES * l.max(r) {
                    cuts.push(f64::midpoint(a, b));
                }
            }
        }
    }
    cuts.sort_by(f64::total_cmp);
    cuts.dedup_by(|b, a| *b - *a < SAME);
    cuts.windows(2)
        .map(|w| (w[0], w[1]))
        .filter(|(a, b)| allowed(f64::midpoint(*a, *b)))
        .collect()
}

/// The fraction with the smallest denominator between two numbers: exact powers
/// of fractions with large ones have large numbers under roots to factor.
pub(crate) fn simplest(low: f64, high: f64) -> (i64, i64) {
    if low < 0.0 {
        if high >= 0.0 {
            return (0, 1);
        }
        let (n, d) = simplest(-high, -low);
        return (-n, d);
    }
    let whole = low.ceil();
    if whole <= high {
        return (whole as i64, 1);
    }
    let floor = low.floor();
    let (n, d) = simplest(1.0 / (high - floor), 1.0 / (low - floor));
    (floor as i64 * n + d, n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regions_end_at_zeros_with_and_without_a_change_of_sign() {
        let real = |v: f64| Some(Complex64::from(v));
        let ends = |f: &dyn Fn(f64) -> Option<Complex64>| -> Vec<f64> {
            let all = between(&close_places(), |_| true, 1, |_, u| f(u));
            all.iter().skip(1).map(|r| r.0).collect()
        };
        let near = |a: Vec<f64>, b: &[f64]| {
            assert!(
                a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-4),
                "{a:?} {b:?}"
            );
        };
        near(ends(&|_| real(1.0)), &[0.0]);
        near(ends(&|u| real(u - 1.3)), &[0.0, 1.3]);
        near(ends(&|u| real((u + 2.1).powi(2))), &[-2.1, 0.0]);
        near(ends(&|u| real(1.0 / (u - 0.5))), &[0.0, 0.5]);
        near(
            ends(&|u| Some(Complex64::from(u - 3.0).sqrt())),
            &[0.0, 3.0],
        );
        // Nearly real close to zero, but without a zero or a cut there.
        near(ends(&|u| Some(Complex64::new(1.0, u.powi(9)))), &[0.0]);
        // The same on the cut.
        assert_eq!(ends(&|u| Some(Complex64::new(-1.0, u.powi(9)))).len(), 3);
        let positive = |places: &[f64], zero: f64| {
            between(places, |u| u > 0.0, 1, |_, u| real(u - zero)).len()
        };
        assert_eq!(positive(&close_places(), 1.0), 2);
        assert_eq!(positive(&close_places(), 100.0), 1);
        assert_eq!(positive(&wide_places(true), 100.0), 2);
        assert_eq!(positive(&wide_places(false), 100.0), 1);
    }

    #[test]
    fn the_simplest_fraction_lies_between_the_ends() {
        assert_eq!(simplest(0.3, 0.4), (1, 3));
        assert_eq!(simplest(-0.4, -0.3), (-1, 3));
        assert_eq!(simplest(-0.1, 0.2), (0, 1));
        assert_eq!(simplest(3.1, 3.15), (22, 7));
        for k in 1..500 {
            let low = f64::from(k) * 0.013_703_17 - 3.4;
            let high = low + 1e-3;
            let (n, d) = simplest(low, high);
            let u = n as f64 / d as f64;
            assert!(low - 1e-12 <= u && u <= high + 1e-12, "{low} {n}/{d}");
            let fits = |d: i64| (low * d as f64).ceil() <= high * d as f64;
            assert!(!(1..d).any(fits), "{low} {n}/{d}");
        }
    }
}
