//! The winding-number bookkeeping of the Collins-Krandick complex root
//! isolation: where `f = f1 + I*f2` points along each side of a rectangle,
//! as a sequence of quadrants and half-axes, and the quarter-turns those
//! sequences add up to.

use num_rational::BigRational;
use num_traits::{Signed, Zero};

use super::IsolatedRoot;
use bela_polys::densetools::dup_eval;
use bela_polys::domain::{Coef, Dom, PResult, PolyError};

/// The origin, an open quadrant, or a half-axis of the `(re, im)` plane.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Quad {
    /// The origin.
    OO,
    /// `re > 0, im > 0`.
    Q1,
    /// `re < 0, im > 0`.
    Q2,
    /// `re < 0, im < 0`.
    Q3,
    /// `re > 0, im < 0`.
    Q4,
    /// `re > 0, im = 0`.
    A1,
    /// `re = 0, im > 0`.
    A2,
    /// `re < 0, im = 0`.
    A3,
    /// `re = 0, im < 0`.
    A4,
}

use Quad::*;

/// The quadrants and half-axes in counterclockwise order from `A1`.
const RING: [Quad; 8] = [A1, Q1, A2, Q2, A3, Q3, A4, Q4];

fn pos(q: Quad) -> i32 {
    RING.iter().position(|&r| r == q).expect("not the origin") as i32
}

/// `_rules_simple[(q1, q2)]`: unambiguous moves of at most a quarter turn.
fn rule_simple(q1: Quad, q2: Quad) -> Option<i32> {
    if q1 == OO || q2 == OO {
        return None;
    }
    let step = (pos(q2) - pos(q1)).rem_euclid(8);
    let from_axis = pos(q1) % 2 == 0;
    match (from_axis, pos(q2) % 2 == 0, step) {
        (false, false, 0) => Some(0),
        (true, false, 1) => Some(1),
        (true, false, 7) => Some(2),
        (false, true, 1) => Some(3),
        (false, true, 7) => Some(4),
        (false, false, 2) => Some(5),
        (false, false, 6) => Some(-5),
        _ => None,
    }
}

/// `_rules_ambiguous[(q1, q2)]` or `_rules_ambiguous[(q1, OO, q2)]`.
fn rule_ambiguous(q1: Quad, q2: Quad, through_origin: bool) -> Option<i32> {
    if q1 == OO || q2 == OO {
        return None;
    }
    let step = (pos(q2) - pos(q1)).rem_euclid(8);
    let rule = match (pos(q1) % 2 == 0, pos(q2) % 2 == 0, step) {
        (true, false, 1) => -1,
        (true, false, 7) => -2,
        (false, true, 1) => -3,
        (false, true, 7) => -4,
        (true, true, 4) => 7,
        (false, false, 4) => 8,
        (true, true, 2) => 9,
        (true, true, 6) => 10,
        (false, true, 3) => 11,
        (false, true, 5) => 12,
        (true, false, 5) => 13,
        (true, false, 3) => 14,
        (false, false, 2) => 15,
        (false, false, 6) => 16,
        (true, true, 0) => 17,
        (false, false, 0) => 18,
        _ => return None,
    };
    // The quarter-turn and adjacent-quadrant rules only exist through the
    // origin; as 2-element rules they are simple.
    if !through_origin && matches!(rule, -4..=-1 | 15..=18) {
        return None;
    }
    Some(rule)
}

/// `_values[rule][i]`, in quarter turns.
fn value_quarters(rule: i32, i: usize) -> i64 {
    let v: &[i64] = match rule {
        0 => &[0],
        1 | 3 => &[1],
        2 | 4 => &[-1],
        -1 | -3 => &[9, 1],
        -2 | -4 => &[7, -1],
        5 => &[2],
        -5 => &[-2],
        7 | 8 => &[4, -4],
        9 | 15 => &[2, -6],
        10 | 16 => &[6, -2],
        11 | 14 => &[3, -5],
        12 | 13 => &[5, -3],
        17 | 18 => &[8, 0],
        _ => unreachable!("no rule {rule}"),
    };
    v[i]
}

