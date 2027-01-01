//! Linear equations of an order above two with rational coefficients that have
//! a factor of the first order.
//!
//! A right factor belongs to a solution whose logarithmic derivative is
//! rational. The known solution lowers the order by one (d'Alembert). A left
//! factor is a right factor of the adjoint equation: its solution is an
//! integrating factor, and the integral of the equation has an order less.
//! An equation of the third order that has any factor has one of these.
//!
//! The solutions `exp(Integral(u))*product(p**r)*P` with polynomials `u` and
//! `P` are found from the exponents at the singular points (E. Beke, Die
//! Irreducibilität der homogenen linearen Differentialgleichungen, Math. Ann.
//! 45 (1894), 278-294). Those with an exponential of a pole at a finite point
//! aren't looked for, and neither are constants of a larger field.
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use super::field::{Field, Fraction};
use super::solution::{Factored, primitive};
use super::{Answer, confirmed};
use crate::Result;
use crate::expr::{Context, Expr};
use crate::ode::problem::linear_coefficients;
use crate::ode::util::*;
use bela_polys::domain::Coef;
use bela_polytools::poly::Poly;

/// The work for one equation, estimated as a second. Most equations have no such factor,
/// and wait for this before they are refused.
const WORK: u64 = 1_000_000;
/// The work for a right factor until a left one gets its turn: the integrals after
/// the one can be hard where those after the other are easy.
const SHARE: u64 = WORK / 4;
/// The largest order, so that the binomials of the adjoint equation and their
/// products fit in 64 bits.
const ORDER: usize = 61;
/// The largest degree of the polynomial in a solution.
const DEGREE: i64 = 40;
/// How many combinations of exponents are tried.
const MANY: usize = 64;
/// The largest degree of the exponent of an exponential.
const GROWTH: i64 = 4;
/// Longer solutions are of no use.
const LARGE: i64 = 1500;

/// `sum(a[i]*D**i)`.
type Operator = Vec<Fraction>;

/// A solution, and its rational logarithmic derivative.
struct Hyperexponential {
    slope: Fraction,
    value: Expr,
}

/// A basis of the solutions, and a particular one for every right side.
struct Solved {
    basis: Vec<Expr>,
    particular: Vec<Expr>,
}

/// The operator for `z`, where `y = z*exp(Integral(u))`.
fn twisted(f: &Field, a: &[Fraction], u: &Fraction) -> Result<Operator> {
    // (D + u)**i, by its coefficients.
    let mut power = vec![f.whole(f.one())];
    let mut out: Operator = vec![f.zero(); a.len()];
    for (i, by) in a.iter().enumerate() {
        bela_core::interrupt::check_work()?;
        for (to, of) in out.iter_mut().zip(&power) {
            *to = f.sum(to, &f.product(by, of)?)?;
        }
        if i + 1 == a.len() {
            break;
        }
        let mut next = vec![f.zero(); power.len() + 1];
        for (j, of) in power.iter().enumerate() {
            next[j + 1] = f.sum(&next[j + 1], of)?;
            let here = f.sum(&f.derivative(of)?, &f.product(u, of)?)?;
            next[j] = f.sum(&next[j], &here)?;
        }
        power = next;
    }
    Ok(out)
}

/// The adjoint operator, `sum((-D)**i*a[i])`.
fn adjoint(f: &Field, a: &[Fraction]) -> Result<Operator> {
    let mut out = vec![f.zero(); a.len()];
    for (i, by) in a.iter().enumerate() {
        // D**i*b = sum(binomial(i, j)*b^(i - j)*D**j)
        let mut slope = by.clone();
        let mut choose = if i % 2 == 0 { 1 } else { -1 };
        for j in (0..=i).rev() {
            out[j] = f.sum(&out[j], &f.times_int(&slope, choose))?;
            choose = choose * j as i64 / (i - j + 1) as i64;
            slope = f.derivative(&slope)?;
        }
    }
    Ok(out)
}

