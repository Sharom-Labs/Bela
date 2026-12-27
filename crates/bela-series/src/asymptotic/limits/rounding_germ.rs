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
        if facts(&mid).real() != Some(true)
            || facts(&c.subs1(arg, x, &near)?).real() != Some(true)
            || c.asymptotic_is_meromorphic(arg, x, at)? != Some(true)
        {
            return Ok(None);
        }
        match facts(&mid).integer() {
            Some(false) => {
                let round = if *f == Func::Ceiling { *f } else { Func::Floor };
                some(c.func_r(round, vec![mid])?)
            }
            Some(true) => match leading_sign(c, arg, x, at, left)? {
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
