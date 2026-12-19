//! Truncated Taylor series with ball coefficients: `c[k]` encloses
//! f^(k)(t0)/k! for every point t0 of the input ball. Evaluating at a point
//! gives exact-arithmetic coefficients; evaluating at an interval gives the
//! enclosure of a coefficient over it, which bounds a Lagrange remainder.
//! Only real-analytic elementary heads are supported; anything else is
//! `Unsupported`, never a guess.
use crate::{Failure, MAX_NODES, Result};
use std::collections::HashMap;
use bela_ball::{Ball, Precision};
use bela_core::{Expr, Func, Node, Number, Special};

pub(crate) type Series = Vec<Ball>;

fn zero() -> Ball {
    Ball::integer(0).expect("zero")
}

fn scale(a: &Ball, n: i64, p: Precision) -> Result<Ball> {
    Ok(a.mul(&Ball::integer(n)?, p)?)
}

fn divide(a: &Ball, n: i64, p: Precision) -> Result<Ball> {
    Ok(a.div(&Ball::integer(n)?, p)?)
}

fn constant(value: Ball, order: usize) -> Series {
    let mut s = vec![zero(); order + 1];
    s[0] = value;
    s
}

fn add(a: &Series, b: &Series, p: Precision) -> Result<Series> {
    a.iter().zip(b).map(|(x, y)| Ok(x.add(y, p)?)).collect()
}

fn mul(a: &Series, b: &Series, p: Precision) -> Result<Series> {
    let mut out = vec![zero(); a.len()];
    for (k, slot) in out.iter_mut().enumerate() {
        for j in 0..=k {
            *slot = slot.add(&a[j].mul(&b[k - j], p)?, p)?;
        }
    }
    Ok(out)
}

fn div(a: &Series, b: &Series, p: Precision) -> Result<Series> {
    let mut q: Series = Vec::with_capacity(a.len());
    for k in 0..a.len() {
        let mut v = a[k].clone();
        for j in 1..=k {
            v = v.sub(&b[j].mul(&q[k - j], p)?, p)?;
        }
        q.push(v.div(&b[0], p)?);
    }
    Ok(q)
}

fn exp(u: &Series, p: Precision) -> Result<Series> {
    let mut e = vec![u[0].exp(p)?];
    for k in 1..u.len() {
        let mut s = zero();
        for j in 1..=k {
            s = s.add(&scale(&u[j], j as i64, p)?.mul(&e[k - j], p)?, p)?;
        }
        e.push(divide(&s, k as i64, p)?);
    }
    Ok(e)
}

fn log(u: &Series, p: Precision) -> Result<Series> {
    let mut l = vec![u[0].log(p)?];
    for k in 1..u.len() {
        let mut s = zero();
        for j in 1..k {
            s = s.add(&scale(&l[j], j as i64, p)?.mul(&u[k - j], p)?, p)?;
        }
        l.push(u[k].sub(&divide(&s, k as i64, p)?, p)?.div(&u[0], p)?);
    }
    Ok(l)
}

fn sin_cos(u: &Series, p: Precision) -> Result<(Series, Series)> {
    let (mut s, mut c) = (vec![u[0].sin(p)?], vec![u[0].cos(p)?]);
    for k in 1..u.len() {
        let (mut a, mut b) = (zero(), zero());
        for j in 1..=k {
            let ju = scale(&u[j], j as i64, p)?;
            a = a.add(&ju.mul(&c[k - j], p)?, p)?;
            b = b.add(&ju.mul(&s[k - j], p)?, p)?;
        }
        s.push(divide(&a, k as i64, p)?);
        c.push(divide(&b, k as i64, p)?.neg());
    }
    Ok((s, c))
}

// u^a for a constant exponent, from u * (u^a)' = a * u' * u^a.
fn power(u: &Series, a: &Ball, p: Precision) -> Result<Series> {
    let first = if a.is_exact() && a.midpoint().is_zero() {
        Ball::integer(1)?
    } else {
        u[0].log(p)?.mul(a, p)?.exp(p)?
    };
    let mut out = vec![first];
    for k in 1..u.len() {
        let mut s = zero();
        for j in 1..=k {
            // ((a + 1) j - k) u_j w_{k-j}
            let factor = a
                .add(&Ball::integer(1)?, p)?
                .mul(&Ball::integer(j as i64)?, p)?;
            let factor = factor.sub(&Ball::integer(k as i64)?, p)?;
            s = s.add(&factor.mul(&u[j], p)?.mul(&out[k - j], p)?, p)?;
        }
        out.push(s.div(&scale(&u[0], k as i64, p)?, p)?);
    }
    Ok(out)
}

fn integer_power(u: &Series, n: i64, p: Precision) -> Result<Series> {
    let mut base = if n < 0 {
        div(&constant(Ball::integer(1)?, u.len() - 1), u, p)?
    } else {
        u.clone()
    };
    let mut n = n.unsigned_abs();
    let mut out = constant(Ball::integer(1)?, u.len() - 1);
    while n > 0 {
        if n & 1 == 1 {
            out = mul(&out, &base, p)?;
        }
        n >>= 1;
        if n > 0 {
            base = mul(&base, &base, p)?;
        }
    }
    Ok(out)
}

