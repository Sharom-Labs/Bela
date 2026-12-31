//! The three cases of Kovacic's algorithm: what the poles of `r` allow, and
//! the polynomials that complete it.
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use super::field::{Field, Fraction};
use super::poles::{Normal, choices};
use crate::Result;
use bela_polys::domain::Coef;
use bela_polytools::poly::Poly;

/// The most combinations of exponents tried in one case.
const CHOICES: usize = 20_000;
/// The highest degree of the polynomial factor of a solution.
const DEGREE: i64 = 150;

/// What a case says about solutions of its kind.
pub(super) enum Outcome<T> {
    Found(T),
    None,
    /// Not decided: a limit, or exponents outside of the field.
    Open,
}

/// `product(factor**power) * polynomial * exp(exponent + Integral(turn))`, the
/// product over the poles.
#[derive(Clone)]
pub(super) struct Exponential {
    pub powers: Vec<Coef>,
    pub polynomial: Poly,
    pub exponent: Fraction,
    /// A sum of `k/factor` for quadratic factors.
    pub turn: Fraction,
}

/// One choice of the local solution at a pole or at infinity.
struct Local {
    /// The logarithmic derivative without `power*factor'/factor`.
    irregular: Fraction,
    /// Its integral, except for `turn`.
    exponent: Fraction,
    turn: Fraction,
    power: Coef,
}

/// The square root of the power series `g`, to its first `n` terms.
fn series_root(f: &Field, g: &[Coef], n: usize) -> Result<Option<Vec<Coef>>> {
    let Some(first) = f.root(&g[0])? else {
        return Ok(None);
    };
    let double = f.dom.mul(&f.int(2), &first);
    let mut u = vec![first];
    for i in 1..n {
        let mut v = g[i].clone();
        for j in 1..i {
            v = f.dom.sub(&v, &f.dom.mul(&u[j], &u[i - j]));
        }
        u.push(f.over(&v, &double)?);
    }
    Ok(Some(u))
}

/// The coefficient `n` of `g - u**2`, over twice the first one of `u`.
fn defect(f: &Field, g: &[Coef], u: &[Coef], n: usize) -> Result<Coef> {
    let mut v = g[n].clone();
    for (i, a) in u.iter().enumerate() {
        if let Some(b) = n.checked_sub(i).and_then(|j| u.get(j)) {
            v = f.dom.sub(&v, &f.dom.mul(a, b));
        }
    }
    f.over(&v, &f.dom.mul(&f.int(2), &u[0]))
}

fn regular(f: &Field, spread: Option<&Coef>) -> Result<Vec<Local>> {
    let Some(s) = spread else {
        return Ok(vec![]);
    };
    let half = f.ratio(1, 2)?;
    let mut out = vec![];
    for s in [s.clone(), f.dom.neg(s)] {
        out.push(Local {
            irregular: f.zero(),
            exponent: f.zero(),
            turn: f.zero(),
            power: f.dom.mul(&half, &f.dom.add(&f.int(1), &s)),
        });
        if s.is_zero() {
            break;
        }
    }
    Ok(out)
}

/// The local solutions at two conjugate poles where the exponents are
/// conjugate too, `(1 ± (u + v*t))/2` with `t = factor'/2`.
fn conjugate(f: &Field, factor: &Poly, [u, v, square]: &[Coef; 3]) -> Result<Vec<Local>> {
    let half = f.ratio(1, 2)?;
    let turn = f.dom.mul(v, square);
    [1, -1]
        .into_iter()
        .map(|sign| {
            let turn = f.dom.mul(&f.int(sign), &turn);
            let turn = f.fraction(f.poly(vec![turn]), factor.clone())?;
            let u = f.dom.mul(&f.int(sign), u);
            Ok(Local {
                irregular: turn.clone(),
                exponent: f.zero(),
                turn,
                power: f.dom.mul(&half, &f.dom.add(&f.int(1), &u)),
            })
        })
        .collect()
}

