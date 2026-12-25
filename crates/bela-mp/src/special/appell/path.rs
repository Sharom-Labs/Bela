//! The Appell function by Taylor steps of its differential equation.
//!
//! `f(s) = F1(a; b1, b2; c; x*s, y*s)` has the power series coefficients
//! `u_n = (a)_n/(c)_n*h_n`, with `h_n` those of
//! `(1 - x*s)^(-b1)*(1 - y*s)^(-b2)`. The recurrence of `h_n` is, with
//! `D = s*d/ds`, the equation
//!
//! `D*(D + c - 1)*(D + c - 2)*f`
//! `  = s*(D + a)*(D + c - 1)*((x + y)*D + b1*x + b2*y)*f`
//! `  - s^2*(D + a)*(D + a + 1)*(D + b1 + b2)*x*y*f`,
//!
//! with the singular points `1/x` and `1/y` (and 0, where `f` is regular).
//! The function is continued from 0 to 1 by expansions about points between,
//! each inside the circle of convergence of the one before.  The number of
//! steps grows as the logarithm of the distance of `x` and `y` from 1, and
//! nothing special happens where they are equal, or `c - a` is an integer.

use super::super::ctx::{Er, R, RND, go_on, prec};
use super::super::value::V;
use super::fixed;

/// The parameters and arguments of one evaluation.
#[derive(Clone)]
pub(super) struct Arguments {
    pub a: V,
    pub b1: V,
    pub b2: V,
    pub c: V,
    pub x: V,
    pub y: V,
}

/// `f`, `f'`, and `f''/2` at a point.
pub(super) type Jet = [V; 3];

const TOO_FAR: Er = Er::NoConv("Appell function too close to a singular point");
/// The most steps on the way to 1.
const MOST_STEPS: usize = 1500;
/// The part of the radius of convergence that one step takes.
const PART: f64 = 0.5;

fn size(x: &V) -> R<f64> {
    let size = 2f64.powf(x.magf().clamp(-1000.0, 1000.0));
    let unit = (x.abs() * V::f(1.0 / size)).cv();
    match unit {
        V::R(m) => Ok(size * crate::mpf::to_float(&m, RND)),
        _ => Err(TOO_FAR),
    }
}

/// The work of a sum of `terms` terms, in terms of a series of one variable.
fn work(terms: i64) -> usize {
    (64 + 8 * terms * (1 + prec() / 256)).unsigned_abs() as usize
}

/// The jet of `f` at `at` (real), or at 1, by the series about 0.
fn first_jet(f: &Arguments, at: f64) -> R<Jet> {
    let at = V::f(at);
    let (x, y) = (&f.x * &at, &f.y * &at);
    if let Some(([f0, f1, f2], terms)) = fixed::series_sums(f, &x, &y) {
        bela_par::work::charge_with(|| work(terms));
        return Ok([f0, f1.div(&at)?, f2.div(&(&at * &at))?]);
    }
    let (xy, both) = (&x * &y, &x + &y);
    let linear = &f.b1 * &x + &f.b2 * &y;
    let bs = &f.b1 + &f.b2;
    let (mut previous, mut older) = (V::one(), V::zero());
    let mut factor = V::one();
    let mut sums = [V::one(), V::zero(), V::zero()];
    let (mut small, bits, most) = (0, prec() as f64, 40 * prec() + 1000);
    let mut largest = 0f64;
    for n in 1..=most {
        let h = ((&both * (n - 1) + &linear) * &previous - (&bs + (n - 2)) * &xy * &older)
            .div(&V::int(n))?;
        factor = (&factor * (&f.a + (n - 1))).div(&(&f.c + (n - 1)))?;
        let term = &factor * &h;
        let magnitude = term.magf();
        largest = largest.max(magnitude);
        sums[0] = &sums[0] + &term;
        sums[1] = &sums[1] + &term * n;
        sums[2] = &sums[2] + &term * (n * (n - 1) / 2);
        small = if magnitude < largest - bits {
            small + 1
        } else {
            0
        };
        if small >= 4 {
            bela_par::work::charge_with(|| 8 * work(n));
            let [f0, f1, f2] = sums;
            return Ok([f0, f1.div(&at)?, f2.div(&(&at * &at))?]);
        }
        older = std::mem::replace(&mut previous, h);
        if n % 64 == 0 {
            go_on()?;
        }
    }
    Err(Er::NoConv("Appell series"))
}

