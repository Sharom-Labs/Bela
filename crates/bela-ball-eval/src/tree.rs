//! Iterative postorder evaluation: one immutable memo table per precision pass.
use crate::{Failure, MAX_NODES, Result};
use bela_ball::{Ball, ComplexBall, Dyadic, Int, Precision};
use bela_core::{Compound, Expr, Func, Node, Number, Special};
use std::collections::HashMap;

pub(crate) fn evaluate(
    expression: &Expr,
    bindings: &HashMap<Expr, Ball>,
    p: Precision,
    open_branch: bool,
) -> Result<Ball> {
    let mut fuel = MAX_NODES;
    evaluate_with_budget(expression, p, bindings, open_branch, &mut fuel, 0)
}

fn evaluate_with_budget(
    expression: &Expr,
    p: Precision,
    bindings: &HashMap<Expr, Ball>,
    open_branch: bool,
    fuel: &mut usize,
    depth: u32,
) -> Result<Ball> {
    if depth > 32 {
        return Err(Failure::NodeBudget);
    }
    let mut values: HashMap<Expr, Ball> = HashMap::new();
    let mut stack = vec![(expression.clone(), false)];
    while let Some((e, ready)) = stack.pop() {
        if values.contains_key(&e) {
            continue;
        }
        if !ready {
            if *fuel == 0 || stack.len() + e.args().len() > MAX_NODES * 4 {
                return Err(Failure::NodeBudget);
            }
            *fuel -= 1;
            if let Node::Compound(
                kind @ (Compound::Integral
                | Compound::NonElementaryIntegral
                | Compound::Sum
                | Compound::Product),
                _,
            ) = e.node()
            {
                let kind = kind.without_claim();
                let mut evaluate = |x: &Expr, extra: &HashMap<Expr, Ball>| {
                    let mut scope = bindings.clone();
                    scope.extend(extra.iter().map(|(k, v)| (k.clone(), v.clone())));
                    let mut own = MAX_NODES;
                    evaluate_with_budget(x, p, &scope, open_branch, &mut own, depth + 1)
                };
                let value = if kind == Compound::Integral {
                    crate::held::integral(&e, p, &mut evaluate)?
                } else {
                    crate::held::finite(&e, kind == Compound::Product, p, &mut evaluate)?
                };
                values.insert(e, value);
                continue;
            }
            if let Node::Func(Func::Piecewise, pairs) = e.node() {
                let mut chosen = None;
                for pair in pairs {
                    if *fuel == 0 {
                        return Err(Failure::NodeBudget);
                    }
                    *fuel -= 1;
                    let Node::Compound(Compound::ExprCondPair, args) = pair.node() else {
                        return Err(Failure::Unsupported("piecewise pair"));
                    };
                    let [value, condition] = args.as_ref() else {
                        return Err(Failure::Unsupported("piecewise pair"));
                    };
                    if decide(condition, p, bindings, open_branch, fuel, depth + 1)? {
                        chosen = Some(value);
                        break;
                    }
                }
                let value = evaluate_with_budget(
                    chosen.ok_or(Failure::Unsupported("no piecewise branch"))?,
                    p,
                    bindings,
                    open_branch,
                    fuel,
                    depth + 1,
                )?;
                values.insert(e, value);
                continue;
            }
            stack.push((e.clone(), true));
            for child in e.args().iter().rev() {
                if !values.contains_key(child) {
                    stack.push((child.clone(), false));
                }
            }
            continue;
        }
        let value = match e.node() {
            Node::Symbol(_) => bindings
                .get(&e)
                .ok_or(Failure::Unsupported("unbound symbol"))?
                .clone(),
            Node::Number(n) => number(n, p)?,
            Node::Special(Special::EulerGamma) => Ball::euler_gamma(p)?,
            Node::Special(Special::Pi) => Ball::pi(p)?,
            Node::Special(Special::E) => Ball::integer(1)?.exp(p)?,
            Node::Add(args) => {
                let mut sum = Ball::integer(0)?;
                for a in args {
                    sum = sum.add(
                        values
                            .get(a)
                            .ok_or(Failure::Unsupported("non-scalar operand"))?,
                        p,
                    )?;
                }
                sum
            }
            Node::Mul(args) => {
                let mut product = Ball::integer(1)?;
                for a in args {
                    product = product.mul(
                        values
                            .get(a)
                            .ok_or(Failure::Unsupported("non-scalar operand"))?,
                        p,
                    )?;
                }
                product
            }
            Node::Pow([base, exponent]) => {
                // One subexpression to a multiple of its own power: x**x,
                // or x**(-x) as 1/x**x is written.
                let self_power = match exponent.node() {
                    _ if base == exponent => Some(Ball::integer(1)?),
                    Node::Mul(factors) => match &factors[..] {
                        [c, b] if b == base && c.as_number().is_some() => values.get(c).cloned(),
                        _ => None,
                    },
                    _ => None,
                };
                let base = values
                    .get(base)
                    .ok_or(Failure::Unsupported("non-scalar base"))?;
                if open_branch
                    && !matches!(exponent.node(), Node::Number(Number::Integer(_)))
                    && crate::ball_sign(base)? != crate::Sign::Positive
                {
                    return Err(bela_ball::Error::NonPositiveLogarithm.into());
                }
                match self_power
                    .map(|c| self_power_from_zero(base, &c, p))
                    .transpose()?
                {
                    Some(Some(value)) => value,
                    _ => power(
                        base,
                        exponent,
                        values
                            .get(exponent)
                            .ok_or(Failure::Unsupported("non-scalar exponent"))?,
                        p,
                    )?,
                }
            }
            Node::Compound(Compound::Tuple | Compound::TupleArg, _) => continue,
            Node::Func(Func::Hyper, args) if args.len() == 3 => {
                let tuple = |arg: &Expr| -> Result<Vec<ComplexBall>> {
                    if !matches!(
                        arg.node(),
                        Node::Compound(Compound::Tuple | Compound::TupleArg, _)
                    ) {
                        return Err(Failure::Unsupported("hypergeometric parameter shape"));
                    }
                    arg.args()
                        .iter()
                        .map(|a| {
                            Ok(ComplexBall::real(
                                values
                                    .get(a)
                                    .ok_or(Failure::Unsupported(
                                        "non-scalar hypergeometric parameter",
                                    ))?
                                    .clone(),
                            )?)
                        })
                        .collect()
                };
                ComplexBall::real(
                    values
                        .get(&args[2])
                        .ok_or(Failure::Unsupported("non-scalar hypergeometric argument"))?
                        .clone(),
                )?
                .hypergeometric(&tuple(&args[0])?, &tuple(&args[1])?, p)?
                .re
            }
            Node::Func(f, args) if crate::supports_special(*f, args.len()) => {
                let a = args
                    .iter()
                    .map(|a| {
                        Ok(ComplexBall::real(
                            values
                                .get(a)
                                .ok_or(Failure::Unsupported(
                                    "non-scalar special function argument",
                                ))?
                                .clone(),
                        )?)
                    })
                    .collect::<Result<Vec<_>>>()?;
                crate::special::evaluate(*f, &a, p)?.re
            }
            Node::Func(f, args) if args.len() == 1 => {
                let x = values
                    .get(&args[0])
                    .ok_or(Failure::Unsupported("non-scalar argument"))?;
                match f {
                    Func::Exp => x.exp(p)?,
                    Func::Log => x.log(p)?,
                    Func::Sin => x.sin(p)?,
                    Func::Cos => x.cos(p)?,
                    Func::Asin => x.asin(p)?,
                    Func::Acos => x.acos(p)?,
                    Func::Atan => x.atan(p)?,
                    Func::Tan => x.sin(p)?.div(&x.cos(p)?, p)?,
                    Func::Cot => x.cos(p)?.div(&x.sin(p)?, p)?,
                    Func::Sec => Ball::integer(1)?.div(&x.cos(p)?, p)?,
                    Func::Csc => Ball::integer(1)?.div(&x.sin(p)?, p)?,
                    Func::Abs if !open_branch => x.abs()?,
                    Func::Abs => match crate::ball_sign(x)? {
                        crate::Sign::Positive => x.clone(),
                        crate::Sign::Negative => x.neg(),
                        _ => return Err(bela_ball::Error::OutsideRealBranch.into()),
                    },
                    Func::Sinh | Func::Cosh | Func::Tanh | Func::Coth | Func::Sech | Func::Csch => {
                        let a = x.exp(p)?;
                        let b = x.neg().exp(p)?;
                        let two = Ball::integer(2)?;
                        match f {
                            Func::Sinh => a.sub(&b, p)?.div(&two, p)?,
                            Func::Cosh => a.add(&b, p)?.div(&two, p)?,
                            Func::Tanh => a.sub(&b, p)?.div(&a.add(&b, p)?, p)?,
                            Func::Coth => a.add(&b, p)?.div(&a.sub(&b, p)?, p)?,
                            Func::Sech => two.div(&a.add(&b, p)?, p)?,
                            _ => two.div(&a.sub(&b, p)?, p)?,
                        }
                    }
                    _ => return Err(Failure::Unsupported("function head")),
                }
            }
            _ => return Err(Failure::Unsupported("expression head or free symbol")),
        };
        values.insert(e, value);
    }
    values
        .remove(expression)
        .ok_or(Failure::Unsupported("empty expression"))
}
fn decide(
    e: &Expr,
    p: Precision,
    bindings: &HashMap<Expr, Ball>,
    open: bool,
    fuel: &mut usize,
    depth: u32,
) -> Result<bool> {
    use bela_ball::Truth;
    if depth > 32 || *fuel == 0 {
        return Err(Failure::NodeBudget);
    }
    *fuel -= 1;
    let unknown = || Failure::Ball(bela_ball::Error::OutsideRealBranch);
    match e.node() {
        Node::Special(Special::True) => Ok(true),
        Node::Special(Special::False) => Ok(false),
        Node::Compound(f @ (Compound::And | Compound::Or), args) => {
            let and = *f == Compound::And;
            for child in args {
                if decide(child, p, bindings, open, fuel, depth + 1)? != and {
                    return Ok(!and);
                }
            }
            Ok(and)
        }
        Node::Compound(Compound::Not, args) if args.len() == 1 => {
            Ok(!decide(&args[0], p, bindings, open, fuel, depth + 1)?)
        }
        Node::Compound(
            f @ (Compound::Equality
            | Compound::Unequality
            | Compound::StrictLessThan
            | Compound::LessThan
            | Compound::StrictGreaterThan
            | Compound::GreaterThan),
            a,
        ) if a.len() == 2 => {
            let x = evaluate_with_budget(&a[0], p, bindings, open, fuel, depth + 1)?;
            let y = evaluate_with_budget(&a[1], p, bindings, open, fuel, depth + 1)?;
            let truth = if open {
                // At a boundary, exact equality of values does not certify a
                // fixed branch on an open neighborhood of the sample.
                let xy = x.less_than(&y)?;
                let yx = y.less_than(&x)?;
                if xy != Truth::True && yx != Truth::True {
                    return Err(unknown());
                }
                return Ok(match f {
                    Compound::Equality => false,
                    Compound::Unequality => true,
                    Compound::StrictLessThan | Compound::LessThan => xy == Truth::True,
                    _ => yx == Truth::True,
                });
            } else {
                match f {
                    Compound::Equality | Compound::Unequality => x.equal(&y)?,
                    Compound::StrictLessThan => x.less_than(&y)?,
                    Compound::LessThan => x.less_equal(&y)?,
                    Compound::StrictGreaterThan => y.less_than(&x)?,
                    _ => y.less_equal(&x)?,
                }
            };
            match truth {
                Truth::True => Ok(*f != Compound::Unequality),
                Truth::False => Ok(*f == Compound::Unequality),
                Truth::Unknown => Err(unknown()),
            }
        }
        _ => Err(Failure::Unsupported("piecewise condition")),
    }
}

