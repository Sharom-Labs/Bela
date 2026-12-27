//! Exact one-sided rounding germs before composition with other functions.

use super::*;

/// A rounded subexpression is not continuous at an integer threshold.
/// Replace it by an expression equal throughout the punctured half-interval,
/// not by its value at the center (or even by its one-sided limit: a
/// fractional part still varies, which matters in an indeterminate power).
pub(super) fn replace(
    c: &Context,
    e: &Expr,
    x: &Expr,
    at: &Expr,
    dir: &str,
) -> Result<Option<Expr>> {
    if !has_rounding(e) || facts(at).real() != Some(true) || !matches!(dir, "+" | "-") {
        return Ok(Some(e.clone()));
    }
    // The walk below is an arithmetic rewrite, not a scoped substitution.
    if crate::traverse::any_post_order(std::slice::from_ref(e), |n| {
        matches!(n.node(), Node::Compound(..))
    }) {
        return Ok(Some(e.clone()));
    }
    let t = c.new_dummy(None, &[(Fact::Positive, true)]);
    let left = dir == "-";
    let near = if left {
        c.sub_r(at, &t)?
    } else {
        c.add2_(at, &t)
    };
    let mut undecided = false;
    let value = c.replace_walk_shared(e, false, &mut |node| {
        let Node::Func(f @ (Func::Floor | Func::Ceiling | Func::Frac), args) = node.node() else {
            return Ok(None);
        };
        let arg = &args[0];
        if !has(arg, x) {
            return Ok(None);
        }
        let mid = c.subs1(arg, x, at)?;
        let some = |n: Expr| -> Result<Option<Expr>> {
            Ok(Some(if *f == Func::Frac {
                c.sub_r(arg, &n)?
            } else {
                n
            }))
        };
        let ray = c.subs1(arg, x, &near)?;
        if facts(&mid).real() != Some(true) || facts(&ray).real() != Some(true) {
            return Ok(None);
        }
        let analytic = c.asymptotic_is_meromorphic(arg, x, at)? == Some(true);
        if !analytic && !continuous_algebraic(c, arg, x, at, &near)? {
            undecided = true;
            return Ok(None);
        }
        match facts(&mid).integer() {
            Some(false) => {
                let round = if *f == Func::Ceiling { *f } else { Func::Floor };
                some(c.func_r(round, vec![mid])?)
            }
            Some(true) => match match ray_sign(c, &ray, &mid)? {
                None if analytic => leading_sign(c, arg, x, at, left)?,
                sign => sign,
            } {
                Some(sign) => some(match (*f, sign) {
                    (Func::Ceiling, 1) => c.add2_(&mid, &c.one()),
                    (Func::Floor | Func::Frac, -1) => c.sub_r(&mid, &c.one())?,
                    _ => mid,
                }),
                None => {
                    undecided = true;
                    Ok(None)
                }
            },
            None => {
                undecided = true;
                Ok(None)
            }
        }
    })?;
    Ok((!undecided).then_some(value))
}

/// Real powers of nonnegative bases and absolute values can be continuous
/// without being meromorphic. Do not infer continuity across a pole or a
/// complex cut merely because substitution gives a finite value there.
fn continuous_algebraic(c: &Context, arg: &Expr, x: &Expr, at: &Expr, near: &Expr) -> Result<bool> {
    let nodes = crate::traverse::post_order(std::slice::from_ref(arg));
    if nodes.len() > 64 {
        return Ok(false);
    }
    for n in nodes {
        if n == *x {
            continue;
        }
        if !has(&n, x) {
            if finite(&n) != Some(true) {
                return Ok(false);
            }
            continue;
        }
        match n.node() {
            Node::Add(_) | Node::Mul(_) | Node::Func(Func::Abs, _) => (),
            Node::Pow([base, exponent]) if exponent.as_number().is_some() => {
                let center = c.subs1(base, x, at)?;
                if !(positive(exponent) == Some(true) || zero(&center) == Some(false)) {
                    return Ok(false);
                }
                if !matches!(exponent.as_number(), Some(Number::Integer(_)))
                    && (facts(&center).nonnegative() != Some(true)
                        || facts(&c.subs1(base, x, near)?).nonnegative() != Some(true))
                {
                    return Ok(false);
                }
            }
            _ => return Ok(false),
        }
    }
    Ok(true)
}

fn ray_sign(c: &Context, ray: &Expr, mid: &Expr) -> Result<Option<i8>> {
    let delta = c.sub_r(ray, mid)?;
    Ok(match (zero(&delta), positive(&delta), negative(&delta)) {
        (Some(true), _, _) => Some(0),
        (_, Some(true), _) => Some(1),
        (_, _, Some(true)) => Some(-1),
        _ => None,
    })
}

fn has_rounding(e: &Expr) -> bool {
    crate::traverse::any_post_order(std::slice::from_ref(e), |n| {
        matches!(
            n.node(),
            Node::Func(Func::Floor | Func::Ceiling | Func::Frac, _)
        )
    })
}

/// For an analytic real germ, the first nonzero derivative fixes the sign
/// of its change. Unknown derivatives are not treated as zero.
fn leading_sign(c: &Context, arg: &Expr, x: &Expr, at: &Expr, left: bool) -> Result<Option<i8>> {
    let mut d = arg.clone();
    for k in 1..=8 {
        d = c.diff1(&d, x)?;
        if zero(&d) == Some(true) {
            return Ok(Some(0));
        }
        let coefficient = c.subs1(&d, x, at)?;
        if zero(&coefficient) == Some(true) {
            continue;
        }
        let sign = match (
            facts(&coefficient).positive(),
            facts(&coefficient).negative(),
        ) {
            (Some(true), _) => 1,
            (_, Some(true)) => -1,
            _ => return Ok(None),
        };
        return Ok(Some(if left && k % 2 != 0 { -sign } else { sign }));
    }
    Ok(None)
}