/// The roots in the field of a polynomial with these coefficients, the lowest
/// first. `None` for zero.
fn roots(f: &Field, mut v: Vec<Coef>) -> Result<Option<Vec<Coef>>> {
    v.reverse();
    let p = f.poly(v);
    if f.degree(&p) < 0 {
        return Ok(None);
    }
    if f.degree(&p) == 0 {
        return Ok(Some(vec![]));
    }
    let mut out = vec![];
    for (part, _) in f.factors(&p)? {
        if f.degree(&part) == 1 {
            out.push(f.dom.neg(&f.coefficients(&part)[1]));
        }
    }
    Ok(Some(out))
}

/// `r*(r - 1)*...*(r - i + 1)`, the lowest coefficient first.
fn falling(f: &Field, i: usize) -> Vec<Coef> {
    let mut v = vec![f.int(1)];
    for k in 0..i {
        let mut next = vec![f.dom.zero(); v.len() + 1];
        for (j, a) in v.iter().enumerate() {
            next[j + 1] = f.dom.add(&next[j + 1], a);
            next[j] = f.dom.sub(&next[j], &f.dom.mul(a, &f.int(k as i64)));
        }
        v = next;
    }
    v
}

/// `sum(c[i]*falling(r, i))` in powers of `r`.
fn indicial(f: &Field, of: &[(usize, Coef)]) -> Vec<Coef> {
    let size = of.iter().map(|(i, _)| i + 1).max().unwrap_or(0);
    let mut v = vec![f.dom.zero(); size];
    for (i, a) in of {
        for (to, b) in v.iter_mut().zip(falling(f, *i)) {
            *to = f.dom.add(to, &f.dom.mul(a, &b));
        }
    }
    v
}

/// The growth of a fraction at infinity, and its leading coefficient.
fn leading(f: &Field, a: &Fraction) -> Option<(i64, Coef)> {
    let first = f.coefficients(&a.num).first()?.clone();
    Some((-f.order_at_infinity(a), first))
}

/// The terms of the operator that are largest at infinity, where the
/// derivative multiplies by `x**weight`.
fn largest(f: &Field, a: &[Fraction], weight: i64) -> Vec<(usize, Coef)> {
    let sizes: Vec<(usize, i64, Coef)> = a
        .iter()
        .enumerate()
        .filter_map(|(i, a)| leading(f, a).map(|(n, lead)| (i, n + i as i64 * weight, lead)))
        .collect();
    let top = sizes.iter().map(|s| s.1).max();
    sizes
        .into_iter()
        .filter(|s| Some(s.1) == top)
        .map(|(i, _, lead)| (i, lead))
        .collect()
}

/// The polynomials `u` for which `exp(Integral(u))` times a power of `x` can be
/// the growth of a solution at infinity, of degree below `m`, and the operators
/// for what is left.
fn exponentials(
    f: &Field,
    a: &[Fraction],
    m: i64,
    so_far: &Poly,
    out: &mut Vec<(Poly, Operator)>,
) -> Result<()> {
    bela_core::interrupt::check_work()?;
    if out.len() >= MANY {
        return Ok(());
    }
    if m == 0 {
        out.push((so_far.clone(), a.to_vec()));
        return Ok(());
    }
    let top = largest(f, a, m - 1);
    let size = top.iter().map(|(i, _)| i + 1).max().unwrap_or(0);
    let mut v = vec![f.dom.zero(); size];
    for (i, lead) in top {
        v[i] = lead;
    }
    for root in roots(f, v)?.unwrap_or_default() {
        if root.is_zero() {
            exponentials(f, a, m - 1, so_far, out)?;
            continue;
        }
        let u = f.monomial(root, (m - 1) as usize);
        let next = twisted(f, a, &f.whole(u.clone()))?;
        exponentials(f, &next, m - 1, &f.plus(so_far, &u)?, out)?;
    }
    Ok(())
}

/// How often `p` divides `of`, and the rest.
fn without(f: &Field, of: &Poly, p: &Poly) -> Result<(i64, Poly)> {
    let (mut n, mut rest) = (0, of.clone());
    while f.degree(&rest) >= f.degree(p) && f.c.poly_is_zero(&f.c.poly_rem(&rest, p)?) {
        rest = f.divided(&rest, p)?;
        n += 1;
    }
    Ok((n, rest))
}

