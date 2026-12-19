use super::*;

/// `TrigonometricFunction._eval_is_algebraic`.
/// `_reciprocal_of` of `sec`, `csc`, `sech` and `csch`.
pub(super) fn reciprocal_of(f: Func) -> Func {
    match f {
        Func::Sec => Func::Cos,
        Func::Csc => Func::Sin,
        Func::Sech => Func::Cosh,
        _ => Func::Sinh,
    }
}

pub(super) fn trig_algebraic(c: &Context, func: Func, a: &Expr) -> Option<bool> {
    let s = c.func_(func, vec![a.clone()]);
    if matches!(s.node(), Node::Func(g, _) if *g == func) {
        if fuzzy_not(is(a, Fact::Zero)) == Some(true) && t(a, Fact::Algebraic) {
            return Some(false);
        }
        if let Some(pc) = c.pi_coeff_pub(a) {
            if t(&pc, Fact::Rational) {
                return Some(true);
            }
        }
        None
    } else {
        is(&s, Fact::Algebraic)
    }
}

/// `arg.is_real and (arg/pi - 1/2).is_integer is False`, for `tan`.
pub(super) fn tan_regular(c: &Context, a: &Expr) -> Option<bool> {
    let pi = c.special(Special::Pi);
    let v = c.sub_(&c.div_(a, &pi), &c.rat(Integer::ONE, Integer::Small(2)));
    (t(a, Fact::Real) && fl(&v, Fact::Integer)).then_some(true)
}

/// Python's `a and b` on fuzzy values.
pub(super) fn py_and(a: Option<bool>, b: impl FnOnce() -> Option<bool>) -> Option<bool> {
    match a {
        Some(true) => b(),
        other => other,
    }
}

/// `arg.is_real and (arg/pi).is_integer is False`, for `cot`.
pub(super) fn cot_regular(c: &Context, a: &Expr) -> Option<bool> {
    let pi = c.special(Special::Pi);
    (t(a, Fact::Real) && fl(&c.div_(a, &pi), Fact::Integer)).then_some(true)
}

/// For a finite nonzero real t, |coth(t)| > 1 exactly.
pub(in crate::assume) fn coth_outside_unit(a: &Expr) -> bool {
    let a = match a.node() {
        Node::Mul(parts)
            if parts.len() == 2 && parts[0].as_number().is_some_and(Number::is_minus_one) =>
        {
            &parts[1]
        }
        Node::Mul(parts)
            if parts.len() == 2 && parts[1].as_number().is_some_and(Number::is_minus_one) =>
        {
            &parts[0]
        }
        _ => a,
    };
    matches!(a.node(), Node::Func(Func::Coth, args)
        if t(&args[0], Fact::Real) && is(&args[0], Fact::Zero) == Some(false))
}

/// `x.is_extended_real and (1 - abs(x)).is_nonnegative`.
pub(super) fn asin_real(c: &Context, a: &Expr) -> Option<bool> {
    if coth_outside_unit(a) {
        return Some(false);
    }
    py_and(is(a, Fact::ExtendedReal), || {
        let v = c.sub_(&c.one(), &c.func_(Func::Abs, vec![a.clone()]));
        is(&v, Fact::Nonnegative)
    })
}
