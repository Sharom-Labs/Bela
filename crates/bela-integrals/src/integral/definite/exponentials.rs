//! Exponentials, hyperbolic functions, sines, and cosines of a multiple of
//! `sin(x)` or `cos(x)`, times powers of both, over quarters of a period.
//!
//! In the first quarter `sin(x)**p*cosh(k*cos(x))` integrates to a multiple of
//! `k**(-p/2)*besseli(p/2, k)`, and further factors `cos(x)` are derivatives by
//! `k`. The same with `sinh(k*cos(x))` is a Struve function, which there is no
//! name for here, but it cancels between the two quarters of a half period.
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_simplify::prelude::*;

use num_rational::BigRational;
use num_traits::{One, Signed};

use super::beta::{beta, monomials, one_quarter};
use super::mellin::Found;
use super::{HYPERBOLIC, TRIGONOMETRIC, common_measure, has_func};
use crate::assume::facts;
use crate::build::expand::Hints;
use crate::error::Result;
use crate::expr::{Context, Expr, Func, Node};
use crate::has;
use crate::hash::ExprMap;
use crate::number::Number;
use crate::traverse::post_order;

/// The largest multiple of an argument to write in powers, and the largest
/// power of the function in the exponent.
const MULTIPLE: i64 = 12;
const POWER: i64 = 12;

/// The terms `v**q*w**p*exp(k*v)` and `v**q*w**p*exp(-k*v)` for the same powers,
/// where one of `v` and `w` is the sine and the other the cosine. Which one
/// makes no difference over the first quarter.
struct Terms {
    rate: Expr,
    /// The powers `p` and `q`.
    powers: [Expr; 2],
    /// The coefficients for `k` and `-k`.
    fronts: [Vec<Expr>; 2],
}

pub(super) fn integrate(
    c: &Context,
    f: &Expr,
    x: &Expr,
    a: &Expr,
    b: &Expr,
) -> Result<Option<Found>> {
    if facts(a).finite() != Some(true) || facts(b).finite() != Some(true) {
        return Ok(None);
    }
    let Some(f) = with_exponentials(c, f)? else {
        return Ok(None);
    };
    let f = of_one_argument(c, &f, x);
    let Some((f, [u, v], rate)) = one_quarter(c, &f, x, a, b)? else {
        return Ok(None);
    };
    let mut groups: Vec<Terms> = vec![];
    for term in c.make_add_args(&c.expand_(&f)) {
        if !collect(c, &term, [&u, &v], &mut groups)? {
            return Ok(None);
        }
    }
    let mut values = vec![];
    for group in groups {
        let Some(value) = group.integral(c)? else {
            return Ok(None);
        };
        values.push(value);
    }
    let value = c.div_(&c.add_(values), &rate);
    Ok(Some(Found {
        value,
        conditions: vec![],
    }))
}

/// `f` with exponentials for the functions of a sine or cosine; `None` if there
/// aren't any.
fn with_exponentials(c: &Context, f: &Expr) -> Result<Option<Expr>> {
    let mut map: ExprMap<Expr> = ExprMap::default();
    let mut any = false;
    for e in post_order(std::slice::from_ref(f)) {
        let Node::Func(g, args) = e.node() else {
            continue;
        };
        if args.len() != 1 || !has_func(&args[0], TRIGONOMETRIC) {
            continue;
        }
        any = true;
        if HYPERBOLIC.contains(g) || TRIGONOMETRIC.contains(g) {
            // Only this function, not those in its argument.
            let s = c.dummy(Some("s"), &[], None)?;
            let outer = c.func_(*g, vec![s.clone()]);
            let outer = c.rewrite(&outer, crate::rewrite::Target::Exp)?;
            map.insert(e.clone(), c.xreplace1(&outer, &s, &args[0]));
        }
    }
    Ok(any.then(|| c.xreplace_one(f, &map)))
}

/// `f` with powers of `sin(k*x)` and `cos(k*x)` for the functions of integer
/// multiples of `k*x`, where `k*x` is the smallest argument.
fn of_one_argument(c: &Context, f: &Expr, x: &Expr) -> Expr {
    let functions: Vec<(Expr, Func, Expr)> = post_order(std::slice::from_ref(f))
        .into_iter()
        .filter_map(|e| {
            let Node::Func(g @ (Func::Sin | Func::Cos), args) = e.node() else {
                return None;
            };
            let (g, k) = (*g, c.div_(&args[0], x));
            (!has(&k, x)).then_some((e, g, k))
        })
        .collect();
    let Some((_, _, first)) = functions.first() else {
        return f.clone();
    };
    let ratios: Option<Vec<BigRational>> = functions
        .iter()
        .map(|(_, _, k)| c.div_(k, first).as_number()?.to_big_rational())
        .collect();
    let Some(ratios) = ratios else {
        return f.clone();
    };
    let Some(unit) = common_measure(&ratios).filter(|u| ratios.iter().any(|r| r.abs() == *u))
    else {
        return f.clone();
    };
    let k = c.mul_(vec![
        c.number(Number::from_big_rational(unit.clone())),
        first.clone(),
    ]);
    let place = c.mul_(vec![k, x.clone()]);
    let mut map: ExprMap<Expr> = ExprMap::default();
    for ((e, g, _), ratio) in functions.into_iter().zip(ratios) {
        let multiple = ratio / &unit;
        if multiple.abs() <= BigRational::one()
            || multiple.abs() > BigRational::from_integer(MULTIPLE.into())
        {
            continue;
        }
        // Of a symbol, as the expansion looks for a number in front.
        let Ok(s) = c.dummy(Some("s"), &[], None) else {
            return f.clone();
        };
        let argument = c.mul_(vec![
            c.number(Number::from_big_rational(multiple)),
            s.clone(),
        ]);
        let powers = c.expand_trig_func(g, &argument, &Hints::default());
        map.insert(e, c.xreplace1(&powers, &s, &place));
    }
    if map.is_empty() {
        f.clone()
    } else {
        c.xreplace_one(f, &map)
    }
}