/// The exponents `r` of the solutions `p**r*(1 + ...)` at the zeros of `p`, of
/// those that differ by an integer the least.
fn exponents(f: &Field, a: &[Fraction], p: &Poly) -> Result<Vec<Coef>> {
    let slope = f.slope(p)?;
    let mut parts: Vec<(usize, i64, Poly)> = vec![];
    let mut power = f.one();
    for (i, a) in a.iter().enumerate() {
        if !f.is_zero(a) {
            let (above, num) = without(f, &a.num, p)?;
            let (below, den) = without(f, &a.den, p)?;
            let value = f.quotient_modulo(&f.times(&num, &power)?, &den, p)?;
            parts.push((i, i as i64 + below - above, value));
        }
        power = f.times(&power, &slope)?;
    }
    let top = parts.iter().map(|part| part.1).max();
    parts.retain(|part| Some(part.1) == top);
    // The condition for each power of `x` below the degree of `p`.
    let mut common: Option<Vec<Coef>> = None;
    for k in 0..f.degree(p) as usize {
        let of: Vec<(usize, Coef)> = parts
            .iter()
            .filter_map(|(i, _, value)| {
                let v = f.coefficients(value);
                let at = v.len().checked_sub(k + 1)?;
                (!v[at].is_zero()).then(|| (*i, v[at].clone()))
            })
            .collect();
        let Some(here) = roots(f, indicial(f, &of))? else {
            continue;
        };
        common = Some(match common {
            None => here,
            Some(v) => v.into_iter().filter(|r| here.contains(r)).collect(),
        });
    }
    let mut least: Vec<Coef> = vec![];
    for r in common.unwrap_or_default() {
        let apart = |s: &Coef| f.as_integer(&f.dom.sub(&r, s));
        match least.iter().position(|s| apart(s).is_some()) {
            Some(k) if apart(&least[k]).is_some_and(|n| n < 0) => least[k] = r,
            Some(_) => (),
            None => least.push(r),
        }
    }
    Ok(least)
}

/// The solutions `exp(Integral(u))*product(p**r)*P`.
fn hyperexponential(f: &Field, a: &[Fraction]) -> Result<Vec<Hyperexponential>> {
    let c = f.c;
    let Some(last) = a.last() else {
        return Ok(vec![]);
    };
    // The singular points.
    let mut poles = f.one();
    for b in a {
        let quotient = f.fraction(f.times(&b.num, &last.den)?, f.times(&b.den, &last.num)?)?;
        poles = c.poly_lcm2(&poles, &quotient.den)?;
    }
    let poles: Vec<Poly> = if f.degree(&poles) > 0 {
        f.factors(&poles)?.into_iter().map(|(p, _)| p).collect()
    } else {
        vec![]
    };
    let mut grown = vec![];
    exponentials(f, a, GROWTH, &f.poly(vec![]), &mut grown)?;
    let mut out: Vec<Hyperexponential> = vec![];
    for (u, rest) in grown {
        // The powers of `x` at infinity.
        let ends = roots(f, indicial(f, &largest(f, &rest, -1)))?.unwrap_or_default();
        let mut choices: Vec<Vec<Coef>> = vec![vec![]];
        for p in &poles {
            let here = exponents(f, &rest, p)?;
            choices = choices
                .iter()
                .flat_map(|v| {
                    here.iter().map(move |r| {
                        let mut v = v.clone();
                        v.push(r.clone());
                        v
                    })
                })
                .take(MANY)
                .collect();
        }
        for choice in choices {
            let mut total = f.dom.zero();
            let mut slope = f.zero();
            for (p, r) in poles.iter().zip(&choice) {
                total = f.dom.add(&total, &f.dom.mul(r, &f.int(f.degree(p))));
                let part = f.fraction(f.slope(p)?, p.clone())?;
                slope = f.sum(&slope, &f.multiple(&part, r))?;
            }
            let degree = ends
                .iter()
                .filter_map(|e| f.as_integer(&f.dom.sub(e, &total)))
                .filter(|d| (0..=DEGREE).contains(d))
                .max();
            let Some(degree) = degree else { continue };
            let inner = twisted(f, &rest, &slope)?;
            for p in f.polynomial_solutions(&inner, degree as usize)? {
                let mut value = Factored::one(c);
                for (pole, r) in poles.iter().zip(&choice) {
                    value = value.with(f, pole, &f.constant(r))?;
                }
                let growth = primitive(c, &f.expression(&u), &f.x)?;
                value = value.with_polynomial(f, &p, &c.one())?;
                value = value.with_exponential(f, &growth, &c.one())?;
                let whole = f.sum(&f.whole(u.clone()), &slope)?;
                let of_p = f.fraction(f.slope(&p)?, p)?;
                out.push(Hyperexponential {
                    slope: f.sum(&whole, &of_p)?,
                    value: value.expression(c)?,
                });
            }
        }
    }
    out.sort_by_key(|h| c.count_ops(&h.value));
    Ok(out)
}

