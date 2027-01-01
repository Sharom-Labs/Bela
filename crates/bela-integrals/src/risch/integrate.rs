//! `risch_integrate`: the Risch algorithm for transcendental elementary
//! integrands, from the top monomial down.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::error::Error;
use crate::expr::{Context, Expr, Func, Node};
use crate::number::Number;

use super::basics::{frac_in, frac_in_pair, subs_seq};
use super::extension::{Case, DiffExt, HandleFirst};
use super::hyperexponential::integrate_hyperexponential;
use super::nonelementary::non_elementary_with_limits;
use super::poly as P;
use super::primitive::integrate_primitive;
use super::{RResult, RischError, not_impl};
use crate::rule_based::choose::size;
use crate::{Conds, IntegralHints};

/// The options of `risch_integrate`.
#[derive(Clone, Debug)]
pub struct RischOptions {
    pub handle_first: HandleFirst,
    pub rewrite_complex: Option<bool>,
    pub conds: Conds,
}

impl Default for RischOptions {
    fn default() -> Self {
        RischOptions {
            handle_first: HandleFirst::Log,
            rewrite_complex: None,
            conds: Conds::Piecewise,
        }
    }
}

/// `risch_integrate(f, x, extension, ..., separate_integral=True)`:
/// `(ans, i)` with the integral `ans + i`, `ans` elementary and `i` a
/// `NonElementaryIntegral` or 0.
pub fn risch_integrate_separate(
    c: &Context,
    f: &Expr,
    x: &Expr,
    extension: Option<DiffExt>,
    opts: &RischOptions,
) -> RResult<(Expr, Expr)> {
    use bela_polytools::coefficient_domain::needs_coefficient_validation;
    use bela_polytools::coefficient_domain::validate_coefficient_algorithm;
    // bela correction: log(a**b) is not b*log(a) (see logpow.rs).
    if extension.is_none() && !bela_polytools::coefficient_domain::coefficient_validation_active() {
        let held = super::logpow::log_power_constants(c, f, x)?;
        if !held.is_empty() {
            let map: crate::hash::ExprMap<Expr> = held
                .iter()
                .map(|(l, r, _, _)| (l.clone(), r.clone()))
                .collect();
            let g = crate::subs::xreplace(std::slice::from_ref(f), &map)?
                .pop()
                .unwrap();
            let (r, i) = risch_integrate_separate(c, &g, x, None, opts)?;
            let r = super::logpow::restore_log_power_constants(c, &r, &held)?;
            let i = if i.is_zero() {
                i
            } else {
                let back: crate::hash::ExprMap<Expr> = held
                    .iter()
                    .map(|(_, _, k, v)| (k.clone(), v.clone()))
                    .collect();
                crate::subs::xreplace(std::slice::from_ref(&i), &back)?
                    .pop()
                    .unwrap()
            };
            return Ok((r, i));
        }
    }
    if needs_coefficient_validation(f) {
        // Preserve actual legacy validation stages, not a primitive computed
        // by treating a nonfinite expression as a field element. A successful
        // validation result is discarded; ordinary EX inference runs below.
        validate_coefficient_algorithm(|| {
            risch_integrate_separate(c, f, x, extension.clone(), opts)
        })?;
    }
    if extension.is_none()
        && matches!(f.node(), Node::Add(_))
        && !bela_polytools::coefficient_domain::coefficient_validation_active()
        && !needs_coefficient_validation(f)
    {
        if let Some(result) = integrate_with_held_float_powers(c, f, x, opts)? {
            return Ok(result);
        }
    }
    // Keep an original symbolic inexact constant out of RR parameter-field
    // normalization when the dependent part has a logarithmic primitive.
    // Expanding coefficient denominators there can round products of stored
    // floats and change the coefficient of the primitive. This linearity
    // step belongs here so direct Risch calls and risch=True are covered too.
    if extension.is_none()
        && matches!(f.node(), Node::Mul(_))
        && !bela_polytools::coefficient_domain::coefficient_validation_active()
        && !needs_coefficient_validation(f)
    {
        let (coefficient, dependent) = c.as_independent(f, std::slice::from_ref(x), None);
        let nodes = crate::traverse::post_order(std::slice::from_ref(&coefficient));
        if !c.free_symbols(&coefficient).is_empty()
            && nodes.iter().any(|e| matches!(e.node(), Node::Number(Number::Float(_))))
            // Only rational symbol-parameter coefficients belong to this
            // inexact field policy. Floats inside opaque functions or symbolic
            // exponents must retain their established EX algorithm path.
            && nodes.iter().all(|e| match e.node() {
                Node::Number(_) | Node::Symbol(_) | Node::Add(_) | Node::Mul(_) => true,
                Node::Pow([_, exponent]) => matches!(exponent.node(), Node::Number(Number::Integer(_))),
                _ => false,
            })
        {
            let probe = super::super::dispatch::preserve_unported_hits(|| {
                risch_integrate_separate(c, &dependent, x, None, opts)
            });
            match probe {
                Ok((primitive, remaining))
                    if remaining.is_zero()
                        && matches!(primitive.node(), Node::Func(Func::Log, _)) =>
                {
                    return Ok((c.mul_(vec![coefficient, primitive]), c.zero()));
                }
                Err(RischError::Err(error)) if crate::recursion::is_recursion_error(&error) => {
                    return Err(error.into());
                }
                // An unsuccessful subproblem probe cannot replace the original
                // field's validation/error semantics. Run that algorithm below.
                _ => {}
            }
        }
    }
    if let Some(de) = extension {
        return Ok(by_tower(c, f, de, opts)?.0);
    }
    if super::constants::are_hard(c, f)
        && let Some(found) = with_generic_constants(c, f, x, opts)?
    {
        return Ok(found);
    }
    settled(c, f, x, by_its_towers(c, f, x, opts), || {
        let split = super::constants::with_split_exponentials(c, f)?;
        with_generic_constants(c, &split, x, opts)
    })
}

