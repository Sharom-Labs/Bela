//! Principal ranges of inverse functions. `F(u) = v` (for an inverse function
//! `F` such as `asin` or `log`) is inverted to `u = F^-1(v)`, which is right
//! only when `v` lies in the range of `F`: `asin(x) = 2` has no solution, and
//! neither has `log(x) = 2*pi*I`.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_sets::prelude::FancysetsImagesetContext as _;
use bela_sets::prelude::RootContext as _;
#[allow(unused_imports)]
use bela_sets::prelude::*;

use super::verify::vanishes;
use crate::assume::facts;
use crate::error::Result;
use crate::expr::{Compound, Expr, Func, Special};
use crate::set_node::{is_false, is_finiteset, is_imageset, is_true, set_kind};
use crate::util::func_inverse;

/// The values the inverse function `func` takes on real arguments where it is
/// real, when that is a proper subset of the reals. These are also the real
/// values `func` takes on complex arguments.
pub(crate) fn real_range(c: &crate::Context, func: Func) -> Result<Option<Expr>> {
    let pi = c.special(Special::Pi);
    let half_pi = c.div(&pi, &c.int(2))?;
    let neg_half_pi = c.neg(&half_pi)?;
    let zero = c.zero();
    let oo = c.oo();
    let neg_oo = c.neg(&oo)?;
    Ok(Some(match func {
        Func::Asin => c.interval(&neg_half_pi, &half_pi, false, false)?,
        Func::Acos => c.interval(&zero, &pi, false, false)?,
        Func::Atan => c.interval(&neg_half_pi, &half_pi, true, true)?,
        // acot(0) = pi/2.
        Func::Acot => c.union2(
            &c.interval(&neg_half_pi, &zero, true, true)?,
            &c.interval(&zero, &half_pi, true, false)?,
        )?,
        Func::Asec => c.union2(
            &c.interval(&zero, &half_pi, false, true)?,
            &c.interval(&half_pi, &pi, true, false)?,
        )?,
        Func::Acsc => c.union2(
            &c.interval(&neg_half_pi, &zero, false, true)?,
            &c.interval(&zero, &half_pi, true, false)?,
        )?,
        Func::Acosh | Func::Asech => c.interval(&zero, &oo, false, true)?,
        Func::Acoth | Func::Acsch => c.union2(
            &c.interval(&neg_oo, &zero, true, true)?,
            &c.interval(&zero, &oo, true, true)?,
        )?,
        _ => return Ok(None),
    }))
}

/// Necessary conditions on the real (`Func::Re`) or imaginary (`Func::Im`)
/// part of a complex value of `func`: the closure of its principal strip
/// (half-open where the branch cut makes it exact, as for `log`).
fn complex_strip(c: &crate::Context, func: Func) -> Result<Vec<(Func, Expr)>> {
    let pi = c.special(Special::Pi);
    let half_pi = c.div(&pi, &c.int(2))?;
    let neg_half_pi = c.neg(&half_pi)?;
    let neg_pi = c.neg(&pi)?;
    let zero = c.zero();
    Ok(match func {
        Func::Asin | Func::Acsc | Func::Atan | Func::Acot => {
            vec![(Func::Re, c.interval(&neg_half_pi, &half_pi, false, false)?)]
        }
        Func::Acos | Func::Asec => vec![(Func::Re, c.interval(&zero, &pi, false, false)?)],
        Func::Acosh | Func::Asech => vec![
            (Func::Re, c.interval(&zero, &c.oo(), false, true)?),
            (Func::Im, c.interval(&neg_pi, &pi, false, false)?),
        ],
        Func::Asinh | Func::Acsch | Func::Atanh | Func::Acoth => {
            vec![(Func::Im, c.interval(&neg_half_pi, &half_pi, false, false)?)]
        }
        Func::Log => vec![(Func::Im, c.interval(&neg_pi, &pi, true, false)?)],
        _ => vec![],
    })
}

