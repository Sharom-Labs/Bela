//! Local special values and differentiation in the main argument. Parameter
//! derivatives are left unevaluated.
use bela_core::{Context, Expr, Func};
use bela_mp::mpf::{self, Rnd};
use bela_mp::special::{Num, jacobi_elliptic::jacobi_elliptic};

pub(crate) fn special_value(c: &Context, f: Func, x: &Expr, m: &Expr) -> Option<Expr> {
    use Func::*;
    if x.is_zero() && m.as_number().is_some() {
        return Some(if matches!(f, JacobiCn | JacobiDn) {
            c.one()
        } else {
            c.zero()
        });
    }
    if m.is_zero() {
        return match f {
            JacobiSn => Some(c.func_(Sin, vec![x.clone()])),
            JacobiCn => Some(c.func_(Cos, vec![x.clone()])),
            JacobiDn if x.as_number().is_some() => Some(c.one()),
            JacobiAmplitude => Some(x.clone()),
            _ => None,
        };
    }
    None
}

pub(crate) fn fdiff(c: &Context, f: Func, a: &[Expr], i: usize) -> Option<Expr> {
    use Func::*;
    if i != 0 {
        return None;
    }
    let j = |g| c.func_(g, a.to_vec());
    Some(match f {
        JacobiSn => c.mul_(vec![j(JacobiCn), j(JacobiDn)]),
        JacobiCn => c.neg_(&c.mul_(vec![j(JacobiSn), j(JacobiDn)])),
        JacobiDn => c.neg_(&c.mul_(vec![a[1].clone(), j(JacobiSn), j(JacobiCn)])),
        JacobiAmplitude => j(JacobiDn),
        _ => return None,
    })
}

pub(crate) fn evalf(c: &Context, f: Func, a: &[Expr], prec: i64) -> Option<Expr> {
    const MAX_EXTRA: i64 = 4096;
    let work = prec.checked_add(64)?;
    let initial = c.sp_function_args(a, work)?;
    let [Num::R(x), Num::R(m)] = initial.as_slice() else {
        return None;
    };
    if x.is_special() || m.is_special() {
        return None;
    }
    // Guard against lost periods for large arguments, and loss of the
    // complement 1-m when it is small. Don't interpret a rounded 1 as
    // the degenerate exact parameter.
    let r = Rnd::Nearest;
    let mag = |v: &mpf::Mpf| v.exp.to_i64()?.checked_add(v.bc);
    let phase = mag(x)?.max(0).saturating_add(mag(m)?.max(0));
    if phase > MAX_EXTRA {
        return None;
    }
    let complement = mpf::mpf_sub(&mpf::Mpf::one(), m, work, r);
    if complement.is_zero() && !a[1].as_number().is_some_and(|n| n.is_one()) {
        return None;
    }
    let near_one = if complement.is_zero() {
        0
    } else {
        mag(&complement)?.saturating_neg().max(0)
    };
    let extra = phase.saturating_add(near_one);
    if extra > MAX_EXTRA {
        return None;
    }
    let p = work.checked_add(extra)?;
    let inputs = c.sp_function_args(a, p)?;
    let [Num::R(x), Num::R(m)] = inputs.as_slice() else {
        return None;
    };
    let result = jacobi_elliptic(x, m, p);
    if let Some(error) = mpf::take_arithmetic_error() {
        return c.sp_value(Err(error), prec);
    }
    let [sn, cn, dn, am] = result.ok()??;
    let v = match f {
        Func::JacobiSn => sn,
        Func::JacobiCn => cn,
        Func::JacobiDn => dn,
        Func::JacobiAmplitude => am,
        _ => return None,
    };
    c.sp_value(Ok(Num::R(mpf::mpf_pos(&v, prec, r))), prec)
}
