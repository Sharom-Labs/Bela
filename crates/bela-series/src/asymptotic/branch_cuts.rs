//! One-sided values of the special functions on their branch cuts.

#[allow(unused_imports)]
use crate::prelude::*;

use crate::assume::Fact;

use super::*;

/// The side of a cut from which the function takes its values on the cut.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    Above,
    Below,
    /// Not known here, or the function doesn't satisfy a reflection rule.
    Unknown,
    /// The value on the cut is the mean of the two sides, which are
    /// `pi*I` above and below it.
    Mean,
}

/// What the limits of the arguments say about the limit of a function.
pub(super) enum Approach {
    /// The function is continuous along the approach.
    Continuous,
    /// The limit is this value, from the other side of a cut.
    Value(Expr),
    Undecided,
}

/// The index of the argument with a cut through its limit in `at`, and the
/// side from which the function is continuous.
fn cut(c: &Context, f: Func, at: &[Expr]) -> Option<(usize, Side)> {
    if at.iter().any(Expr::has_accum) {
        return None;
    }
    let whole = |e: &Expr| facts(e).integer() == Some(true);
    // An argument that isn't known to be real is a generic one.
    let real = |e: &Expr| facts(e).extended_real() == Some(true) && finite(e) != Some(false);
    let below = |e: &Expr, bound: Expr| real(e) && c.is_lt(e, &bound) != Some(false);
    let above = |e: &Expr, bound: i64| real(e) && c.is_gt(e, &c.int(bound)) != Some(false);
    let last = at.len().checked_sub(1)?;
    let z = &at[last];
    let found = |on_cut: bool, side: Side| on_cut.then_some((last, side));
    match f {
        Func::Ei => found(below(z, c.zero()), Side::Mean),
        Func::LogIntegral | Func::OffsetLogIntegral => {
            if below(z, c.zero()) {
                return found(
                    true,
                    if facts(z).negative() == Some(true) {
                        Side::Above
                    } else {
                        Side::Unknown
                    },
                );
            }
            found(below(z, c.one()), Side::Mean)
        }
        Func::Ci | Func::Chi => found(below(z, c.zero()), Side::Above),
        Func::Besselj | Func::Besseli if whole(&at[0]) => None,
        Func::Expint
        | Func::Besselj
        | Func::Besseli
        | Func::Bessely
        | Func::Besselk
        | Func::Hankel1
        | Func::Hankel2 => found(below(z, c.zero()), Side::Above),
        Func::Lowergamma | Func::Uppergamma
            if !(whole(&at[0]) && positive(&at[0]) == Some(true)) =>
        {
            found(below(z, c.zero()), Side::Above)
        }
        Func::Polylog if !(whole(&at[0]) && positive(&at[0]) == Some(false)) => {
            found(above(z, 1), Side::Below)
        }
        Func::EllipticK => found(above(z, 1), Side::Below),
        // For two arguments the cut may start later: then the value is real.
        Func::EllipticE | Func::EllipticF => found(above(z, 1), Side::Below),
        Func::EllipticPi => {
            if above(&at[0], 1) {
                return Some((0, Side::Unknown));
            }
            found(above(z, 1), Side::Below)
        }
        Func::Hyper if at.len() == 3 && at[0].args().len() == at[1].args().len() + 1 => {
            found(above(z, 1), Side::Below)
        }
        Func::Lerchphi => above(&at[0], 1).then_some((0, Side::Below)),
        // [`along_an_arctangent`] knows the side.
        Func::OwensT => {
            let w = turned(c, &at[1]);
            (above(&w, 1) || below(&w, c.int(-1))).then_some((1, Side::Unknown))
        }
        Func::Zeta if at.len() == 2 && !whole(&at[0]) => found(below(z, c.zero()), Side::Above),
        Func::LambertW => {
            let principal = at.get(1).is_none_or(Expr::is_zero);
            let bound = if principal {
                c.neg_(&c.func_(Func::Exp, vec![c.int(-1)]))
            } else {
                c.zero()
            };
            below(&at[0], bound).then_some((0, Side::Above))
        }
        _ => None,
    }
}