/// `found` for the integral of `f`, unless it is incomplete and the `second`
/// attempt has an answer. An answer that is certainly wrong is none.
fn settled(
    c: &Context,
    f: &Expr,
    x: &Expr,
    found: RResult<(Expr, Expr)>,
    second: impl FnOnce() -> RResult<Option<(Expr, Expr)>>,
) -> RResult<(Expr, Expr)> {
    let wrong = match &found {
        Ok((r, i)) if i.is_zero() => super::check::is_wrong(c, f, x, r, i),
        Ok(_) => false,
        Err(RischError::Err(e)) if crate::recursion::is_recursion_error(e) => return found,
        Err(_) => false,
    };
    let complete = matches!(&found, Ok((_, i)) if i.is_zero()) && !wrong;
    if !complete && let Some(better) = second()? {
        return Ok(better);
    }
    if wrong {
        return Err(not_impl(
            "the constants have a relation unknown to the tower",
        ));
    }
    found
}

/// The work that the integral with symbols for the constants may take.
const GENERIC: u64 = 2_000_000;

/// The integral of `f` through one with symbols for its constants
/// ([`super::constants`]), if that is elementary.
fn with_generic_constants(
    c: &Context,
    f: &Expr,
    x: &Expr,
    opts: &RischOptions,
) -> RResult<Option<(Expr, Expr)>> {
    let Some(generic) = super::constants::generic(c, f)? else {
        return Ok(None);
    };
    let found =
        crate::rule_based::within(GENERIC, || by_its_towers(c, &generic.integrand, x, opts));
    match found {
        Some(Ok((r, i))) if i.is_zero() => Ok(generic
            .restore(c, &r)
            .filter(|r| !super::check::is_wrong(c, f, x, r, &i))
            .map(|r| (r, i))),
        Some(Err(RischError::Err(e))) if crate::recursion::is_recursion_error(&e) => Err(e.into()),
        _ => Ok(None),
    }
}

