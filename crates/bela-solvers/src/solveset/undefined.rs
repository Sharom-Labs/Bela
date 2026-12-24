//! Points where an equation is undefined. Rewriting and simplifying it can
//! remove its poles, and then the solutions of the new equation include them:
//! `sin(x)*csc(x) = 1` holds everywhere except at the multiples of pi.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_sets::prelude::ConditionContext as _;
#[allow(unused_imports)]
use bela_sets::prelude::*;

use crate::Context;
use crate::assume::{Fact, ask, facts};
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Func, Node, Special};
use crate::set_node::{is_finiteset, set_kind};
use crate::util::has;

/// The longest period in the index of an image set that is tested.
const PERIOD: i64 = 24;

/// What must not be zero for `f` to be defined, and whether that is all.
fn divisors(c: &Context, f: &Expr, symbol: &Expr) -> Result<(Vec<Expr>, bool)> {
    let (mut out, mut all): (Vec<Expr>, bool) = (vec![], true);
    let mut stack = vec![f.clone()];
    while let Some(e) = stack.pop() {
        if !has(&e, symbol) {
            continue;
        }
        match e.node() {
            // A piece may be undefined where another one counts.
            Node::Func(Func::Piecewise, _) => continue,
            Node::Add(_)
            | Node::Mul(_)
            | Node::Pow(_)
            | Node::Func(..)
            | Node::Compound(Compound::Equality, _) => stack.extend(e.args().iter().cloned()),
            _ => continue,
        }
        let divisor = match e.node() {
            Node::Pow([base, exponent]) if has(base, symbol) => {
                match ask(exponent, Fact::Negative) {
                    Some(true) => base.clone(),
                    _ => continue,
                }
            }
            Node::Func(g, a) => match g {
                Func::Tan | Func::Sec => c.func(Func::Cos, std::slice::from_ref(&a[0]))?,
                Func::Cot | Func::Csc => c.func(Func::Sin, std::slice::from_ref(&a[0]))?,
                Func::Tanh | Func::Sech => c.func(Func::Cosh, std::slice::from_ref(&a[0]))?,
                Func::Coth | Func::Csch => c.func(Func::Sinh, std::slice::from_ref(&a[0]))?,
                Func::Log | Func::Asech | Func::Acsch => a[0].clone(),
                Func::Atanh | Func::Acoth => c.sub(&c.pow(&a[0], &c.int(2))?, &c.one())?,
                Func::Atan | Func::Acot => c.add([c.pow(&a[0], &c.int(2))?, c.one()])?,
                Func::Gamma
                | Func::LogGamma
                | Func::Polygamma
                | Func::Digamma
                | Func::Trigamma
                | Func::Multigamma
                | Func::Lowergamma
                | Func::Uppergamma
                | Func::Zeta
                | Func::Beta => {
                    all = false;
                    continue;
                }
                _ => continue,
            },
            _ => continue,
        };
        if has(&divisor, symbol) && !out.contains(&divisor) {
            out.push(divisor);
        }
    }
    Ok((out, all))
}

/// Whether the period of the index `n` in every trigonometric function and
/// exponential of `e` is known to divide `PERIOD`, with `n` nowhere else.
fn is_periodic(c: &Context, e: &Expr, n: &Expr) -> Result<bool> {
    if !has(e, n) {
        return Ok(true);
    }
    let argument = match e.node() {
        Node::Func(Func::Sin | Func::Cos, a) => a[0].clone(),
        Node::Func(Func::Exp | Func::Sinh | Func::Cosh, a) => c.div(&a[0], &c.imaginary_unit())?,
        Node::Pow([base, x]) if matches!(base.node(), Node::Special(Special::E)) => {
            c.div(x, &c.imaginary_unit())?
        }
        Node::Add(_) | Node::Mul(_) => {
            for a in e.args() {
                if !is_periodic(c, a, n)? {
                    return Ok(false);
                }
            }
            return Ok(true);
        }
        Node::Pow([base, x]) if !has(x, n) => return is_periodic(c, base, n),
        _ => return Ok(false),
    };
    let argument = c.expand(&argument)?;
    let step = c.sub(
        &c.subs(&argument, n, &c.add([n.clone(), c.one()])?)?,
        &argument,
    )?;
    let turns = c.expand(&c.div(&c.mul([c.int(PERIOD), step])?, &c.mul([c.int(2), c.pi()])?)?)?;
    Ok(facts(&turns).integer() == Some(true))
}