/// The coefficients of the equation, `sum(p[i](s)*f^(i)(s)) = 0`: `p[i][j]`
/// belongs to `s^j`.
fn equation(f: &Arguments) -> [Vec<V>; 4] {
    let Arguments { a, b1, b2, c, x, y } = f;
    let one = V::one();
    // Polynomials in D, from the constant term up.
    let left = [V::zero(), (c - 1) * (c - 2), 2 * c - 3, one.clone()];
    let (both, linear) = (x + y, b1 * x + b2 * y);
    let (e1, e0) = (a + c - 1, a * (c - 1));
    let first = [
        &linear * &e0,
        &linear * &e1 + &both * &e0,
        &linear + &both * &e1,
        both,
    ];
    let (bs, g1, g0) = (b1 + b2, 2 * a + 1, a * (a + 1));
    let second = [&bs * &g0, &g0 + &bs * &g1, &g1 + &bs, one].map(|v| v * (x * y));
    // D = s*d, D^2 = s^2*d^2 + s*d, D^3 = s^3*d^3 + 3*s^2*d^2 + s*d.
    let plain = |p: &[V; 4]| -> [V; 4] {
        [
            p[0].clone(),
            &p[1] + &p[2] + &p[3],
            &p[2] + 3 * &p[3],
            p[3].clone(),
        ]
    };
    let (left, first, second) = (plain(&left), plain(&first), plain(&second));
    // Everything divided by s.
    std::array::from_fn(|i| {
        let mut p = vec![V::zero(); i.saturating_sub(1)];
        if i > 0 {
            p.push(left[i].clone());
        }
        p.push(-&first[i]);
        p.push(second[i].clone());
        p
    })
}

/// The jet at `s + h` from the one at `s`. The radius of convergence is
/// `2^shorter` times `|h|`.
fn step(p: &[Vec<V>; 4], s: &V, h: &V, shorter: i64, jet: &Jet) -> R<Jet> {
    // p[i](s + h*w)*h^(3 - i), as polynomials in w.
    let mut local: Vec<Vec<V>> = Vec::with_capacity(4);
    let mut powers = vec![V::one()];
    for i in 0..7 {
        powers.push(&powers[i] * h);
    }
    for (i, p) in p.iter().enumerate() {
        let mut q = p.clone();
        let n = q.len();
        for low in 0..n {
            for j in (low..n - 1).rev() {
                q[j] = &q[j] + &q[j + 1] * s;
            }
        }
        local.push(
            q.iter()
                .enumerate()
                .map(|(j, v)| v * &powers[j + 3 - i])
                .collect(),
        );
    }
    let lead = V::one().div(&-&local[3][0])?;
    for q in &mut local {
        for v in q.iter_mut() {
            *v = &*v * &lead;
        }
    }
    // The coefficient of w^m of the equation has, for d = 2, 1, 0, -1, the
    // term sum(local[i][i - d]*n*(n - 1)*...*(n - i + 1))*v[n], n = m + d.
    let factors: Vec<[Option<&V>; 4]> = (-1i64..=2)
        .rev()
        .map(|d| std::array::from_fn(|i| local[i].get(usize::try_from(i as i64 - d).ok()?)))
        .collect();
    let start = [jet[0].clone(), &jet[1] * h, &jet[2] * &powers[2]];
    let magnitude = start.iter().map(V::magf).fold(f64::NEG_INFINITY, f64::max);
    if magnitude.abs() < 1e6 {
        let unit = V::int(2).cv().pow(&V::int(magnitude as i64))?;
        let scaled = [
            start[0].div(&unit)?,
            start[1].div(&unit)?,
            start[2].div(&unit)?,
        ];
        if let Some(([f0, f1, f2], terms)) = fixed::step_sums(&scaled, &factors, shorter) {
            bela_par::work::charge_with(|| work(terms));
            let (over1, over2) = (unit.div(h)?, unit.div(&powers[2])?);
            return Ok([f0 * unit, f1 * over1, f2 * over2]);
        }
    }
    let [v1, v2, v3] = start;
    let mut v = [V::zero(), v1, v2, v3];
    let mut sums = [&v[1] + &v[2] + &v[3], &v[2] + 2 * &v[3], v[3].clone()];
    let bits = prec() as f64;
    let mut largest = v.iter().map(V::magf).fold(f64::NEG_INFINITY, f64::max);
    let mut small = 0;
    for m in 0..(20 * prec() + 1000) {
        let mut next = V::zero();
        for (k, factor) in factors.iter().enumerate() {
            let n = m + 2 - k as i64;
            let old = &v[3 - k];
            if n < 0 || old.is_zero() {
                continue;
            }
            // Horner in the falling factorials.
            let mut value = V::zero();
            for i in (0..4).rev() {
                if i < 3 {
                    value = value * (n - i as i64);
                }
                if let Some(p) = factor[i] {
                    value = &value + p;
                }
            }
            next = &next + &value * old;
        }
        let n = m + 3;
        next = next.div(&V::int(n * (n - 1) * (n - 2)))?;
        let magnitude = next.magf();
        largest = largest.max(magnitude);
        sums[0] = &sums[0] + &next;
        sums[1] = &sums[1] + &next * n;
        sums[2] = &sums[2] + &next * (n * (n - 1) / 2);
        small = if magnitude < largest - bits {
            small + 1
        } else {
            0
        };
        if small >= 4 {
            bela_par::work::charge_with(|| 8 * work(n));
            let [f0, f1, f2] = sums;
            return Ok([f0, f1.div(h)?, f2.div(&powers[2])?]);
        }
        v.rotate_left(1);
        v[3] = next;
        if m % 64 == 0 {
            go_on()?;
        }
    }
    Err(Er::NoConv("Appell step"))
}