/// The integral of `f` with the tower for every branch, or the usual one.
fn by_its_towers(c: &Context, f: &Expr, x: &Expr, opts: &RischOptions) -> RResult<(Expr, Expr)> {
    let (first, rewrite) = (opts.handle_first, opts.rewrite_complex);
    let de = DiffExt::build_holding(c, f, x, first, rewrite)?;
    let holds = de.held.as_ref().is_some_and(|h| !h.is_empty());
    let (held, singular) = by_tower(c, f, de, opts)?;
    let long = |e: &Expr| size(e) > 2 * size(f).max(SHORT);
    if !holds || !singular && held.1.is_zero() && !long(&held.0) {
        return Ok(held);
    }
    // The usual form without the constants is right on one branch only. It is
    // better than an answer without a value on that one, and than one that is much
    // longer or not complete, if no value shows that it is wrong.
    let plain = DiffExt::build(c, f, x, first, true, rewrite)
        .and_then(|de| Ok(by_tower(c, f, de, opts)?.0));
    let plain = match plain {
        Ok(plain) => Some(plain),
        Err(RischError::Err(e)) if crate::recursion::is_recursion_error(&e) => return Err(e.into()),
        Err(_) => None,
    };
    let right = |plain: &(Expr, Expr)| {
        plain.1.is_zero() && !crate::rule_based::disproved(c, f, x, &plain.0)
    };
    match plain {
        Some(plain)
            if (singular
                || plain.1.is_zero() && !held.1.is_zero()
                || size(&held.0) > 2 * size(&plain.0))
                && right(&plain) =>
        {
            Ok(plain)
        }
        _ if singular => Err(not_impl(
            "the integral has different forms on the branches of a logarithm",
        )),
        _ => Ok(held),
    }
}

/// An answer up to this size is short, however short the integrand.
const SHORT: usize = 30;

/// The integral of `f` with the tower `de`, and whether it has no value on the
/// branch where the constants the tower holds have their usual values.
fn by_tower(
    c: &Context,
    f: &Expr,
    mut de: DiffExt,
    opts: &RischOptions,
) -> RResult<((Expr, Expr), bool)> {
    let held = de.held.take().unwrap_or_default();
    let mut singular = false;
    if let Some(backsubs) = &mut de.backsubs {
        // `sqrt(exp(2*x))` in the tower may stand for an `exp(x)` of `f`.
        backsubs.retain(|(new, old)| {
            let [base, _] = old.args() else { return true };
            !matches!(old.node(), Node::Pow(_))
                || !matches!(
                    (new.node(), base.node()),
                    (Node::Func(Func::Exp, _), Node::Func(Func::Exp, _))
                )
                || crate::has(f, old)
        });
    }
    let (mut fa, mut fd) = match (&de.fa, &de.fd) {
        (Some(a), Some(d)) => (a.clone(), d.clone()),
        _ => {
            return Err(
                Error::Attribute("'NoneType' object has no attribute 'expr'".into()).into(),
            );
        }
    };
    let mut result = c.zero();
    let cases: Vec<Case> = de.cases.iter().rev().copied().collect();
    for case in cases {
        let t = de.t.clone();
        let ts = std::slice::from_ref(&t);
        if !P::has_any(c, &fa, ts) && !P::has_any(c, &fd, ts) && case != Case::Base {
            de.decrement_level()?;
            (fa, fd) = frac_in_pair(c, &fa, &fd, &de.t.clone(), false)?;
            continue;
        }
        (fa, fd) = P::cancel(c, &fa, &fd)?;
        let (ans, i, b) = match case {
            Case::Exp => integrate_hyperexponential(c, &fa, &fd, &mut de, None, opts.conds)?,
            Case::Primitive => integrate_primitive(c, &fa, &fd, &mut de, None)?,
            Case::Base => {
                let f = c.div_(&P::ex(c, &fa), &P::ex(c, &fd));
                let hints = IntegralHints {
                    deep: false,
                    risch: Some(false),
                    ..Default::default()
                };
                let integral = c.integral_indef(&f, &de.x)?;
                let ans = if crate::is_integral(&integral) {
                    c.integral_doit(&integral, &hints)?
                } else {
                    integral
                };
                (ans, c.zero(), false)
            }
            _ => {
                return Err(not_impl(
                    "Only exponential and logarithmic extensions are currently supported.",
                ));
            }
        };
        result = c.add_(vec![result, ans]);
        if b {
            de.decrement_level()?;
            (fa, fd) = frac_in(c, &i, &de.t.clone(), false, false)?;
            continue;
        }
        let backsubs = de.backsubs.clone().unwrap_or_default();
        let result = subs_seq(c, &result, &backsubs)?;
        singular |= super::logpow::singular_on_the_usual_branch(c, &result, &held);
        let result = super::logpow::restore_held_logs(c, result, &held)?;
        if i.is_zero() {
            return Ok(((result, c.zero()), singular));
        }
        // NonElementaryIntegral may evaluate to NaN (for example for 0**x).
        // SymPy then fails at i.function; it is no longer an Integral with
        // positional function/limits arguments.
        if !crate::is_integral(&i) {
            return Err(Error::Attribute(format!(
                "'{}' object has no attribute 'function'",
                crate::order::class_name(&i)
            ))
            .into());
        }
        let ia = i.args();
        let func = subs_seq(c, &ia[0], &backsubs)?;
        singular |= super::logpow::singular_on_the_usual_branch(c, &func, &held);
        let func = super::logpow::restore_held_logs(c, func, &held)?;
        let i = non_elementary_with_limits(c, &func, &ia[1..])?;
        let i = if crate::is_integral(&i) { i } else { c.zero() };
        return Ok(((result, i), singular));
    }
    Err(Error::Type("cannot unpack non-iterable NoneType object".into()).into())
}