/// The members of an image set, or of a larger one, written with one index: a
/// few cases that cover all of them, and whether the index is an integer.
fn cases(c: &Context, set: &Expr) -> Result<Option<(Vec<(Expr, Expr)>, bool)>> {
    let one_variable = |set: &Expr| -> Result<Option<(Expr, Expr)>> {
        if set_kind(set) != Some(Compound::ImageSet) || set.args().len() != 2 {
            return Ok(None);
        }
        let variables = c.lambda_variables(&set.args()[0])?;
        let (_, member) = c.lambda_parts(&set.args()[0])?;
        Ok(match variables.as_slice() {
            [variable] => Some((variable.clone(), member)),
            _ => None,
        })
    };
    let Some((mut variable, mut member)) = one_variable(set)? else {
        return Ok(None);
    };
    let mut base = set.args()[1].clone();
    loop {
        // What holds for one of the sets holds for their intersection.
        if set_kind(&base) == Some(Compound::Intersection)
            && let Some(part) = base
                .args()
                .iter()
                .find(|part| set_kind(part) == Some(Compound::ImageSet))
        {
            base = part.clone();
        }
        let Some((inner, value)) = one_variable(&base)? else {
            break;
        };
        member = c.subs(&member, &variable, &value)?;
        variable = inner;
        base = base.args()[1].clone();
    }
    let within = |kind| -> Result<bool> {
        Ok(c.set_is_subset(&base, &c.set_singleton(kind))? == Some(true))
    };
    if within(Compound::Integers)? {
        let index = c.dummy(
            Some("n"),
            &[(Fact::Integer, true), (Fact::Positive, true)],
            None,
        )?;
        let mut cases = vec![
            (index.clone(), c.subs(&member, &variable, &index)?),
            (index.clone(), c.subs(&member, &variable, &c.neg(&index)?)?),
        ];
        if !crate::set_node::is_false(&c.set_contains(&base, &c.zero())?) {
            cases.push((index, c.subs(&member, &variable, &c.zero())?));
        }
        return Ok(Some((cases, true)));
    }
    for (kind, fact) in [
        (Compound::Reals, Fact::Real),
        (Compound::Complexes, Fact::Complex),
    ] {
        if within(kind)? {
            let index = c.dummy(Some("n"), &[(fact, true)], None)?;
            let member = c.subs(&member, &variable, &index)?;
            return Ok(Some((vec![(index, member)], false)));
        }
    }
    Ok(None)
}

/// Whether `value` is zero for all values of its index, or for none.
fn zero_everywhere(c: &Context, value: &Expr, index: &Expr, integer: bool) -> Result<Option<bool>> {
    if let Some(zero) = facts(value).zero() {
        return Ok(Some(zero));
    }
    if !integer || !is_periodic(c, value, index)? {
        return Ok(None);
    }
    let mut zeros = 0;
    for k in 1..=PERIOD {
        match c.vanishes(&c.subs(value, index, &c.int(k))?)? {
            Some(true) => zeros += 1,
            Some(false) => {}
            None => return Ok(None),
        }
    }
    Ok(match zeros {
        0 => Some(false),
        PERIOD => Some(true),
        _ => None,
    })
}