pub(crate) fn number(n: &Number, p: Precision) -> Result<Ball> {
    Ok(match n {
        Number::Integer(i) => Ball::integer(i.to_big())?,
        Number::Rational(r) => Ball::rational(r.numer().to_big(), r.denom().to_big(), p)?,
        Number::Float(f) => {
            // A stored Float is an exact binary input, NOT a certificate that
            // its original decimal literal or an earlier approximation is exact.
            let m = f.mpf();
            if m.is_nan() || m.is_inf() || m.is_ninf() {
                return Err(Failure::Unsupported("nonfinite float"));
            }
            let e = m
                .exp
                .to_i64()
                .ok_or(Failure::Ball(bela_ball::Error::ExponentOverflow))?;
            let c = if m.sign == 0 { m.man.clone() } else { -&m.man };
            Ball::exact(Dyadic::new(c, e)?)
        }
    })
}
fn integer_power(base: &Ball, n: i64, p: Precision) -> Result<Ball> {
    let mut exponent = n.unsigned_abs();
    let mut factor = base.clone();
    let mut product = Ball::integer(1)?;
    while exponent != 0 {
        if exponent & 1 != 0 {
            product = product.mul(&factor, p)?;
        }
        exponent >>= 1;
        if exponent != 0 {
            factor = factor.mul(&factor, p)?;
        }
    }
    Ok(if n < 0 {
        Ball::integer(1)?.div(&product, p)?
    } else {
        product
    })
}
/// t**(c*t) over a ball [0, u] that reaches 0 (where t**(c*t) =
/// exp(c*t*log t) has the limit 1, its value 0**0): exp of c times the range
/// of t*log(t), which falls to -1/e at t = 1/e and rises on either side.
/// None for any other ball.
fn self_power_from_zero(base: &Ball, c: &Ball, p: Precision) -> Result<Option<Ball>> {
    let (low, high) = base.bounds()?;
    if !low.is_zero() || high.compare(&Dyadic::integer(0)?)? != std::cmp::Ordering::Greater {
        return Ok(None);
    }
    let u = Ball::exact(high);
    let at_u = u.mul(&u.log(p)?, p)?;
    let (at_u_low, at_u_high) = at_u.bounds()?;
    let zero = Dyadic::integer(0)?;
    // The minimum is u*log(u) when u <= 1/e (shown), else -1/e.
    let inverse_e = Ball::integer(-1)?.exp(p)?;
    let lower = if u.less_equal(&inverse_e)? == bela_ball::Truth::True {
        at_u_low
    } else {
        let minimum = inverse_e.neg().bounds()?.0;
        if minimum.compare(&at_u_low)? == std::cmp::Ordering::Less {
            minimum
        } else {
            at_u_low
        }
    };
    let upper = if at_u_high.compare(&zero)? == std::cmp::Ordering::Greater {
        at_u_high
    } else {
        zero
    };
    Ok(Some(Ball::from_bounds(lower, upper)?.mul(c, p)?.exp(p)?))
}