/// A stored float in an independent symbolic exponent is not an inexact
/// coefficient of the differential field. Hold the whole power as a
/// constant rather than letting the RR coefficient domain round unrelated
/// constants (or rationalize the exponent when cancelling denominators).
fn integrate_with_held_float_powers(
    c: &Context,
    f: &Expr,
    x: &Expr,
    opts: &RischOptions,
) -> RResult<Option<(Expr, Expr)>> {
    use crate::assume::{Fact, ask};
    use crate::hash::ExprMap;
    let mut forward = ExprMap::default();
    let mut back = ExprMap::default();
    for power in crate::traverse::post_order(std::slice::from_ref(f)) {
        let Node::Pow([base, exponent]) = power.node() else {
            continue;
        };
        if !matches!(base.node(), Node::Symbol(_))
            || base == x
            || !matches!(exponent.as_number(), Some(Number::Float(_)))
            || ask(base, Fact::Positive) != Some(true)
                && !(ask(base, Fact::Nonnegative) == Some(true)
                    && ask(exponent, Fact::Negative) == Some(true))
            || forward.contains_key(&power)
        {
            continue;
        }
        let d = c.dummy(Some("risch_coefficient"), &[], None)?;
        forward.insert(power.clone(), d.clone());
        back.insert(d, power.clone());
    }
    if forward.is_empty() {
        return Ok(None);
    }
    let g = crate::subs::xreplace(std::slice::from_ref(f), &forward)?
        .pop()
        .unwrap();
    if crate::traverse::post_order(std::slice::from_ref(&g))
        .iter()
        .any(|e| matches!(e.node(), Node::Number(Number::Float(_))))
    {
        return Ok(None);
    }
    let attempt = super::super::dispatch::preserve_unported_hits(|| {
        risch_integrate_separate(c, &g, x, None, opts)
    });
    match attempt {
        Ok((result, rest)) if rest.is_zero() => {
            let result = crate::subs::xreplace(&[result], &back)?.pop().unwrap();
            Ok(Some((result, rest)))
        }
        Err(RischError::Err(error)) if crate::recursion::is_recursion_error(&error) => {
            Err(error.into())
        }
        _ => Ok(None),
    }
}