/// Put a term into its group; `false` if it is of another form.
fn collect(c: &Context, term: &Expr, uv: [&Expr; 2], groups: &mut Vec<Terms>) -> Result<bool> {
    let [u, v] = uv;
    let (mut exponent, mut others) = (vec![], vec![]);
    for factor in c.make_mul_args(term) {
        match factor.node() {
            Node::Func(Func::Exp, k) if has(&k[0], u) || has(&k[0], v) => {
                exponent.push(k[0].clone())
            }
            _ => others.push(factor),
        }
    }
    let exponent = c.expand_(&c.add_(exponent));
    let mut variable = 1;
    let mut k = c.zero();
    if !exponent.is_zero() {
        variable = usize::from(has(&exponent, v));
        k = c.div_(&exponent, uv[variable]);
        if has(&k, u) || has(&k, v) {
            return Ok(false);
        }
    }
    let Some(parts) = monomials(c, &c.mul_(others), (u, v))? else {
        return Ok(false);
    };
    for (front, powers, logarithms) in parts {
        if logarithms != [0, 0] {
            return Ok(false);
        }
        let [sine, cosine] = powers;
        let powers = if variable == 1 {
            [sine, cosine]
        } else {
            [cosine, sine]
        };
        let known = groups.iter_mut().find_map(|g| {
            let same = g.powers == powers;
            let side = [k.clone(), c.neg_(&k)].iter().position(|r| *r == g.rate)?;
            same.then_some((g, side))
        });
        match known {
            Some((group, side)) => group.fronts[side].push(front),
            None => groups.push(Terms {
                rate: k.clone(),
                powers,
                fronts: [vec![front], vec![]],
            }),
        }
    }
    Ok(true)
}

impl Terms {
    fn integral(self, c: &Context) -> Result<Option<Expr>> {
        let [plus, minus] = self.fronts.map(|f| c.add_(f));
        // `q` is the power of the variable in the exponent.
        let [p, q] = &self.powers;
        let Some(q) = q.as_number().and_then(|q| q.as_integer()?.to_i64()) else {
            return Ok(None);
        };
        let gap = c.add_(vec![c.re_(p), c.one()]);
        if !(0..=POWER).contains(&q) || facts(&gap).positive() != Some(true) {
            return Ok(None);
        }
        let half = |e: &Expr| c.div_(e, &c.int(2));
        let above = half(&c.add_(vec![p.clone(), c.one()]));
        if self.rate.is_zero() {
            // No exponential in this term.
            let value = beta(c, &above, &c.rat((q + 1).into(), 2.into()));
            return Ok(Some(half(&c.mul_(vec![plus, value]))));
        }
        // For `exp(k*v)` with `s = (-1)**q`.
        let sign = if q % 2 == 0 { 1 } else { -1 };
        let minus = c.mul_(vec![c.int(sign), minus]);
        if !c.expand_(&c.sub_(&plus, &minus)).is_zero() {
            return Ok(None);
        }
        let order = half(p);
        let front = c.mul_(vec![
            plus,
            c.pow_(&c.pi(), &c.rat(1.into(), 2.into())),
            c.pow_(&c.int(2), &order),
            c.func_(Func::Gamma, vec![above]),
        ]);
        let i = c.imaginary_unit();
        let turned = has(&self.rate, &i);
        // The derivatives as `sum(factor*k**m*k**(-n)*besseli(n, k))` for
        // `n = p/2 + j`: that of the last two factors is `k*k**(-n - 1)*
        // besseli(n + 1, k)`, for any `k`.
        let mut terms = vec![(1i64, 0i64, 0i64)];
        for _ in 0..q {
            let mut next: Vec<(i64, i64, i64)> = vec![];
            for (factor, m, j) in terms {
                for (factor, m, j) in [(factor * m, m - 1, j), (factor, m + 1, j + 1)] {
                    match next.iter_mut().find(|t| t.1 == m && t.2 == j) {
                        _ if factor == 0 => (),
                        Some(t) => t.0 += factor,
                        None => next.push((factor, m, j)),
                    }
                }
            }
            terms = next;
        }
        // With `k = i*r` the last two factors are `r**(-n)*besselj(n, r)`.
        let (r, function) = if turned {
            (c.expand_(&c.div_(&self.rate, &i)), Func::Besselj)
        } else {
            (self.rate.clone(), Func::Besseli)
        };
        let mut values = vec![];
        for (factor, m, j) in terms {
            let n = c.add_(vec![order.clone(), c.int(j)]);
            let power = c.pow_(&r, &c.add_(vec![c.int(m), c.neg_(&n)]));
            let unit = if turned {
                c.pow_(&i, &c.int(m))
            } else {
                c.one()
            };
            let bessel = c.func_(function, vec![n, r.clone()]);
            values.push(c.mul_(vec![c.int(factor), unit, power, bessel]));
        }
        Ok(Some(c.mul_(vec![front, c.add_(values)])))
    }
}
