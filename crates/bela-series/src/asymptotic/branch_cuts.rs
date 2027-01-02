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

/// Certify the sign of a product containing bounded real oscillations.
/// Replacing each sine/cosine by [-1, 1] in an affine sum deliberately
/// forgets their correlations, so any strict sign it proves is uniform.
fn oscillatory_sign(c: &Context, e: &Expr) -> Option<i32> {
    if let Some(s) = strict_sign(e) {
        return Some(s);
    }
    match e.node() {
        Node::Mul(factors) => factors
            .iter()
            .try_fold(1, |sign, f| Some(sign * oscillatory_sign(c, f)?)),
        Node::Add(terms) => {
            let mut low = vec![];
            let mut high = vec![];
            for term in terms.iter() {
                let (coeff, kernel) = c.as_coeff_mul_rational(term);
                let coeff = coeff.expr(c);
                if matches!(kernel.node(), Node::Func(Func::Sin | Func::Cos, a) if facts(&a[0]).real() == Some(true))
                {
                    let magnitude = if negative(&coeff) == Some(true) {
                        c.neg_(&coeff)
                    } else {
                        coeff
                    };
                    low.push(c.neg_(&magnitude));
                    high.push(magnitude);
                } else if facts(term).real() == Some(true) {
                    low.push(term.clone());
                    high.push(term.clone());
                } else {
                    return None;
                }
            }
            if positive(&c.add_(low)) == Some(true) {
                Some(1)
            } else if negative(&c.add_(high)) == Some(true) {
                Some(-1)
            } else {
                None
            }
        }
        _ => None,
    }
}

fn strict_sign(e: &Expr) -> Option<i32> {
    match (facts(e).zero(), positive(e), negative(e)) {
        (Some(true), ..) => Some(0),
        (_, Some(true), _) => Some(1),
        (_, _, Some(true)) => Some(-1),
        _ => None,
    }
}

/// A principal logarithm is discontinuous at a finite negative real
/// argument. Inspect its approach *before* substituting its argument limit.
/// This is separate from `has_cut`, so ordinary real logarithms retain their
/// leading-term and limit paths.
pub(super) fn logarithm_limit(
    c: &Context,
    e: &Expr,
    x: &Expr,
    x0: &Expr,
    dir: &str,
) -> Result<Approach> {
    let Node::Func(Func::Log, args) = e.node() else {
        return Ok(Approach::Continuous);
    };
    let arg = &args[0];
    if !crate::build::expr_series_support::has_special(arg, Special::ImaginaryUnit) || !has(arg, x)
    {
        return Ok(Approach::Continuous);
    }
    let at_infinity = *x0 == c.oo();
    if !at_infinity && finite(x0) != Some(true) {
        return Ok(Approach::Continuous);
    }
    let at = if at_infinity {
        c.asymptotic_limit(arg, x, x0, dir)?
    } else {
        c.subs1(arg, x, x0)?
    };
    let negative_real = (finite(&at) == Some(true) && negative(&at) == Some(true))
        || (c.free_symbols(&at).is_empty()
            && bela_ball_eval::evaluate_at(&at, 64)
                .and_then(|b| bela_ball_eval::ball_sign(&b))
                .is_ok_and(|sign| sign == bela_ball_eval::Sign::Negative));
    if !negative_real {
        return Ok(Approach::Continuous);
    }
    let t = c.dummy(None, &[(Fact::Positive, true)], None)?;
    let near = if at_infinity {
        t.clone()
    } else if dir == "+" {
        c.add_r(vec![x0.clone(), t.clone()])?
    } else {
        c.sub_r(x0, &t)?
    };
    let arg_near = c.subs1(arg, x, &near)?;
    let im = c.im_(&arg_near);
    let side = oscillatory_sign(c, &im)
        .or_else(|| oscillatory_sign(c, &c.factor_terms(&im, false, false, true)));
    let Some(side) = side else {
        return Ok(if at_infinity {
            Approach::Undecided
        } else {
            Approach::Continuous
        });
    };
    if !at_infinity && c.asymptotic_limit(arg, x, x0, dir)? != at {
        return Ok(Approach::Continuous);
    }
    let real = c.func_r(Func::Log, vec![c.neg_r(&at)?])?;
    let im = c.mul_r(vec![
        c.int(if side < 0 { -1 } else { 1 }),
        c.pi(),
        c.imaginary_unit(),
    ])?;
    Ok(Approach::Value(c.add_r(vec![real, im])?))
}

/// The sign of the imaginary part of `u` for small `t > 0` (for large ones
/// if `at_infinity`): zero, one, minus one, or `None` if it isn't known.
fn imaginary_side(c: &Context, u: &Expr, t: &Expr, at_infinity: bool) -> Result<Option<i32>> {
    if facts(u).extended_real() == Some(true) {
        return Ok(Some(0));
    }
    if let Some(s) = strict_sign(&c.im_(&c.expand_r(u)?)) {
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
    Ok(strict_sign(&c.im_(&slope)).filter(|s| *s != 0))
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
    // The lower incomplete gamma has a pole at each order 0, -1, -2, ...
    let at_pole = matches!(e.node(), Node::Func(Lowergamma, _))
        && facts(&at[0]).integer() == Some(true)
        && positive(&at[0]) != Some(true);
    if !regular || at_pole {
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