/// [`risch_integrate_separate`] for a caller who asks for this algorithm and no
/// other. Where it gives up, [`super::proof`] may still prove that there is no
/// elementary integral: then `i` is the whole integral.
pub fn risch_integrate_or_proof(
    c: &Context,
    f: &Expr,
    x: &Expr,
    extension: Option<DiffExt>,
    opts: &RischOptions,
) -> RResult<(Expr, Expr)> {
    let given = extension.is_some();
    let found = risch_integrate_separate(c, f, x, extension, opts);
    match found {
        Err(RischError::Err(Error::NotImplemented(_))) if !given => {
            match super::proof::not_elementary(c, f, x) {
                Ok(_) => Ok((
                    c.zero(),
                    super::nonelementary::non_elementary_integral(c, f, x)?,
                )),
                Err(_) => found,
            }
        }
        Ok((r, i)) if !given => Ok((r, confirmed(c, f, x, i)?)),
        _ => found,
    }
}

/// What the algorithm left of the integral of `f`, as an `Integral` where it
/// isn't proved that `i` isn't elementary. The algorithm takes constants as
/// independent of each other, but the coefficient in `(2**m -
/// exp(m*log(2)))*exp(x**2)` is zero. So where there are any but rational
/// numbers, [`super::proof`] has to confirm it.
pub(crate) fn confirmed(c: &Context, f: &Expr, x: &Expr, i: Expr) -> crate::error::Result<Expr> {
    use crate::expr::{Compound, Node, Special};
    let Node::Compound(Compound::NonElementaryIntegral, args) = i.node() else {
        return Ok(i);
    };
    let constant = |e: &Expr| match e.node() {
        Node::Symbol(_) => e != x,
        Node::Special(s) => *s != Special::ImaginaryUnit,
        Node::Pow([b, n]) => {
            let whole = n.as_number().and_then(Number::to_big_rational);
            !crate::traverse::has(b, x) && !whole.is_some_and(|q| q.is_integer())
        }
        Node::Func(_, args) => !args.iter().any(|a| crate::traverse::has(a, x)),
        _ => false,
    };
    let known = !crate::traverse::post_order(std::slice::from_ref(f))
        .iter()
        .any(constant);
    if known
        || super::proof::not_elementary(c, &args[0], x).is_ok()
        || super::proof::not_elementary(c, f, x).is_ok()
    {
        return Ok(i);
    }
    c.limits_new_(
        Compound::Integral,
        &args[0],
        vec![c.tuple_(vec![x.clone()])],
        1,
    )
}

/// [`confirmed`] for each indefinite integral in the answer `value` of a
/// caller outside of this crate.
pub(crate) fn confirmed_in(c: &Context, value: Expr) -> crate::error::Result<Expr> {
    use crate::expr::{Compound, Node};
    let mut map = crate::hash::ExprMap::default();
    for i in crate::traverse::post_order(std::slice::from_ref(&value)) {
        if let Node::Compound(Compound::NonElementaryIntegral, args) = i.node()
            && let [f, limits] = &args[..]
            && let [x] = limits.args()
        {
            let found = confirmed(c, f, x, i.clone())?;
            if found != i {
                map.insert(i, found);
            }
        }
    }
    Ok(if map.is_empty() {
        value
    } else {
        c.xreplace_one(&value, &map)
    })
}

/// `risch_integrate(f, x, ...)`: the integral as one expression.
pub fn risch_integrate(
    c: &Context,
    f: &Expr,
    x: &Expr,
    extension: Option<DiffExt>,
    opts: &RischOptions,
) -> RResult<Expr> {
    let (r, i) = risch_integrate_separate(c, f, x, extension, opts)?;
    Ok(c.add_(vec![r, i]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refuted_answer_without_a_better_one_is_an_error() {
        crate::test_support::install_subsystems();
        let c = Context::new();
        let x = c.symbol("x");
        let answer = |e: Expr| (e, c.zero());
        let wrong = || Ok(answer(c.pow_(&x, &c.int(3))));
        let right = c.div_(&c.pow_(&x, &c.int(2)), &c.int(2));
        assert!(settled(&c, &x, &x, wrong(), || Ok(None)).is_err());
        let better = settled(&c, &x, &x, wrong(), || Ok(Some(answer(right.clone()))));
        assert_eq!(better.ok().unwrap().0, right);
        // There is no second attempt after a right one.
        let found = settled(&c, &x, &x, Ok(answer(right.clone())), || unreachable!());
        assert_eq!(found.ok().unwrap().0, right);
    }
}
