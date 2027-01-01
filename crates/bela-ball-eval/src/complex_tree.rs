//! Bounded evaluation of the original tree with rectangular complex balls.
use crate::{Failure, MAX_NODES, Result};
use bela_ball::{Ball, ComplexBall as C, Precision};
use bela_core::{Compound, Expr, Func, Node, Number, Special};
use std::collections::HashMap;

/// The fractions that a power takes a root for.
const MAX_DEGREE: u32 = 12;
const MAX_NUMERATOR: i64 = 64;

/// What a function gets for a value on its branch cut.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum OnCuts {
    /// None.
    Nothing,
    /// Powers of a negative number have their principal value.
    Powers,
    /// The inverse functions have theirs too.
    Everything,
}

pub(crate) fn evaluate(
    root: &Expr,
    p: Precision,
    bindings: &[(Expr, C)],
    on_cuts: OnCuts,
) -> Result<C> {
    let mut stack = vec![(root, false)];
    let mut values: HashMap<&Expr, Option<C>> = HashMap::new();
    let mut visits = 0;
    while let Some((e, ready)) = stack.pop() {
        if values.contains_key(e) {
            continue;
        }
        if matches!(e.node(), Node::Compound(Compound::CRootOf, _)) {
            let value = bindings
                .iter()
                .find(|(root, _)| root == e)
                .ok_or(Failure::Unsupported("unbound algebraic root"))?;
            values.insert(e, Some(value.1.clone()));
            continue;
        }
        if !ready {
            visits += 1;
            if visits > MAX_NODES || stack.len() + e.args().len() > 4 * MAX_NODES {
                return Err(Failure::NodeBudget);
            }
            stack.push((e, true));
            stack.extend(e.args().iter().rev().map(|a| (a, false)));
            continue;
        }
        let get = |a: &Expr| {
            values
                .get(a)
                .and_then(Option::as_ref)
                .ok_or(Failure::Unsupported("non-scalar operand"))
        };
        let tuple = |a: &Expr| -> Result<Vec<C>> {
            if !matches!(
                a.node(),
                Node::Compound(Compound::Tuple | Compound::TupleArg, _)
            ) {
                return Err(Failure::Unsupported("hypergeometric parameter shape"));
            }
            a.args().iter().map(|arg| get(arg).cloned()).collect()
        };
        let value = match e.node() {
            Node::Number(n) => C::real(crate::tree::number(n, p)?)?,
            Node::Symbol(_) => bindings
                .iter()
                .find(|(x, _)| x == e)
                .ok_or(Failure::Unsupported("unbound symbol"))?
                .1
                .clone(),
            Node::Special(Special::ImaginaryUnit) => C::i()?,
            Node::Special(Special::Pi) => C::real(Ball::pi(p)?)?,
            Node::Special(Special::E) => C::integer(1)?.exp(p)?,
            Node::Special(Special::EulerGamma) => C::real(Ball::euler_gamma(p)?)?,
            Node::Add(a) | Node::Mul(a) => {
                let add = matches!(e.node(), Node::Add(_));
                let mut v = C::integer(if add { 0 } else { 1 })?;
                for x in a {
                    v = if add {
                        v.add(get(x)?, p)?
                    } else {
                        v.mul(get(x)?, p)?
                    };
                }
                v
            }
            Node::Pow([a, b]) => {
                if let Node::Number(Number::Integer(n)) = b.node() {
                    get(a)?.pow_integer(
                        n.to_i64()
                            .ok_or(Failure::Unsupported("integer exponent budget"))?,
                        p,
                    )?
                } else {
                    let base = get(a)?;
                    let on_the_axis =
                        on_cuts != OnCuts::Nothing && crate::principal::is_negative(base)?;
                    // A root takes a few products, and a logarithm with its
                    // exponential a series each.
                    let fraction = match b.node() {
                        Node::Number(Number::Rational(r)) => r
                            .numer()
                            .to_i64()
                            .zip(r.denom().to_i64().and_then(|q| u32::try_from(q).ok()))
                            .filter(|(n, q)| n.abs() <= MAX_NUMERATOR && *q <= MAX_DEGREE),
                        _ => None,
                    };
                    match fraction {
                        Some((n, q)) if on_the_axis => {
                            C::root_of_negative(&base.re, q, p)?.pow_integer(n, p)?
                        }
                        Some((n, q)) => base.root(q, p)?.pow_integer(n, p)?,
                        None if on_the_axis => {
                            // A rectangle known to lie on the negative axis uses
                            // Arg = pi; one merely overlapping the cut cannot.
                            let log = C {
                                re: base.re.neg().log(p)?,
                                im: Ball::pi(p)?,
                            };
                            log.mul(get(b)?, p)?.exp(p)?
                        }
                        None => base.pow(get(b)?, p)?,
                    }
                }
            }
            Node::Compound(Compound::Tuple | Compound::TupleArg, _) => {
                values.insert(e, None);
                continue;
            }
            Node::Func(Func::Hyper, a) if a.len() == 3 => {
                get(&a[2])?.hypergeometric(&tuple(&a[0])?, &tuple(&a[1])?, p)?
            }
            Node::Func(f, a) if a.len() == 1 => {
                let x = get(&a[0])?;
                match function(*f, x, p) {
                    Err(Failure::Ball(bela_ball::Error::OutsideRealBranch))
                        if on_cuts == OnCuts::Everything =>
                    {
                        crate::principal::inverse(*f, x, p)?
                            .ok_or(Failure::Ball(bela_ball::Error::OutsideRealBranch))?
                    }
                    value => value?,
                }
            }
            Node::Func(f, a) if crate::supports_special(*f, a.len()) => {
                let args = a
                    .iter()
                    .map(|arg| get(arg).cloned())
                    .collect::<Result<Vec<_>>>()?;
                crate::special::evaluate(*f, &args, p)?
            }
            _ => return Err(Failure::Unsupported("complex expression head")),
        };
        values.insert(e, Some(value));
    }
    values
        .remove(root)
        .flatten()
        .ok_or(Failure::Unsupported("non-scalar expression"))
}