/// The local solutions at a pole of even order from 4 at the root of `factor`.
fn irregular_pole(f: &Field, n: &Normal, factor: &Poly, order: usize) -> Result<Vec<Local>> {
    let half_order = order / 2;
    let at = f.dom.neg(&f.coefficients(factor)[1]);
    let num = f.around(&n.r.num, &at);
    let den = f.around(&n.r.den, &at);
    let g = f.power_series(&num, &den[order..], half_order)?;
    let Some(u) = series_root(f, &g, half_order - 1)? else {
        return Ok(vec![]);
    };
    let shift = defect(f, &g, &u, half_order - 1)?;
    let middle = f.ratio(half_order as i64, 2)?;
    let (mut irregular, mut exponent) = (f.zero(), f.zero());
    for (i, a) in u.iter().enumerate() {
        let k = half_order - i;
        let below = f.c.poly_pow(factor, k);
        irregular = f.sum(&irregular, &f.fraction(f.poly(vec![a.clone()]), below)?)?;
        let a = f.over(a, &f.int(1 - k as i64))?;
        let below = f.c.poly_pow(factor, k - 1);
        exponent = f.sum(&exponent, &f.fraction(f.poly(vec![a]), below)?)?;
    }
    Ok([1, -1]
        .map(|sign| Local {
            irregular: f.times_int(&irregular, sign),
            exponent: f.times_int(&exponent, sign),
            turn: f.zero(),
            power: f.dom.add(&middle, &f.dom.mul(&f.int(sign), &shift)),
        })
        .into())
}

/// The local solutions at infinity for an order `-2*n <= 0` there.
fn irregular_infinity(f: &Field, normal: &Normal, n: usize) -> Result<Vec<Local>> {
    let (num, den) = (f.coefficients(&normal.r.num), f.coefficients(&normal.r.den));
    let g = f.power_series(&num, &den, n + 2)?;
    let Some(u) = series_root(f, &g, n + 1)? else {
        return Ok(vec![]);
    };
    let shift = defect(f, &g, &u, n + 1)?;
    let middle = f.ratio(-(n as i64), 2)?;
    let irregular = f.whole(f.poly(u.clone()));
    let mut raised = u
        .iter()
        .enumerate()
        .map(|(i, a)| f.over(a, &f.int((n - i + 1) as i64)))
        .collect::<Result<Vec<_>>>()?;
    raised.push(f.int(0));
    let exponent = f.whole(f.poly(raised));
    Ok([1, -1]
        .map(|sign| Local {
            irregular: f.times_int(&irregular, sign),
            exponent: f.times_int(&exponent, sign),
            turn: f.zero(),
            power: f.dom.add(&middle, &f.dom.mul(&f.int(sign), &shift)),
        })
        .into())
}