/// The shorter one of a product and its expanded form.
fn product(c: &Context, a: &Expr, b: &Expr) -> Result<Expr> {
    let whole = m2(c, a, b);
    if has_integral(&whole) {
        return Ok(whole);
    }
    let plain = expand(c, &powsimp_exp_deep(c, &expand(c, &whole)?))?;
    Ok(if c.count_ops(&plain) <= c.count_ops(&whole) {
        plain
    } else {
        whole
    })
}

fn solve_operator(f: &Field, a: &[Fraction], right: &[Expr]) -> Result<Option<Solved>> {
    bela_core::interrupt::check_work()?;
    let (c, x) = (f.c, &f.x);
    let expressions: Vec<Expr> = a.iter().map(|a| f.fraction_expression(a)).collect();
    match a.len() {
        0 | 1 => return Ok(None),
        2 => {
            let slope = neg(c, &div(c, &expressions[0], &expressions[1]));
            let y = Factored::one(c)
                .with_exponential(f, &primitive(c, &slope, x)?, &c.one())?
                .expression(c)?;
            let mut particular = vec![];
            for g in right {
                let inner = div(c, g, &m2(c, &expressions[1], &y));
                particular.push(product(c, &y, &antiderivative(c, &inner, x)?)?);
            }
            return Ok(Some(Solved {
                basis: vec![y],
                particular,
            }));
        }
        3 => {
            let Answer::Solved(values, _) = super::solve(c, x, &expressions, &c.zero())? else {
                return Ok(None);
            };
            let mut particular = vec![];
            for g in right {
                if g.is_zero() {
                    particular.push(c.zero());
                    continue;
                }
                let Answer::Solved(_, Some(found)) = super::solve(c, x, &expressions, g)? else {
                    return Ok(None);
                };
                particular.push(found);
            }
            return Ok(Some(Solved {
                basis: values.to_vec(),
                particular,
            }));
        }
        _ => (),
    }
    let first = bela_par::work::limited(SHARE, || by_right_factor(f, a, right));
    let stopped = first.is_none();
    let first = match first {
        Some((found, _)) => found?,
        None => {
            let _ = crate::build::take_pending_error();
            bela_core::interrupt::check_work()?;
            None
        }
    };
    let integrals = |s: &Solved| s.basis.iter().chain(&s.particular).any(has_integral);
    if first.as_ref().is_some_and(|s| !integrals(s)) {
        return Ok(first);
    }
    let second = by_left_factor(f, a, right)?;
    Ok(match (first, second) {
        (Some(_), Some(second)) if !integrals(&second) => Some(second),
        (Some(first), _) => Some(first),
        (None, None) if stopped => by_right_factor(f, a, right)?,
        (None, second) => second,
    })
}