/// `_classify_point(re, im)`: the half-axis or origin a point on an axis
/// lies on, or `None` off the axes.
fn classify_point(re: &BigRational, im: &BigRational) -> Option<Quad> {
    match (re.is_zero(), im.is_zero()) {
        (true, true) => Some(OO),
        (true, false) => Some(if im.is_positive() { A2 } else { A4 }),
        (false, true) => Some(if re.is_positive() { A1 } else { A3 }),
        (false, false) => None,
    }
}

fn eval(f: &[Coef], x: &BigRational) -> BigRational {
    dup_eval(f, &Coef::Rat(x.clone()), &Dom::QQ)
        .as_rat()
        .clone()
}

fn half(a: &BigRational, b: &BigRational) -> BigRational {
    (a + b) / BigRational::from_integer(2.into())
}

fn sign(positive: bool) -> i8 {
    if positive { 1 } else { -1 }
}

fn index_odd(r: &IsolatedRoot, i: usize) -> PResult<bool> {
    r.indices
        .get(&i)
        .map(|m| m % 2 == 1)
        .ok_or_else(|| PolyError::Other(format!("KeyError: {i}")))
}

/// `_intervals_to_quadrants` along a side where one of `f1`, `f2` vanishes
/// identically: `g` is the other one, `i` its index, and `pos`/`neg` its
/// half-axes.
fn one_sided(
    intervals: &[IsolatedRoot],
    g: &[Coef],
    i: usize,
    (on_pos, on_neg): (Quad, Quad),
    s: &BigRational,
    t: &BigRational,
) -> PResult<Vec<Quad>> {
    let axis = |sgn: i8| if sgn > 0 { on_pos } else { on_neg };
    let mut q = vec![];
    let (a, b) = &intervals[0].interval;
    let mut rest = intervals;
    let mut sgn;
    if a == b && b == s {
        if intervals.len() == 1 {
            return Ok(vec![OO, axis(sign(eval(g, t).is_positive()))]);
        }
        let a = &intervals[1].interval.0;
        sgn = sign(eval(g, &half(s, a)).is_positive());
        q.extend([OO, axis(sgn)]);
        rest = &intervals[1..];
    } else {
        sgn = sign(eval(g, s).is_positive());
        q.push(axis(sgn));
    }
    for r in rest {
        q.push(OO);
        if index_odd(r, i)? {
            sgn = -sgn;
        }
        if r.interval.0 != *t {
            q.push(axis(sgn));
        }
    }
    Ok(q)
}

/// `_intervals_to_quadrants(intervals, f1, f2, s, t, F)`: the sequence of
/// quadrants `f1 + I*f2` passes through between `s` and `t`, given the
/// isolated roots of `f1` and `f2` on that segment.
pub(crate) fn intervals_to_quadrants(
    intervals: &[IsolatedRoot],
    f1: &[Coef],
    f2: &[Coef],
    s: &BigRational,
    t: &BigRational,
) -> PResult<Vec<Quad>> {
    if intervals.is_empty() {
        return Ok(vec![]);
    }
    if f1.is_empty() {
        return one_sided(intervals, f2, 1, (A2, A4), s, t);
    }
    if f2.is_empty() {
        return one_sided(intervals, f1, 0, (A1, A3), s, t);
    }
    let mut q = vec![];
    let mut rest = intervals;
    let (mut re, mut im) = (eval(f1, s), eval(f2, s));
    if re.is_zero() || im.is_zero() {
        q.push(classify_point(&re, &im).expect("on an axis"));
        let x = if intervals.len() == 1 {
            t.clone()
        } else {
            half(s, &intervals[1].interval.0)
        };
        (re, im) = (eval(f1, &x), eval(f2, &x));
        rest = &intervals[1..];
    }
    let (mut sgn1, mut sgn2) = (sign(re.is_positive()), sign(im.is_positive()));
    let quadrant = |s1: i8, s2: i8| match (s1 > 0, s2 > 0) {
        (true, true) => Q1,
        (false, true) => Q2,
        (false, false) => Q3,
        (true, false) => Q4,
    };
    q.push(quadrant(sgn1, sgn2));
    for r in rest {
        let (a, b) = &r.interval;
        if a == b {
            if let Some(cls) = classify_point(&eval(f1, a), &eval(f2, a)) {
                q.push(cls);
            }
        }
        if r.indices.get(&0).is_some_and(|m| m % 2 == 1) {
            sgn1 = -sgn1;
        }
        if r.indices.get(&1).is_some_and(|m| m % 2 == 1) {
            sgn2 = -sgn2;
        }
        if !(a == b && b == t) {
            q.push(quadrant(sgn1, sgn2));
        }
    }
    Ok(q)
}

