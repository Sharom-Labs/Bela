//! Growth and branch information not carried by substitution at an endpoint.

use super::*;

pub(super) enum Decision {
    Value(Expr),
    Held,
}

pub(super) fn limit(
    c: &Context,
    e: &Expr,
    x: &Expr,
    at: &Expr,
    dir: &str,
) -> Result<Option<Decision>> {
    if *at == c.oo() {
        for node in post_order(std::slice::from_ref(e)) {
            if let Node::Func(Func::Zeta, a) = node.node()
                && a.len() == 1
                && has(&a[0], x)
                && c.asymptotic_limit(&a[0], x, at, dir)? == c.neg_oo()
            {
                // The functional equation includes sin(pi*s/2), with
                // arbitrarily large excursions between its trivial zeros.
                // An enclosing expression might suppress those excursions,
                // but a constant value for zeta cannot establish that.
                return Ok(Some(Decision::Held));
            }
        }
        for node in post_order(std::slice::from_ref(e)) {
            let base = match node.node() {
                Node::Func(Func::Log, a) if a.len() == 1 => &a[0],
                Node::Pow([base, power])
                    if has(power, x)
                        && oscillates(base, x)
                        && !c
                            .asymptotic_limit(power, x, at, dir)
                            .is_ok_and(|v| finite(&v) == Some(true)) =>
                {
                    base
                }
                _ => continue,
            };
            if oscillates(base, x)
                && let Ok(range) = c.asymptotic_limit(base, x, at, dir)
                && crate::calculus::accumbounds::is_accum(&range)
                && positive(crate::calculus::accumbounds::bounds(&range).0) != Some(true)
            {
                // It passes zero again and again, where the logarithm is
                // infinite: it, or a power with a growing exponent, has no
                // order beside other terms.
                return Ok(Some(Decision::Held));
            }
        }
        if let Node::Pow([base, v]) = e.node()
            && let Node::Func(Func::Ei, a) = base.node()
            && has(&a[0], x)
        {
            let t = c.new_dummy(None, &[(Fact::Positive, true)]);
            let u_on_ray = c.subs1(&a[0], x, &t)?;
            let v_on_ray = c.subs1(v, x, &t)?;
            if facts(&u_on_ray).real() == Some(true)
                && facts(&v_on_ray).real() == Some(true)
                && c.asymptotic_limit(&a[0], x, at, dir)? == c.oo()
            {
                // log(Ei(u))/u -> 1 on the positive real ray. The limit of
                // v*log(Ei(u)) is consequently that of v*u, including
                // divergence of either sign.
                let scale = c.mul_r(vec![a[0].clone(), v.clone()])?;
                let limit = c.asymptotic_limit(&scale, x, at, dir)?;
                return Ok(Some(
                    if facts(&limit).extended_real() == Some(true) && !has(&limit, x) {
                        Decision::Value(c.exp_(&limit)?)
                    } else {
                        Decision::Held
                    },
                ));
            }
        }
    }
    if finite(at) == Some(true)
        && let Node::Func(f @ (Func::LogIntegral | Func::OffsetLogIntegral), a) = e.node()
        && has(&a[0], x)
        && c.subs1(&a[0], x, at)?.is_zero()
        && c.asymptotic_is_meromorphic(&a[0], x, at)? == Some(true)
    {
        let t = c.new_dummy(None, &[(Fact::Positive, true)]);
        let near = if dir == "-" {
            c.sub_r(at, &t)?
        } else {
            c.add2_(at, &t)
        };
        let arg = c.subs1(&a[0], x, &near)?;
        if facts(&arg).real() == Some(true)
            && let Ok((coef, degree)) = c.asymptotic_leadterm(&arg, &t, None, &c.one())
            && positive(&degree) == Some(true)
        {
            let mut value = if negative(&coef) == Some(true) {
                // li(-r) = i*pi - E1(-log(r)-i*pi), r > 0. E1 decays
                // when its real part tends to +oo at fixed imaginary part.
                c.mul_r(vec![c.imaginary_unit(), c.pi()])?
            } else if positive(&coef) == Some(true) {
                c.zero()
            } else {
                return Ok(Some(Decision::Held));
            };
            if *f == Func::OffsetLogIntegral {
                value = c.sub_r(&value, &c.func_r(Func::LogIntegral, vec![c.int(2)])?)?;
            }
            return Ok(Some(Decision::Value(value)));
        }
    }
    Ok(None)
}