/// The points that the way from 0 to 1 goes through. A singular point on it
/// (`x` real and past 1, on the cut) is passed below, which gives the value
/// that is continuous from below in `x`, as for `hyp2f1`.
fn way(f: &Arguments) -> R<Vec<V>> {
    let one = V::one();
    let mut points: Vec<(V, bool)> = Vec::new();
    for x in [&f.x, &f.y] {
        if !x.is_zero() {
            points.push((one.div(x)?, x.im().is_zero() && x.re().gti(1)));
        }
    }
    let mut on_way: Vec<V> = points.iter().filter(|p| p.1).map(|p| p.0.re()).collect();
    if on_way.len() == 2 && on_way[1].lt(&on_way[0]) {
        on_way.swap(0, 1);
    }
    on_way.dedup_by(|p, q| p.eq(q));
    let all_real = points.iter().all(|(p, _)| p.im().is_zero());
    let mut way = Vec::new();
    for p in on_way {
        let mut room = size(&p)?.min(size(&(1 - &p))?);
        if all_real {
            // Below the axis there is nothing to keep away from.
            way.push(&p - V::f(room) * V::j());
            continue;
        }
        for (q, _) in &points {
            let distance = size(&(&p - q))?;
            if distance > 0.0 {
                room = room.min(distance);
            }
        }
        let room = V::f(room * 0.5);
        way.extend([&p - &room, &p - &room * V::j(), &p + &room]);
    }
    way.push(one);
    Ok(way)
}

/// `F1` at the current precision (some of whose bits are lost).
pub(super) fn continued(f: &Arguments) -> R<V> {
    let singular: Vec<V> = [&f.x, &f.y]
        .into_iter()
        .filter(|x| !x.is_zero())
        .map(|x| V::one().div(x))
        .collect::<R<_>>()?;
    // Also inside the distance from 0: `f` is regular there, but the other
    // solutions of the equation are not, and rounding errors grow like them.
    let radius = |s: &V| -> R<f64> {
        let mut radius = if s.is_zero() { f64::INFINITY } else { size(s)? };
        for p in &singular {
            radius = radius.min(size(&(s - p))?);
        }
        Ok(radius)
    };
    let around_zero = radius(&V::zero())?;
    if around_zero > 1.35 {
        return Ok(first_jet(f, 1.0)?[0].clone());
    }
    let start = around_zero * PART;
    let mut jet = first_jet(f, start)?;
    let mut s = V::f(start);
    let p = equation(f);
    let mut steps = 0;
    for target in way(f)? {
        loop {
            let left = &target - &s;
            let distance = size(&left)?;
            let reach = radius(&s)?;
            // The points on the way are only near enough, but 1 is the end.
            if distance == 0.0 || (distance < reach * 1e-3 && !target.eqi(1)) {
                break;
            }
            // Nothing is left to see of the distance from the singular point.
            if reach.is_nan() || reach < 1e-290 || steps == MOST_STEPS {
                return Err(TOO_FAR);
            }
            steps += 1;
            go_on()?;
            let last = distance <= reach * 0.7;
            let h = if last {
                left
            } else {
                left * V::f(reach * PART / distance)
            };
            let shorter = (reach / size(&h)?).log2().ceil().max(0.0) as i64;
            jet = step(&p, &s, &h, shorter, &jet)?;
            if last {
                s = target.clone();
                break;
            }
            s = &s + &h;
        }
    }
    Ok(jet[0].clone())
}