/// `exclude` of `_traverse_quadrants`: which sides and corners of the
/// rectangle don't count as inside it.
#[derive(Clone, Copy, Debug)]
pub enum Exclude<'a> {
    /// `None`: the whole boundary counts.
    Nothing,
    /// `True`: the north and west sides and the north-west corner count
    /// (used for the halves of a bisection).
    Bisection,
    /// A collection of `'S'`, `'E'`, `'N'`, `'W'`, `'SW'`, `'SE'`, `'NE'`,
    /// `'NW'`.
    Sides(&'a [&'a str]),
}

fn rule_error(kind: &str, qq: &[Quad]) -> PolyError {
    PolyError::Other(format!("NotImplementedError: {kind}: {qq:?}"))
}

fn index_error() -> PolyError {
    PolyError::Other("IndexError: list index out of range".into())
}

/// `_traverse_quadrants(Q_L1, Q_L2, Q_L3, Q_L4, exclude)`: the rules (with
/// the alternative each one takes) met going around the rectangle.
pub(crate) fn traverse_quadrants(
    sides: [&[Quad]; 4],
    exclude: Exclude<'_>,
) -> PResult<Vec<(i32, usize)>> {
    // `corners[i]` is SymPy's `corners[((i - 1) % 4, i)]`.
    let (mut edges, mut corners) = match exclude {
        Exclude::Bisection => ([1, 1, 0, 0], [1, 1, 1, 0]),
        _ => ([0; 4], [0; 4]),
    };
    if let Exclude::Sides(names) = exclude {
        for (i, edge) in ["S", "E", "N", "W"].iter().enumerate() {
            if names.contains(edge) {
                edges[i] = 1;
            }
        }
        for (i, corner) in ["SW", "SE", "NE", "NW"].iter().enumerate() {
            if names.contains(corner) {
                corners[i] = 1;
            }
        }
    }
    let mut rules = vec![];
    for (i, &side) in sides.iter().enumerate() {
        if side.is_empty() {
            continue;
        }
        let mut q = side;
        if q.last() == Some(&OO) {
            q = &q[..q.len() - 1];
        }
        if q.first() == Some(&OO) {
            let prev = sides[(i + 3) % 4];
            q = &q[1..];
            let (Some(&p), Some(&n)) = (prev.len().checked_sub(2).map(|j| &prev[j]), q.first())
            else {
                return Err(index_error());
            };
            match rule_ambiguous(p, n, true) {
                Some(r) => rules.push((r, corners[i])),
                None => return Err(rule_error("3 element rule (corner)", &[p, OO, n])),
            }
        }
        let Some(&first) = q.first() else {
            return Err(index_error());
        };
        let (mut q1, mut k) = (first, 1);
        while k < q.len() {
            let q2 = q[k];
            k += 1;
            if q2 != OO {
                if let Some(r) = rule_simple(q1, q2) {
                    rules.push((r, 0));
                } else if let Some(r) = rule_ambiguous(q1, q2, false) {
                    rules.push((r, edges[i]));
                } else {
                    return Err(rule_error("2 element rule (inside)", &[q1, q2]));
                }
                q1 = q2;
            } else {
                let &q3 = q.get(k).ok_or_else(index_error)?;
                k += 1;
                match rule_ambiguous(q1, q3, true) {
                    Some(r) => rules.push((r, edges[i])),
                    None => return Err(rule_error("3 element rule (edge)", &[q1, OO, q3])),
                }
                q1 = q3;
            }
        }
    }
    Ok(rules)
}

/// `_winding_number(T, F)`: `int(sum of the turns / 2)`.
pub(crate) fn winding_number(rules: &[(i32, usize)]) -> i64 {
    let quarters: i64 = rules.iter().map(|&(r, i)| value_quarters(r, i)).sum();
    // The sum is in quarter turns; `int` truncates towards zero.
    quarters / 8
}