/// The members of `set` where none of `divisors` is zero.
fn outside(
    c: &Context,
    divisors: &[Expr],
    symbol: &Expr,
    set: &Expr,
    domain: &Expr,
) -> Result<Expr> {
    if divisors.is_empty() {
        return Ok(set.clone());
    }
    match set_kind(set) {
        Some(Compound::EmptySet | Compound::ConditionSet) => return Ok(set.clone()),
        Some(Compound::Union) => {
            let parts = set
                .args()
                .iter()
                .map(|part| outside(c, divisors, symbol, part, domain))
                .collect::<Result<Vec<_>>>()?;
            return c.set_union(parts, true);
        }
        Some(Compound::Complement)
            if is_finiteset(&set.args()[0])
                || matches!(
                    set_kind(&set.args()[0]),
                    Some(Compound::ConditionSet | Compound::Union | Compound::Intersection)
                ) =>
        {
            let kept = outside(c, divisors, symbol, &set.args()[0], domain)?;
            return if kept == set.args()[0] {
                Ok(set.clone())
            } else {
                c.set_complement(&kept, &set.args()[1], true)
            };
        }
        Some(Compound::Intersection) if set.args().iter().any(is_finiteset) => {
            let mut parts = set.args().to_vec();
            for part in &mut parts {
                if is_finiteset(part) {
                    *part = outside(c, divisors, symbol, part, domain)?;
                }
            }
            return c.set_intersection(parts, true);
        }
        _ => {}
    }
    if is_finiteset(set) {
        let mut kept = vec![];
        'members: for member in c.elements(set).to_vec() {
            if !bela_polytools::rootof::is_rootof(&member) {
                for d in divisors {
                    if facts(&c.subs(d, symbol, &member)?).zero() == Some(true) {
                        continue 'members;
                    }
                }
            }
            kept.push(member);
        }
        return c.finite_set(kept, true);
    }
    let image = cases(c, set)?;
    let mut result = set.clone();
    for d in divisors {
        if let Some((cases, integer)) = &image {
            let mut zero = vec![];
            for (index, member) in cases {
                zero.push(zero_everywhere(
                    c,
                    &c.subs(d, symbol, member)?,
                    index,
                    *integer,
                )?);
            }
            if zero.iter().all(|zero| *zero == Some(false)) {
                continue;
            }
            if zero.iter().all(|zero| *zero == Some(true)) {
                return Ok(c.empty_set());
            }
        }
        let excluded = c.solveset_inner(d, symbol, domain, false)?;
        // Already taken out by the method that solved the equation.
        let known = if set_kind(set) == Some(Compound::Complement) {
            let taken = &set.args()[1];
            let parts = match set_kind(taken) {
                Some(Compound::Union) => taken.args(),
                _ => std::slice::from_ref(taken),
            };
            let mut known = c.set_is_subset(&excluded, taken)? == Some(true);
            for part in parts {
                known = known || c.dummy_eq(&excluded, part)?;
            }
            known
        } else {
            false
        };
        if !known {
            result = c.set_complement(&result, &excluded, true)?;
        }
    }
    Ok(result)
}

/// `solutions` of `f = 0` without the points where `f` is undefined.
pub(super) fn without_undefined(
    c: &Context,
    f: &Expr,
    symbol: &Expr,
    solutions: Expr,
    domain: &Expr,
) -> Result<Expr> {
    let relation = matches!(f.node(), Node::Compound(k, _) if k.is_relational());
    let equality = matches!(f.node(), Node::Compound(Compound::Equality, _));
    if set_kind(&solutions) == Some(Compound::EmptySet)
        || relation && !equality
        || !equality && !crate::build::logic::is_expr(f)
        || c.set_is_subset(domain, &c.complexes())? != Some(true)
    {
        return Ok(solutions);
    }
    let conditional = |base: &Expr| {
        let equation = if equality {
            f.clone()
        } else {
            c.relational(Compound::Equality, f, &c.zero())?
        };
        c.condition_set(symbol, &equation, base)
    };
    let (divisors, all) = divisors(c, f, symbol)?;
    if !all
        && matches!(
            set_kind(&solutions),
            Some(Compound::Complexes | Compound::Reals | Compound::Interval)
        )
    {
        return conditional(&solutions);
    }
    match outside(c, &divisors, symbol, &solutions, domain) {
        Err(Error::NotImplemented(_) | Error::Unsupported(_)) => conditional(&solutions),
        other => other,
    }
}