/// The members of `set` other than 0, as targets of a reciprocal. For the
/// values `a*n + b` over the integers the one `n` that gives 0 is removed
/// from the integers, so that the image under `1/y` stays an `ImageSet`.
pub(crate) fn without_zero(c: &crate::Context, set: &Expr) -> Result<Expr> {
    let zero = c.finite_set(vec![c.zero()], true)?;
    match set_kind(set) {
        Some(Compound::EmptySet) => Ok(set.clone()),
        Some(Compound::Union) => {
            let parts = set
                .args()
                .iter()
                .map(|part| without_zero(c, part))
                .collect::<Result<Vec<_>>>()?;
            c.set_union(parts, true)
        }
        Some(Compound::Intersection) => {
            let mut parts = set.args().to_vec();
            let index = parts.iter().position(is_imageset).unwrap_or(0);
            parts[index] = without_zero(c, &parts[index])?;
            c.set_intersection(parts, true)
        }
        Some(Compound::ImageSet) => {
            let lambda = &set.args()[0];
            if let [n] = &c.lambda_variables(lambda)?[..]
                && let [base] = &set.args()[1..]
                && set_kind(base) == Some(Compound::Integers)
                && let Some(parts) =
                    c.linear_coeffs(&c.lambda_expr(lambda)?, std::slice::from_ref(n))
                && facts(&parts[0]).zero() == Some(false)
            {
                let root = c.expand_(&c.div_r(&c.neg_(&parts[1]), &parts[0])?);
                match facts(&root).integer() {
                    Some(true) => {
                        let root = c.finite_set(vec![root], true)?;
                        let base = c.set_complement(base, &root, true)?;
                        return c.imageset_new(lambda, vec![base]);
                    }
                    Some(false) => return Ok(set.clone()),
                    None => {}
                }
            }
            c.set_complement(set, &zero, true)
        }
        _ if is_finiteset(set) => {
            let members = c
                .elements(set)
                .iter()
                .filter(|y| facts(y).zero() != Some(true))
                .cloned()
                .collect();
            c.finite_set(members, true)
        }
        _ => c.set_complement(set, &zero, true),
    }
}

/// Whether `func` is an inverse function whose range this module knows.
fn has_known_range(func: Func) -> bool {
    matches!(
        func,
        Func::Asin
            | Func::Acos
            | Func::Atan
            | Func::Acot
            | Func::Asec
            | Func::Acsc
            | Func::Acosh
            | Func::Asech
            | Func::Asinh
            | Func::Acsch
            | Func::Atanh
            | Func::Acoth
            | Func::Log
    )
}

fn has_free(c: &crate::Context, e: &Expr) -> bool {
    !c.free_symbols(e).is_empty()
}

/// The target values `g_ys` of `func(u)` that `func` can reach, for real `u`
/// (`real`) or complex `u`, and the membership conditions still undecided.
///
/// Values that provably lie outside the range are dropped. In the real case,
/// a symbolic value of a function with a restricted real range is kept with
/// the condition `Contains(value, range)`; in the complex case, an undecided
/// target of `log` is kept with `Contains(im(value), (-pi, pi])`, and one of
/// another function `F` with `F(F^-1(value)) = value`. The caller wraps the
/// solution in a `ConditionSet`. A non-finite target set is intersected with the restricted
/// real range (complex targets of that kind are left as they are).
pub(crate) fn reachable_targets(
    c: &crate::Context,
    func: Func,
    g_ys: &Expr,
    real: bool,
) -> Result<(Expr, Vec<Expr>)> {
    let mut conditions = vec![];
    if !has_known_range(func) {
        return Ok((g_ys.clone(), conditions));
    }
    let restricted = real_range(c, func)?;
    if !is_finiteset(g_ys) {
        if real && let Some(range) = &restricted {
            return Ok((c.intersect2(g_ys, range)?, conditions));
        }
        return Ok((g_ys.clone(), conditions));
    }
    let strips = complex_strip(c, func)?;
    let mut kept = vec![];
    for y in c.elements(g_ys).to_vec() {
        let known_real = facts(&y).extended_real() == Some(true);
        if real || known_real {
            // The real values of `func`: its restricted range, or all reals.
            let range = restricted.clone().unwrap_or_else(|| c.reals());
            let inside = c.contains_new(&y, &range, true)?;
            if is_false(&inside) {
                continue;
            }
            if restricted.is_some() && !is_true(&inside) {
                conditions.push(inside);
            }
            kept.push(y);
            continue;
        }
        let mut out = false;
        let mut open = false;
        for (part, strip) in &strips {
            let p = c.func(*part, std::slice::from_ref(&y))?;
            let inside = c.contains_new(&p, strip, true)?;
            if is_false(&inside) {
                out = true;
                break;
            }
            // The log strip -pi < Im <= pi is exact, so an undecided target
            // keeps it as a condition (log(x) = a needs -pi < im(a) <= pi).
            let decided = is_true(&inside);
            if func == Func::Log {
                if !decided {
                    conditions.push(inside);
                }
            } else {
                open |= !decided || has_free(c, &y);
            }
        }
        // The other strips lack part of their boundary. The target itself
        // tells: y = asin(u) for some u exactly when asin(sin(y)) = y.
        if !out
            && open
            && let Some(inverse) = func_inverse(func)
        {
            let back = c.func(func, &[c.func(inverse, std::slice::from_ref(&y))?])?;
            match vanishes(c, &c.sub(&back, &y)?)? {
                Some(true) => {}
                Some(false) => out = true,
                None => conditions.push(c.relational(Compound::Equality, &back, &y)?),
            }
        }
        if !out {
            kept.push(y);
        }
    }
    if kept.len() == c.elements(g_ys).len() {
        return Ok((g_ys.clone(), conditions));
    }
    Ok((c.finite_set(kept, true)?, conditions))
}