/// Case 1: the solutions `z` with a rational `z'/z`, two independent ones if
/// there are two.
pub(super) fn exponential(f: &Field, n: &Normal) -> Result<Outcome<Vec<Exponential>>> {
    let mut places: Vec<Vec<Local>> = vec![];
    let mut hidden = false;
    for pole in &n.poles {
        hidden |= pole.hidden;
        places.push(match pole.order {
            1 => vec![Local {
                irregular: f.zero(),
                exponent: f.zero(),
                turn: f.zero(),
                power: f.int(1),
            }],
            2 => match &pole.twist {
                Some(twist) => conjugate(f, &pole.factor, twist)?,
                None => regular(f, pole.spread.as_ref())?,
            },
            k if k % 2 == 1 || pole.size > 1 => vec![],
            k => irregular_pole(f, n, &pole.factor, k)?,
        });
        if places.last().is_some_and(Vec::is_empty) {
            return Ok(if hidden { Outcome::Open } else { Outcome::None });
        }
    }
    places.push(match n.order {
        i64::MIN..=0 if n.order % 2 == 0 => irregular_infinity(f, n, (-n.order / 2) as usize)?,
        2 => regular(f, n.spread.as_ref())?,
        3.. => [0, 1]
            .map(|a| Local {
                irregular: f.zero(),
                exponent: f.zero(),
                turn: f.zero(),
                power: f.int(a),
            })
            .into(),
        _ => vec![],
    });
    let sizes: Vec<usize> = places.iter().map(Vec::len).collect();
    let Some(all) = choices(&sizes, CHOICES) else {
        return Ok(Outcome::Open);
    };
    let mut found: Vec<Exponential> = vec![];
    let mut before: Option<Fraction> = None;
    let mut open = hidden;
    for choice in all {
        bela_core::interrupt::check_work()?;
        let chosen: Vec<&Local> = choice.iter().zip(&places).map(|(i, l)| &l[*i]).collect();
        let (infinity, chosen) = chosen.split_last().expect("infinity is a place");
        let mut degree = infinity.power.clone();
        for (local, pole) in chosen.iter().zip(&n.poles) {
            let part = f.dom.mul(&f.int(pole.size), &local.power);
            degree = f.dom.sub(&degree, &part);
        }
        let Some(degree) = f.as_integer(&degree).filter(|d| *d >= 0) else {
            continue;
        };
        if degree > DEGREE {
            open = true;
            continue;
        }
        let powers: Vec<Coef> = chosen.iter().map(|l| l.power.clone()).collect();
        let mut omega = f.sum(&n.logarithmic(f, &powers)?, &infinity.irregular)?;
        let mut exponent = infinity.exponent.clone();
        let mut turn = f.zero();
        for local in chosen {
            omega = f.sum(&omega, &local.irregular)?;
            exponent = f.sum(&exponent, &local.exponent)?;
            turn = f.sum(&turn, &local.turn)?;
        }
        let rest = f.sum(&f.derivative(&omega)?, &f.product(&omega, &omega)?)?;
        let rest = f.sum(&rest, &f.times_int(&n.r, -1))?;
        let equation = [rest, f.times_int(&omega, 2), f.whole(f.one())];
        for polynomial in f.polynomial_solutions(&equation, degree as usize)? {
            let slope = f.fraction(f.slope(&polynomial)?, polynomial.clone())?;
            let slope = f.sum(&omega, &slope)?;
            // Another choice can give the same solution again.
            let known = match &before {
                Some(before) => f.is_zero(&f.sum(before, &f.times_int(&slope, -1))?),
                None => false,
            };
            if known || !solves(f, &slope, &n.r)? {
                continue;
            }
            before = Some(slope);
            found.push(Exponential {
                powers: powers.clone(),
                polynomial,
                exponent: exponent.clone(),
                turn: turn.clone(),
            });
            if found.len() == 2 {
                return Ok(Outcome::Found(found));
            }
        }
    }
    Ok(match (found.is_empty(), open) {
        (false, _) => Outcome::Found(found),
        (true, true) => Outcome::Open,
        (true, false) => Outcome::None,
    })
}

/// Whether `w' + w**2 = r`.
fn solves(f: &Field, w: &Fraction, r: &Fraction) -> Result<bool> {
    let left = f.sum(&f.derivative(w)?, &f.product(w, w)?)?;
    Ok(f.is_zero(&f.sum(&left, &f.times_int(r, -1))?))
}

/// The product `u` of two solutions, `u**2` rational:
/// `product(factor**(power/2)) * polynomial`, and the square of their
/// Wronskian.
pub(super) struct Product {
    pub powers: Vec<i64>,
    pub polynomial: Poly,
    pub wronskian_squared: Coef,
}

/// The integers `middle + step*k*spread` for `k = -most..=most`.
fn integers(
    f: &Field,
    middle: i64,
    step: (i64, i64),
    most: i64,
    spread: Option<&Coef>,
) -> Result<Vec<i64>> {
    let mut out = vec![middle];
    let Some(s) = spread else { return Ok(out) };
    for k in 1..=most {
        let by = f.dom.mul(&f.ratio(k * step.0, step.1)?, s);
        if let Some(by) = f.as_integer(&by) {
            out.extend([middle + by, middle - by]);
        }
    }
    out.sort_unstable();
    out.dedup();
    Ok(out)
}