/// From a solution `known`, by `y = known*Integral(v)`.
fn by_right_factor(f: &Field, a: &[Fraction], right: &[Expr]) -> Result<Option<Solved>> {
    let (c, x) = (f.c, &f.x);
    let Some(known) = hyperexponential(f, a)?.into_iter().next() else {
        return Ok(None);
    };
    let rest = twisted(f, a, &known.slope)?;
    let below: Vec<Expr> = right.iter().map(|g| div(c, g, &known.value)).collect();
    let Some(found) = solve_operator(f, &rest[1..], &below)? else {
        return Ok(None);
    };
    let back = |v: &Expr| -> Result<Expr> { product(c, &known.value, &antiderivative(c, v, x)?) };
    let particular = found.particular.iter().map(back).collect::<Result<_>>()?;
    let mut basis = vec![known.value.clone()];
    for v in &found.basis {
        basis.push(back(v)?);
    }
    Ok(Some(Solved { basis, particular }))
}

/// From an integrating factor, which is a solution of the adjoint equation.
fn by_left_factor(f: &Field, a: &[Fraction], right: &[Expr]) -> Result<Option<Solved>> {
    let (c, x) = (f.c, &f.x);
    let Some(factor) = hyperexponential(f, &adjoint(f, a)?)?.into_iter().next() else {
        return Ok(None);
    };
    // factor*sum(a[i]*y^(i)) is the derivative of factor*sum(q[j]*y^(j)).
    let mut q = vec![f.zero(); a.len() - 1];
    for j in (0..q.len()).rev() {
        q[j] = a[j + 1].clone();
        if let Some(above) = q.get(j + 1).cloned() {
            let change = f.sum(&f.derivative(&above)?, &f.product(&factor.slope, &above)?)?;
            q[j] = f.sum(&q[j], &f.times_int(&change, -1))?;
        }
    }
    let mut below = vec![div(c, &c.one(), &factor.value)];
    for g in right {
        let inner = antiderivative(c, &m2(c, &factor.value, g), x)?;
        below.push(product(c, &below[0], &inner)?);
    }
    let Some(mut found) = solve_operator(f, &q, &below)? else {
        return Ok(None);
    };
    found.basis.push(found.particular.remove(0));
    Ok(Some(found))
}

/// The integral of a sum of products, which is simpler than that of a product
/// of sums.
fn antiderivative(c: &Context, e: &Expr, x: &Expr) -> Result<Expr> {
    if e.is_zero() {
        return Ok(c.zero());
    }
    let plain = powsimp_exp_deep(c, &expand(c, &powsimp_exp_deep(c, e))?);
    primitive(c, &plain, x)
}

/// The solution of a linear equation of an order above two, with the constants
/// `k`, or none.
pub(in crate::ode) fn solve(
    c: &Context,
    equation: &Expr,
    func: &Expr,
    order: usize,
    k: &[Expr],
) -> Result<Option<Expr>> {
    let x = &func.args()[0];
    if !(3..=ORDER).contains(&order) || !is_symbol(x) {
        return Ok(None);
    }
    let Some(found) = linear_coefficients(c, equation, func, order)? else {
        return Ok(None);
    };
    let (a, forcing) = (found.terms, neg(c, &found.rhs));
    let Some((f, operator)) = Field::of(c, x, &a)? else {
        return Ok(None);
    };
    let run = || solve_operator(&f, &operator, std::slice::from_ref(&forcing));
    let found = bela_par::work::limited(WORK, run);
    bela_core::interrupt::check_work()?;
    let Some((found, _)) = found else {
        let _ = crate::build::take_pending_error();
        return Ok(None);
    };
    let Some(found) = found? else {
        return Ok(None);
    };
    let zero = c.zero();
    let right = found.basis.iter().map(|y| (y, &zero));
    for (y, g) in right.chain(found.particular.iter().map(|y| (y, &forcing))) {
        if c.count_ops(y) > LARGE || has_infinity(y) || !confirmed(c, x, &a, g, y)? {
            return Ok(None);
        }
    }
    let mut terms: Vec<Expr> = k
        .iter()
        .zip(&found.basis)
        .map(|(k, y)| m2(c, k, y))
        .collect();
    terms.extend(found.particular);
    Ok(Some(eq(c, func, &add(c, terms))?))
}