/// `-I*a`: real on the cuts of `atan(a)`, past 1 and -1.
fn turned(c: &Context, a: &Expr) -> Expr {
    c.neg_(&c.mul_(vec![c.imaginary_unit(), a.clone()]))
}

/// Whether `f` is one of the functions that [`cut`] knows.
fn has_cut(f: Func) -> bool {
    use Func::*;
    matches!(
        f,
        Ei | LogIntegral
            | OffsetLogIntegral
            | Ci
            | Chi
            | Expint
            | Besselj
            | Besseli
            | Bessely
            | Besselk
            | Hankel1
            | Hankel2
            | Lowergamma
            | Uppergamma
            | Polylog
            | EllipticK
            | EllipticE
            | EllipticF
            | EllipticPi
            | Hyper
            | Lerchphi
            | Zeta
            | LambertW
            | OwensT
    )
}

/// The sign of the imaginary part of `u` for small `t > 0` (for large ones
/// if `at_infinity`): zero, one, minus one, or `None` if it isn't known.
fn imaginary_side(c: &Context, u: &Expr, t: &Expr, at_infinity: bool) -> Result<Option<i32>> {
    let sign = |e: &Expr| match (facts(e).zero(), positive(e), negative(e)) {
        (Some(true), ..) => Some(0),
        (_, Some(true), _) => Some(1),
        (_, _, Some(true)) => Some(-1),
        _ => None,
    };
    if facts(u).extended_real() == Some(true) {
        return Ok(Some(0));
    }
    if let Some(s) = sign(&c.im_(&c.expand_r(u)?)) {
        return Ok(Some(s));
    }
    if at_infinity {
        return Ok(None);
    }
    // `u` is on the real axis at `t = 0`.
    let slope = c.subs1(&c.diff1(u, t)?, t, &c.zero())?;
    if has_illegal(&slope) {
        return Ok(None);
    }
    Ok(sign(&c.im_(&slope)).filter(|s| *s != 0))
}

/// Whether the limit of the function `e` is its value at the limits `at` of
/// its arguments, for `z` tending to `z0` from the side `dir`.
pub(super) fn approach(
    c: &Context,
    e: &Expr,
    at: &[Expr],
    z: &Expr,
    z0: &Expr,
    dir: &str,
) -> Result<Approach> {
    if !matches!(e.node(), Node::Func(f, _) if has_cut(*f)) {
        return Ok(Approach::Continuous);
    }
    let t = c.dummy(None, &[(Fact::Positive, true)], None)?;
    let at_infinity = infinite(z0) == Some(true);
    let near = match dir {
        _ if at_infinity => t.clone(),
        "+" => c.add_r(vec![z0.clone(), t.clone()])?,
        _ => c.sub_r(z0, &t)?,
    };
    along(c, e, at, (z, &near), &t, at_infinity)
}