/// A degree, and the exponents at the poles.
type Degrees = Vec<(i64, Vec<i64>)>;

/// The degrees and exponents `(d, e)` with `d = (e[infinity] - sum(e))*share`
/// a natural number; whether some were left out for a limit.
fn degrees(n: &Normal, places: &[Vec<i64>], share: (i64, i64)) -> Option<(Degrees, bool)> {
    let sizes: Vec<usize> = places.iter().map(Vec::len).collect();
    let mut open = false;
    let mut out = vec![];
    for choice in choices(&sizes, CHOICES)? {
        let mut e: Vec<i64> = choice.iter().zip(places).map(|(i, l)| l[*i]).collect();
        let infinity = e.pop().expect("infinity is a place");
        let sum: i64 = e.iter().zip(&n.poles).map(|(e, p)| e * p.size).sum();
        let d = (infinity - sum) * share.0;
        if d >= 0 && d % share.1 == 0 {
            if d / share.1 > DEGREE {
                open = true;
            } else {
                out.push((d / share.1, e));
            }
        }
    }
    out.sort();
    Some((out, open))
}

/// Case 2: two solutions with a rational `(z1*z2)'/(z1*z2)`.
pub(super) fn product(f: &Field, n: &Normal) -> Result<Outcome<Product>> {
    let mut places = vec![];
    for pole in &n.poles {
        places.push(match pole.order {
            1 => vec![4],
            2 => integers(f, 2, (2, 1), 1, pole.spread.as_ref())?,
            k => vec![k as i64],
        });
    }
    places.push(match n.order {
        3.. => vec![0, 2, 4],
        2 => integers(f, 2, (2, 1), 1, n.spread.as_ref())?,
        k => vec![k],
    });
    let Some((all, open)) = degrees(n, &places, (1, 2)) else {
        return Ok(Outcome::Open);
    };
    let r = &n.r;
    let slope_r = f.derivative(r)?;
    for (degree, powers) in all {
        bela_core::interrupt::check_work()?;
        let halves = powers
            .iter()
            .map(|e| f.ratio(*e, 2))
            .collect::<Result<Vec<_>>>()?;
        let t = n.logarithmic(f, &halves)?;
        let dt = f.derivative(&t)?;
        let square = f.product(&t, &t)?;
        // P''' + 3t P'' + (3t^2 + 3t' - 4r) P' + (t'' + 3tt' + t^3 - 4rt - 2r') P
        let first = f.sum(&f.times_int(&f.sum(&square, &dt)?, 3), &f.times_int(r, -4))?;
        let mut last = f.sum(&f.derivative(&dt)?, &f.times_int(&f.product(&t, &dt)?, 3))?;
        last = f.sum(&last, &f.product(&square, &t)?)?;
        last = f.sum(&last, &f.times_int(&f.product(r, &t)?, -4))?;
        last = f.sum(&last, &f.times_int(&slope_r, -2))?;
        let equation = [last, first, f.times_int(&t, 3), f.whole(f.one())];
        for polynomial in f.polynomial_solutions(&equation, degree as usize)? {
            // w^2 = u^2 (4r - 2v' - v^2) with v = u'/u
            let slope = f.fraction(f.slope(&polynomial)?, polynomial.clone())?;
            let v = f.sum(&t, &slope)?;
            let mut value = f.sum(&f.times_int(r, 4), &f.times_int(&f.derivative(&v)?, -2))?;
            value = f.sum(&value, &f.times_int(&f.product(&v, &v)?, -1))?;
            let mut squared = f.whole(f.times(&polynomial, &polynomial)?);
            for (e, pole) in powers.iter().zip(&n.poles) {
                let power = f.c.poly_pow(&pole.factor, e.unsigned_abs() as usize);
                let power = if *e < 0 {
                    f.fraction(f.one(), power)?
                } else {
                    f.whole(power)
                };
                squared = f.product(&squared, &power)?;
            }
            if let Some(w) = f.constant_value(&f.product(&squared, &value)?) {
                return Ok(Outcome::Found(Product {
                    powers,
                    polynomial,
                    wronskian_squared: w,
                }));
            }
        }
    }
    Ok(if open { Outcome::Open } else { Outcome::None })
}