// atan(u) = ∫ u' / (1 + u²).
fn atan(u: &Series, p: Precision) -> Result<Series> {
    let order = u.len() - 1;
    let one = constant(Ball::integer(1)?, order);
    let w = div(&derivative(u, p)?, &add(&one, &mul(u, u, p)?, p)?, p)?;
    let mut out = vec![u[0].atan(p)?];
    for k in 1..=order {
        out.push(divide(&w[k - 1], k as i64, p)?);
    }
    Ok(out)
}

fn derivative(u: &Series, p: Precision) -> Result<Series> {
    let mut d = Vec::with_capacity(u.len());
    for k in 0..u.len() {
        d.push(if k + 1 < u.len() {
            scale(&u[k + 1], (k + 1) as i64, p)?
        } else {
            zero()
        });
    }
    Ok(d)
}

/// The Taylor series of `f` in `x` around `at` (a point or an interval),
/// through degree `order`.
pub(crate) fn series(f: &Expr, x: &Expr, at: &Ball, order: usize, p: Precision) -> Result<Series> {
    series_bound(f, x, at, order, p, &HashMap::new())
}

pub(crate) fn series_bound(
    f: &Expr,
    x: &Expr,
    at: &Ball,
    order: usize,
    p: Precision,
    fixed: &HashMap<Expr, Ball>,
) -> Result<Series> {
    let mut values: HashMap<Expr, Series> = HashMap::new();
    let mut stack = vec![(f.clone(), false)];
    let mut fuel = MAX_NODES;
    while let Some((e, ready)) = stack.pop() {
        if values.contains_key(&e) {
            continue;
        }
        if !ready {
            if fuel == 0 {
                return Err(Failure::NodeBudget);
            }
            fuel -= 1;
            stack.push((e.clone(), true));
            if !matches!(
                e.node(),
                Node::Number(_) | Node::Special(_) | Node::Symbol(_)
            ) {
                for a in e.args().iter() {
                    stack.push((a.clone(), false));
                }
            }
            continue;
        }
        let arg = |i: usize| values[&e.args()[i]].clone();
        let s = match e.node() {
            Node::Symbol(_) if &e == x => {
                let mut s = constant(at.clone(), order);
                if order > 0 {
                    s[1] = Ball::integer(1)?;
                }
                s
            }
            Node::Symbol(_) => constant(
                fixed
                    .get(&e)
                    .ok_or(Failure::Unsupported("unbound symbol"))?
                    .clone(),
                order,
            ),
            Node::Number(_) | Node::Special(Special::Pi | Special::E | Special::EulerGamma) => {
                constant(crate::evaluate_at(&e, p.bits())?, order)
            }
            Node::Add(args) => {
                let mut s = constant(zero(), order);
                for a in args.iter() {
                    s = add(&s, &values[a], p)?;
                }
                s
            }
            Node::Mul(args) => {
                let mut s = constant(Ball::integer(1)?, order);
                for a in args.iter() {
                    s = mul(&s, &values[a], p)?;
                }
                s
            }
            Node::Pow([base, exponent]) => {
                let b = &values[base];
                let x_free = |s: &Series| {
                    s[1..]
                        .iter()
                        .all(|c| c.is_exact() && c.midpoint().is_zero())
                };
                match exponent.as_number() {
                    Some(Number::Integer(n)) if n.to_i64().is_some() => {
                        integer_power(b, n.to_i64().expect("small"), p)?
                    }
                    _ if x_free(&values[exponent]) => power(b, &values[exponent][0], p)?,
                    // b^g = exp(g log b) for a variable exponent.
                    _ => exp(&mul(&values[exponent], &log(b, p)?, p)?, p)?,
                }
            }
            Node::Func(fun, args) if args.len() == 1 => {
                let u = arg(0);
                match fun {
                    Func::Exp => exp(&u, p)?,
                    Func::Log => log(&u, p)?,
                    Func::Sin => sin_cos(&u, p)?.0,
                    Func::Cos => sin_cos(&u, p)?.1,
                    Func::Tan => {
                        let (s, c) = sin_cos(&u, p)?;
                        div(&s, &c, p)?
                    }
                    Func::Atan => atan(&u, p)?,
                    Func::Sinh | Func::Cosh | Func::Tanh => {
                        let a = exp(&u, p)?;
                        let b = exp(&u.iter().map(Ball::neg).collect(), p)?;
                        let two = constant(Ball::integer(2)?, order);
                        let minus = add(&a, &b.iter().map(Ball::neg).collect(), p)?;
                        let plus = add(&a, &b, p)?;
                        match fun {
                            Func::Sinh => div(&minus, &two, p)?,
                            Func::Cosh => div(&plus, &two, p)?,
                            _ => div(&minus, &plus, p)?,
                        }
                    }
                    _ => return Err(Failure::Unsupported("function in a numeric integrand")),
                }
            }
            _ => return Err(Failure::Unsupported("expression in a numeric integrand")),
        };
        values.insert(e, s);
    }
    Ok(values.remove(f).expect("root evaluated"))
}