fn power(base: &Ball, syntax: &Expr, exponent: &Ball, p: Precision) -> Result<Ball> {
    if let Node::Number(Number::Integer(n)) = syntax.node() {
        if let Some(n) = n.to_i64() {
            return integer_power(base, n, p);
        }
        return Err(Failure::Unsupported(
            "integer power exceeds i64 exponent budget",
        ));
    }
    if let Node::Number(Number::Rational(r)) = syntax.node()
        && r.denom().to_i64() == Some(2)
        && matches!(r.numer().to_i64(), Some(1 | -1))
    {
        let root = base.sqrt(p)?;
        return Ok(if r.numer().is_negative() {
            Ball::integer(1)?.div(&root, p)?
        } else {
            root
        });
    }
    if base.is_exact()
        && base.midpoint().is_zero()
        && exponent.bounds()?.0.compare(&Dyadic::integer(0)?)? == std::cmp::Ordering::Greater
    {
        return Ok(Ball::integer(Int::from(0))?);
    }
    // General real powers use the principal positive-base definition. Negative
    // bases are accepted only for explicit integer powers above; no complex or
    // guessed odd-root continuation is introduced here.
    Ok(base.log(p)?.mul(exponent, p)?.exp(p)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// t**(c*t) over [0, u] holds the limit 1, the value at u and the
    /// extremum exp(-c/e) when 1/e <= u.
    #[test]
    fn self_power_range_holds_its_extreme_values() {
        let p = Precision::new(80).unwrap();
        let interval = |a: f64, b: f64| {
            let d = |v| Dyadic::from_f64(v).unwrap();
            Ball::from_bounds(d(a), d(b)).unwrap()
        };
        for c in [1, -1, 3] {
            for u in [0.125, 0.5, 2.0] {
                let scale = Ball::integer(c).unwrap();
                let range = self_power_from_zero(&interval(0.0, u), &scale, p)
                    .unwrap()
                    .expect("a ball reaching 0");
                let (low, high) = range.bounds().unwrap();
                let (low, high) = (low.round_f64(), high.round_f64());
                let mut points = vec![1.0, u.powf(f64::from(c) * u)];
                if u >= (-1f64).exp() {
                    points.push((-f64::from(c) * (-1f64).exp()).exp());
                }
                for v in points {
                    let slack = 1e-12 * v;
                    assert!(low <= v + slack && v - slack <= high, "{c} {u} {v}");
                }
            }
        }
        let away = interval(0.5, 1.0);
        let one = Ball::integer(1).unwrap();
        assert!(self_power_from_zero(&away, &one, p).unwrap().is_none());
    }
}