/// A form of degree 6 or 12 in two solutions that every substitution of the
/// finite group of the equation keeps up to a constant:
/// `product(factor**(power*degree/12)) * polynomial`.
pub(super) struct Form {
    pub degree: i64,
    pub powers: Vec<i64>,
    pub polynomial: Poly,
}

/// Case 3: all solutions are algebraic, with the group of the octahedron (or
/// the tetrahedron in it) for degree 6, that of the icosahedron for 12.
pub(super) fn form(f: &Field, n: &Normal) -> Result<Outcome<Form>> {
    if n.order < 2 || n.poles.iter().any(|p| p.order > 2) {
        return Ok(Outcome::None);
    }
    // The differences of the exponents: rational, or the group is infinite.
    let mut spreads = vec![];
    for (order, spread) in n
        .poles
        .iter()
        .map(|p| (p.order as i64, &p.spread))
        .chain([(n.order, &n.spread)])
    {
        if order != 2 {
            spreads.push(1);
            continue;
        }
        let Some(value) = spread.as_ref().map(|s| f.constant(s)) else {
            return Ok(Outcome::None);
        };
        let Some(value) = value
            .as_number()
            .and_then(crate::number::Number::to_big_rational)
        else {
            return Ok(Outcome::None);
        };
        // The order of the local substitution on the quotient z1/z2.
        spreads.push(i64::try_from(value.denom().clone()).unwrap_or(i64::MAX));
    }
    let mut open = false;
    for (degree, orders) in [(6, [2, 3, 4]), (12, [2, 3, 5])] {
        if spreads.iter().any(|s| *s != 1 && !orders.contains(s)) {
            continue;
        }
        let mut places = vec![];
        for pole in &n.poles {
            places.push(if pole.order == 1 {
                vec![12]
            } else {
                integers(f, 6, (12, degree), degree / 2, pole.spread.as_ref())?
            });
        }
        let one = f.int(1);
        let spread = if n.order == 2 {
            n.spread.as_ref()
        } else {
            Some(&one)
        };
        places.push(integers(f, 6, (12, degree), degree / 2, spread)?);
        let Some((all, more)) = degrees(n, &places, (degree, 12)) else {
            open = true;
            continue;
        };
        open |= more;
        let s = n.product(f)?;
        let slope_s = f.slope(&s)?;
        // s^2*r is a polynomial.
        let sr = f.fraction(f.times(&f.times(&s, &s)?, &n.r.num)?, n.r.den.clone())?;
        for (d, powers) in all {
            bela_core::interrupt::check_work()?;
            let weights = powers
                .iter()
                .map(|e| f.ratio(e * degree, 12))
                .collect::<Result<Vec<_>>>()?;
            let t = n.logarithmic(f, &weights)?;
            let st = f.product(&f.whole(s.clone()), &t)?.num;
            let found = f.kernel(d as usize, |p| {
                let mut above = f.poly(vec![]);
                let mut p = f.scaled(p, &f.int(-1));
                for i in (0..=degree).rev() {
                    let factor = f.c.poly_sub(&f.scaled(&slope_s, &f.int(degree - i)), &st)?;
                    let mut next = f.times(&factor, &p)?;
                    next = f.c.poly_sub(&next, &f.times(&s, &f.slope(&p)?)?)?;
                    let last = f.scaled(&sr.num, &f.int((degree - i) * (i + 1)));
                    next = f.c.poly_sub(&next, &f.times(&last, &above)?)?;
                    above = p;
                    p = next;
                }
                Ok(p)
            })?;
            if let Some(polynomial) = found.into_iter().next() {
                return Ok(Outcome::Found(Form {
                    degree,
                    powers,
                    polynomial,
                }));
            }
        }
    }
    Ok(if open { Outcome::Open } else { Outcome::None })
}