/// The value of a function of one argument, away from its branch cuts.
fn function(f: Func, x: &C, p: Precision) -> Result<C> {
    if crate::supports_special(f, 1) {
        return crate::special::evaluate(f, std::slice::from_ref(x), p);
    }
    Ok(match f {
        Func::Exp => x.exp(p)?,
        Func::Log => x.log(p)?,
        Func::Sin => x.sin(p)?,
        Func::Cos => x.cos(p)?,
        Func::Tan => x.sin(p)?.div(&x.cos(p)?, p)?,
        Func::Asin => x.asin(p)?,
        Func::Acos => x.acos(p)?,
        Func::Atan => x.atan(p)?,
        Func::Abs => C::real(x.abs(p)?)?,
        Func::Conjugate => x.conj(),
        Func::Re => C::real(x.re.clone())?,
        Func::Im => C::real(x.im.clone())?,
        Func::Arg => C::real(x.log(p)?.im)?,
        Func::Sec => C::integer(1)?.div(&x.cos(p)?, p)?,
        Func::Csc => C::integer(1)?.div(&x.sin(p)?, p)?,
        Func::Cot => x.cos(p)?.div(&x.sin(p)?, p)?,
        Func::Sinh | Func::Cosh | Func::Tanh | Func::Coth | Func::Sech | Func::Csch => {
            let one = || C::integer(1);
            match f {
                Func::Sinh => x.sinh(p)?,
                Func::Cosh => x.cosh(p)?,
                Func::Tanh => x.sinh(p)?.div(&x.cosh(p)?, p)?,
                Func::Coth => x.cosh(p)?.div(&x.sinh(p)?, p)?,
                Func::Sech => one()?.div(&x.cosh(p)?, p)?,
                _ => one()?.div(&x.sinh(p)?, p)?,
            }
        }
        _ => return Err(Failure::Unsupported("complex function head")),
    })
}
