//! The series of `exp(g)` where `g` tends to `-oo`.
//!
//! For `g = -1/x` it is smaller than every power of `x`, but for
//! `g = a*log(x + x**2)` it is `x**a*(1 + a*x + ...)`.
#[allow(unused_imports)]
use crate::prelude::*;

use super::leading::Logx;
use super::*;

/// Whether `g` can grow like a logarithm: it has one, or a function that is
/// not known to have none in its expansions.
fn may_be_logarithmic(g: &Expr, x: &Expr, logx: Logx) -> bool {
    logx.is_some_and(|l| has(g, l))
        || crate::traverse::any_post_order(std::slice::from_ref(g), |n| {
            matches!(n.node(), Node::Func(f, _) if has(n, x) && !matches!(
                f,
                Func::Exp
                    | Func::Sin
                    | Func::Cos
                    | Func::Tan
                    | Func::Cot
                    | Func::Sec
                    | Func::Csc
                    | Func::Sinh
                    | Func::Cosh
                    | Func::Tanh
                    | Func::Coth
                    | Func::Sech
                    | Func::Csch
                    | Func::Atan
                    | Func::Abs
                    | Func::Sign
                    | Func::Piecewise
            ))
        })
}

/// `exp(g)` up to `O(x**n)`, for a `g` that tends to `-oo` as `x` tends to 0
/// from the right.
pub(super) fn series(
    c: &Context,
    e: &Expr,
    g: &Expr,
    x: &Expr,
    n: &Expr,
    logx: Logx,
) -> Result<Expr> {
    let flat = || c.asymptotic_order_x(&c.pow_r(x, n)?, x);
    if !may_be_logarithmic(g, x, logx) {
        return flat();
    }
    let log = c.log_(x)?;
    let g = match logx {
        Some(l) => c.subs1(g, l, &log)?,
        None => g.clone(),
    };
    let power = match c.asymptotic_limit(&c.div_r(&g, &log)?, x, &c.zero(), "+") {
        Ok(power) => power,
        Err(error) if matches!(exc(&error), Exc::NotImpl | Exc::Pole) => return Ok(e.clone()),
        Err(error) => return Err(error),
    };
    // `log(sqrt(2)**(2/log(2)))` is 1.
    let power = if power.as_number().is_none()
        && crate::assume::is_number(&power)
        && !has_illegal(&power)
    {
        c.simplify(&power, Default::default())?
    } else {
        power
    };
    if power == c.oo() || parameter_signs::sign_of(c, &c.sub_r(&power, n)?) == Some(1) {
        return flat();
    }
    if has(&power, x)
        || has_illegal(&power)
        || crate::traverse::any_post_order(std::slice::from_ref(&power), |n| {
            is_limit(n) || matches!(n.node(), Node::Func(Func::Piecewise, _))
        })
    {
        return Ok(e.clone());
    }
    let rest = c.expand_r(&c.sub_r(&g, &c.mul_r(vec![power.clone(), log])?)?)?;
    let at = c.asymptotic_limit(&rest, x, &c.zero(), "+")?;
    if has(&at, x) || has_illegal(&at) || is_limit(&at) {
        return Ok(e.clone());
    }
    // With a symbol for `log(x)`: in `exp(rest)` it would become the power of
    // `x` again.
    let l = match logx {
        Some(l) => l.clone(),
        None => c.dummy(Some("logx"), &[], None)?,
    };
    let terms = match c.asymptotic_nser(&g, x, n, Some(&l), &c.one()) {
        Ok(terms) => c.remove_o(&terms),
        Err(error) if matches!(exc(&error), Exc::NotImpl | Exc::Pole) => return Ok(e.clone()),
        Err(error) => return Err(error),
    };
    let terms = c.expand_r(&c.sub_r(&terms, &c.mul_r(vec![power.clone(), l.clone()])?)?)?;
    let s = c.asymptotic_nser(&c.exp_(&terms)?, x, n, Some(&l), &c.one())?;
    let s = match logx {
        Some(_) => s,
        None => c.subs1(&s, &l, &c.log_(x)?)?,
    };
    let s = c.expand_r(&c.mul_r(vec![c.pow_r(x, &power)?, s])?)?;
    if power.as_number().is_some() {
        c.add_r(vec![s, flat()?])
    } else {
        Ok(s)
    }
}