/// Whether `e` has a special function whose limit onto its cut isn't known.
pub(super) fn is_undecided(c: &Context, e: &Expr, z: &Expr, z0: &Expr, dir: &str) -> Result<bool> {
    for n in post_order(std::slice::from_ref(e)) {
        let Node::Func(f, args) = n.node() else {
            continue;
        };
        if !has_cut(*f) || !has(&n, z) {
            continue;
        }
        let Some(at) = values_at(c, args, z, z0) else {
            continue;
        };
        if matches!(approach(c, &n, &at, z, z0, dir)?, Approach::Undecided) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// The arguments at `x = at`; `None` when one has no value there, as for a
/// product of an oscillating and an infinite term: then it isn't on a cut.
fn values_at(c: &Context, args: &[Expr], x: &Expr, at: &Expr) -> Option<Vec<Expr>> {
    args.iter().map(|a| c.subs1(a, x, at).ok()).collect()
}

/// The value of the function `e` for `x` tending to zero in the direction
/// `cdir`, if it isn't the value at zero.
pub(super) fn leading_value(c: &Context, e: &Expr, x: &Expr, cdir: &Expr) -> Result<Option<Expr>> {
    let Node::Func(f, args) = e.node() else {
        return Ok(None);
    };
    if !has_cut(*f) || cdir.is_zero() {
        return Ok(None);
    }
    let Some(at) = values_at(c, args, x, &c.zero()) else {
        return Ok(None);
    };
    let t = c.dummy(None, &[(Fact::Positive, true)], None)?;
    let near = c.mul_r(vec![cdir.clone(), t.clone()])?;
    match along(c, e, &at, (x, &near), &t, false)? {
        Approach::Continuous => regular_value(c, e, args, &at),
        Approach::Value(value) => Ok(Some(value)),
        Approach::Undecided => Err(value_err("a limit onto a branch cut")),
    }
}

/// The value of the function `e` with the arguments `at`, when all that
/// changed are numbers away from the singular points.
fn regular_value(c: &Context, e: &Expr, args: &[Expr], at: &[Expr]) -> Result<Option<Expr>> {
    use Func::*;
    let singular_at_one = matches!(
        e.node(),
        Node::Func(
            LogIntegral
                | OffsetLogIntegral
                | Polylog
                | EllipticK
                | EllipticE
                | EllipticF
                | EllipticPi
                | Hyper
                | Lerchphi
                | Zeta,
            _
        )
    );
    let regular = args.iter().zip(at).all(|(from, to)| {
        from == to
            || c.free_symbols(to).is_empty()
                && !to.has_accum()
                && facts(to).zero() == Some(false)
                && !(singular_at_one && facts(&c.sub_(to, &c.one())).zero() != Some(false))
    });
    if !regular {
        return Ok(None);
    }
    let value = c.rebuild_r(e, at.to_vec())?;
    let usable = !has_illegal(&value) && facts(&value).zero() != Some(true);
    Ok(usable.then_some(value))
}

/// Whether the series of the function `e` at `x = 0`, which is the one of
/// the values on the cut, isn't the one in the direction `cdir`.
pub(super) fn series_is_elsewhere(c: &Context, e: &Expr, x: &Expr, cdir: &Expr) -> Result<bool> {
    let Node::Func(f, args) = e.node() else {
        return Ok(false);
    };
    if !has_cut(*f) || cdir.is_zero() || !has(e, x) {
        return Ok(false);
    }
    let Some(at) = values_at(c, args, x, &c.zero()) else {
        return Ok(false);
    };
    let t = c.dummy(None, &[(Fact::Positive, true)], None)?;
    let near = c.mul_r(vec![cdir.clone(), t.clone()])?;
    Ok(match along(c, e, &at, (x, &near), &t, false)? {
        Approach::Continuous => false,
        Approach::Value(value) => value != c.rebuild_r(e, at)?,
        Approach::Undecided => true,
    })
}

/// The imaginary parts of the arguments of special functions in `e` that may
/// cross a branch cut for real `x`: a jump of `e` is at one of their zeros.
pub fn cut_crossings(c: &Context, e: &Expr, x: &Expr) -> Result<Vec<Expr>> {
    let mut found = vec![];
    let real = c.dummy(None, &[(Fact::Real, true)], None)?;
    for n in post_order(std::slice::from_ref(e)) {
        let Node::Func(f, args) = n.node() else {
            continue;
        };
        if !has_cut(*f) || *f == Func::Hyper && args[0].args().len() != args[1].args().len() + 1 {
            continue;
        }
        for (i, u) in args.iter().enumerate().filter(|(_, u)| has(u, x)) {
            let mut u = c.subs1(u, x, &real)?;
            if *f == Func::OwensT {
                if i == 0 {
                    continue;
                }
                u = turned(c, &u);
            }
            if facts(&u).extended_real() == Some(true) || c.free_symbols(&u).len() != 1 {
                continue;
            }
            let im = c.subs1(&c.im_(&c.expand_r(&u)?), &real, x)?;
            if has(&im, x) && !found.contains(&im) {
                found.push(im);
            }
        }
    }
    Ok(found)
}

/// Whether a special function in `e` has an argument on its branch cut at
/// `x = at`, where substitution may differ from the one-sided value.
pub fn reaches_cut(c: &Context, e: &Expr, x: &Expr, at: &Expr) -> Result<bool> {
    if infinite(at) != Some(false) {
        return Ok(false);
    }
    let real = c.dummy(None, &[(Fact::Real, true)], None)?;
    for n in post_order(std::slice::from_ref(e)) {
        let Node::Func(f, args) = n.node() else {
            continue;
        };
        // acoth's value at zero is its left limit on the real axis.
        if *f == Func::Acoth
            && has(&args[0], x)
            && facts(&c.subs1(&args[0], x, at)?).zero() != Some(false)
        {
            return Ok(true);
        }
        if !has_cut(*f) || !has(&n, x) {
            continue;
        }
        let Some(values) = values_at(c, args, x, at) else {
            continue;
        };
        if let Some((index, _)) = cut(c, *f, &values)
            && (*f == Func::OwensT
                || facts(&c.subs1(&args[index], x, &real)?).extended_real() != Some(true))
        {
            return Ok(true);
        }
    }
    Ok(false)
}

/// The value of `owens_t` on a cut, for `-I*a` tending to it `from` a side. As for
/// `atan(a)/(2*pi)`, that is the value there, or differs from it by 1/2.
fn along_an_arctangent(c: &Context, e: &Expr, at: &[Expr], from: Side) -> Result<Approach> {
    let w = turned(c, &at[1]);
    let (own, step) = if c.is_gt(&w, &c.one()) == Some(true) {
        (Side::Below, c.neg_(&c.half()))
    } else if c.is_lt(&w, &c.int(-1)) == Some(true) {
        (Side::Above, c.half())
    } else {
        return Ok(Approach::Undecided);
    };
    let value = c.rebuild_r(e, at.to_vec())?;
    Ok(Approach::Value(if from == own {
        value
    } else {
        c.add_r(vec![value, step])?
    }))
}

/// As [`approach`], for `z` replaced by `near`, a function of `t > 0`.
fn along(
    c: &Context,
    e: &Expr,
    at: &[Expr],
    (z, near): (&Expr, &Expr),
    t: &Expr,
    at_infinity: bool,
) -> Result<Approach> {
    let Node::Func(f, args) = e.node() else {
        return Ok(Approach::Continuous);
    };
    let Some((index, side)) = cut(c, *f, at) else {
        return Ok(Approach::Continuous);
    };
    let mut moved = c.subs1(&args[index], z, near)?;
    if *f == Func::OwensT {
        moved = turned(c, &moved);
    }
    let from = match imaginary_side(c, &moved, t, at_infinity)? {
        Some(0) => return Ok(Approach::Continuous),
        Some(s) if s > 0 => Side::Above,
        Some(_) => Side::Below,
        None => return Ok(Approach::Undecided),
    };
    if *f == Func::OwensT {
        return along_an_arctangent(c, e, at, from);
    }
    if side == Side::Unknown {
        return Ok(Approach::Undecided);
    }
    if from == side {
        // Its series, made for the generic point, may be on the other side.
        return Ok(Approach::Value(c.rebuild_r(e, at.to_vec())?));
    }
    if side == Side::Mean {
        let jump = c.mul_r(vec![c.pi(), c.imaginary_unit()])?;
        let jump = if from == Side::Above {
            jump
        } else {
            c.neg_(&jump)
        };
        return Ok(Approach::Value(
            c.add_r(vec![c.rebuild_r(e, at.to_vec())?, jump])?,
        ));
    }
    // `f(conjugate(z)) = conjugate(f(z))` for real parameters.
    let mut leaves = at
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != index)
        .flat_map(|(_, a)| {
            if matches!(a.node(), Node::Compound(Compound::TupleArg, _)) {
                a.args().to_vec()
            } else {
                vec![a.clone()]
            }
        });
    if !leaves.all(|p| facts(&p).real() == Some(true)) {
        return Ok(Approach::Undecided);
    }
    let (mut mirror, mut at) = (*f, at.to_vec());
    match f {
        Func::Hankel1 => mirror = Func::Hankel2,
        Func::Hankel2 => mirror = Func::Hankel1,
        Func::LambertW if at.len() > 1 => at[1] = c.neg_(&at[1]),
        _ => {}
    }
    let mirrored = c.func_r(mirror, at)?;
    Ok(Approach::Value(c.conjugate_(&mirrored)))
}
