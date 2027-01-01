use super::*;

// ---------------------------------------------------------------------------
// Pow

/// The angle of `b**x`, `Im(x*log(b))`, for finite complex numbers other
/// than zero of moderate size.
fn angle(b: &Expr, x: &Expr) -> Option<f64> {
    let c = b.context();
    let value = |e: &Expr| {
        let (re, im) = match e.as_number() {
            Some(n) => (n.to_f64(), 0.0),
            None => {
                let (re, im) = c.pure_complex(e)?;
                (re.as_number()?.to_f64(), im.as_number()?.to_f64())
            }
        };
        Some(num_complex::Complex64::new(re, im)).filter(|z| (1e-6..1e6).contains(&z.norm()))
    };
    Some((value(x)? * value(b)?.ln()).im).filter(|angle| angle.abs() < 1e4)
}

/// What the angle of a power of complex numbers rules out.
fn not_by_angle(b: &Expr, x: &Expr, f: Fact) -> Option<bool> {
    // For a positive number that is written in another way its value will do.
    let number = |b: &Expr| -> Option<Expr> {
        if f != Fact::Imaginary || !t(b, Fact::Positive) || !crate::assume::is_number(b) {
            return None;
        }
        if let Some(error) = crate::build::take_deferred_error() {
            crate::build::defer_error(error);
            return None;
        }
        let value = b.context().evalf(b, 15, &crate::EvalfOptions::default());
        if crate::build::take_deferred_error().is_some() {
            return None;
        }
        value
            .ok()
            .filter(|v| v.as_number().is_some_and(|n| n.prec() != 1))
    };
    let part = |angle: f64| match f {
        Fact::Imaginary => Some(angle.cos()),
        Fact::Real
        | Fact::ExtendedReal
        | Fact::Positive
        | Fact::ExtendedPositive
        | Fact::Negative
        | Fact::ExtendedNegative => Some(angle.sin()),
        _ => None,
    };
    let angle = angle(b, x).or_else(|| angle(&number(b)?, x))?;
    let away = part(angle)?.abs() > 1e-6;
    away.then_some(false)
}

pub(super) fn pow(e: &Expr, f: Fact) -> R {
    let (b, x) = (&e.args()[0], &e.args()[1]);
    match pow_by_rule(e, f) {
        Some(None) => Some(not_by_angle(b, x, f)),
        known => known,
    }
}

fn pow_by_rule(e: &Expr, f: Fact) -> R {
    let c = e.context();
    let (b, x) = (&e.args()[0], &e.args()[1]);
    let is_e = |y: &Expr| matches!(y.node(), Node::Special(Special::E));
    let half = x.as_number().is_some_and(|n| matches!(n, Number::Rational(r) if r.numer().is_one() && r.denom() == &Integer::Small(2)));
    Some(match f {
        // Pow._eval_is_polar
        Fact::Polar => is(b, Fact::Polar),
        Fact::Algebraic => pow_algebraic(&c, b, x),
        Fact::Complex => {
            if is_e(b) {
                fuzzy_or([is(x, Fact::Complex), is(x, Fact::ExtendedNegative)])
            } else if t(b, Fact::Complex)
                && t(x, Fact::Complex)
                && pow_finite(&c, b, x) == Some(true)
            {
                Some(true)
            } else {
                None
            }
        }
        Fact::Composite => {
            let ok = t(b, Fact::Integer)
                && t(x, Fact::Integer)
                && ((t(&c.sub_(b, &c.one()), Fact::Positive)
                    && t(&c.sub_(x, &c.one()), Fact::Positive))
                    || (t(&c.add_(vec![b.clone(), c.one()]), Fact::Negative)
                        && t(x, Fact::Positive)
                        && t(x, Fact::Even)));
            ok.then_some(true)
        }
        Fact::Even => {
            if t(x, Fact::Integer) && t(x, Fact::Positive) {
                // sqrt(2)**2 is even though sqrt(2) isn't.
                is(b, Fact::Even).filter(|even| *even || t(b, Fact::Rational))
            } else {
                None
            }
        }
        Fact::ExtendedNegative => pow_extended_negative(b, x, half),
        Fact::Negative => {
            let r = pow_extended_negative(b, x, half);
            if r == Some(true) {
                is(e, Fact::Finite)
            } else {
                r
            }
        }
        Fact::ExtendedPositive => pow_extended_positive(&c, b, x),
        Fact::ExtendedReal => pow_extended_real(&c, b, x),
        Fact::Finite => pow_finite(&c, b, x),
        Fact::Imaginary => pow_imaginary(&c, b, x),
        Fact::Integer => pow_integer(&c, e, b, x),
        Fact::Odd => {
            if t(x, Fact::Integer) {
                if t(x, Fact::Positive) {
                    is(b, Fact::Odd).filter(|odd| *odd || t(b, Fact::Rational))
                } else if t(x, Fact::Nonnegative) && t(b, Fact::Odd) {
                    Some(true)
                } else if b.as_number().is_some_and(Number::is_minus_one) {
                    Some(true)
                } else {
                    None
                }
            } else {
                None
            }
        }
        Fact::Prime => {
            (t(b, Fact::Integer) && t(x, Fact::Integer) && t(&c.sub_(x, &c.one()), Fact::Positive))
                .then_some(false)
        }
        Fact::Rational => pow_rational(&c, b, x),
        Fact::Zero => pow_zero(&c, b, x),
        _ => return None,
    })
}

fn pow_finite(c: &Context, b: &Expr, x: &Expr) -> Option<bool> {
    if t(x, Fact::Negative) {
        if t(b, Fact::Zero) {
            return Some(false);
        }
        if t(b, Fact::Infinite) || t(b, Fact::Nonzero) {
            return Some(true);
        }
    }
    let c1 = is(b, Fact::Finite)?;
    let c2 = is(x, Fact::Finite)?;
    let _ = c;
    if c1 && c2 && (t(x, Fact::Nonnegative) || fuzzy_not(is(b, Fact::Zero)) == Some(true)) {
        return Some(true);
    }
    None
}

fn pow_extended_negative(b: &Expr, x: &Expr, half: bool) -> Option<bool> {
    if half && (t(b, Fact::Complex) || t(b, Fact::ExtendedReal)) {
        return Some(false);
    }
    if t(b, Fact::ExtendedNegative) {
        if t(x, Fact::Odd) && t(b, Fact::Finite) {
            return Some(true);
        }
        if t(x, Fact::Even) {
            return Some(false);
        }
    } else if t(b, Fact::ExtendedPositive) {
        if t(x, Fact::ExtendedReal) {
            return Some(false);
        }
    } else if t(b, Fact::Zero) {
        if t(x, Fact::ExtendedReal) {
            return Some(false);
        }
    } else if t(b, Fact::ExtendedNonnegative) {
        if t(x, Fact::ExtendedNonnegative) {
            return Some(false);
        }
    } else if t(b, Fact::ExtendedNonpositive) || t(b, Fact::ExtendedReal) {
        if t(x, Fact::Even) {
            return Some(false);
        }
    }
    None
}

fn pow_extended_positive(c: &Context, b: &Expr, x: &Expr) -> Option<bool> {
    if b == x {
        if t(b, Fact::ExtendedNonnegative) {
            return Some(true);
        }
    } else if t(b, Fact::Positive) {
        if t(x, Fact::Real) {
            return Some(true);
        }
    } else if t(b, Fact::ExtendedNegative) {
        if t(x, Fact::Even) {
            // (-oo)**(-2) is zero.
            return only_if(t(b, Fact::Finite) || t(x, Fact::Nonnegative));
        }
        if t(x, Fact::Odd) {
            return Some(false);
        }
    } else if t(b, Fact::Zero) {
        if t(x, Fact::ExtendedReal) {
            return is(x, Fact::Zero);
        }
    } else if t(b, Fact::ExtendedNonpositive) {
        if t(x, Fact::Odd) {
            return Some(false);
        }
    } else if t(b, Fact::Imaginary) {
        if t(x, Fact::Integer) {
            // m = self.exp % 4
            if let Some(m) = c.mod_eval(x, &c.int(4)) {
                if t(&m, Fact::Zero) {
                    return Some(true);
                }
                if t(&m, Fact::Integer) && fl(&m, Fact::Zero) {
                    return Some(false);
                }
            }
        }
        if t(x, Fact::Imaginary) {
            return only_if(t(&c.func_(Func::Log, vec![b.clone()]), Fact::Imaginary));
        }
    }
    None
}

fn pow_extended_real(c: &Context, b: &Expr, x: &Expr) -> Option<bool> {
    let i = c.imaginary_unit();
    let pi = c.special(Special::Pi);
    if matches!(b.node(), Node::Special(Special::E)) {
        if t(x, Fact::ExtendedReal) {
            return Some(true);
        } else if t(x, Fact::Imaginary) {
            let v = c.div_(&c.mul_(vec![c.int(2), i.clone(), x.clone()]), &pi);
            return is(&v, Fact::Even);
        }
    }
    let Some(real_b) = is(b, Fact::ExtendedReal) else {
        if let Node::Func(Func::Exp, a) = b.node() {
            if t(&a[0], Fact::Imaginary) {
                return only_if(t(x, Fact::Imaginary));
            }
        }
        return None;
    };
    let real_e = is(x, Fact::ExtendedReal)?;
    if real_b && real_e {
        if t(b, Fact::ExtendedPositive)
            || (t(b, Fact::ExtendedNonnegative) && t(x, Fact::ExtendedNonnegative))
            || (t(x, Fact::Integer) && t(b, Fact::ExtendedNonzero))
            || (t(x, Fact::Integer) && t(x, Fact::Nonnegative))
        {
            return Some(true);
        } else if t(b, Fact::ExtendedNegative)
            && x.as_number().is_some_and(Number::is_exact)
            && (t(b, Fact::Finite) || t(x, Fact::Positive))
        {
            return Some(false);
        }
    }
    if real_e && t(x, Fact::ExtendedNegative) && fl(b, Fact::Zero) {
        // The reciprocal of an infinite number is zero, so real.
        return is(&c.pow_(b, &c.neg_(x)), Fact::ExtendedReal)
            .filter(|real| *real || t(b, Fact::Finite));
    }
    let im_b = is(b, Fact::Imaginary);
    let im_e = is(x, Fact::Imaginary);
    if im_b == Some(true) {
        if t(x, Fact::Integer) {
            if t(x, Fact::Even) {
                return Some(true);
            } else if t(x, Fact::Odd) {
                return Some(false);
            }
        } else if im_e == Some(true) && t(&c.func_(Func::Log, vec![b.clone()]), Fact::Imaginary) {
            return Some(true);
        } else if let Node::Add(_) = x.node() {
            let (co, a) = c.as_coeff_add(x);
            if !co.is_zero() && co.is_integer() {
                let p1 = c.pow_(b, &co.expr(c));
                let p2 = c.pow_(b, &a);
                return is(&c.raw_mul(vec![p1, p2]), Fact::ExtendedReal);
            }
        } else if (*b == i || *b == c.neg_(&i)) && t(x, Fact::Real) {
            let h = c.div_(x, &c.int(2));
            if fl(&h, Fact::Integer) {
                return Some(false);
            }
        }
    }
    if real_b && im_e == Some(true) {
        if b.as_number().is_some_and(Number::is_minus_one) {
            return Some(true);
        }
        if let Some(co) = c.as_coefficient(x, Special::ImaginaryUnit) {
            if t(b, Fact::Rational)
                && t(&co, Fact::Rational)
                && t(b, Fact::Nonzero)
                && t(&c.sub_(b, &c.one()), Fact::Nonzero)
                && t(&c.add_(vec![b.clone(), c.one()]), Fact::Nonzero)
                && t(&co, Fact::Nonzero)
            {
                return Some(false);
            }
            // For a negative b the rest of its logarithm, I*pi, gives a real
            // factor.
            let size = c.func_(Func::Abs, vec![b.clone()]);
            let l = c.func_(Func::Log, vec![size]);
            let ok = is(&c.div_(&c.mul_(vec![co, l]), &pi), Fact::Integer);
            if ok.is_some() {
                return ok;
            }
        }
    }
    if !real_b && real_e {
        // `isinstance(e, Rational) and e.p == 1`, Integer 1 included.
        match x.as_number() {
            Some(Number::Rational(r)) if r.numer().is_one() => return Some(false),
            Some(Number::Integer(i)) if i.is_one() => return Some(false),
            _ => {}
        }
        // i = arg(b)*x/pi; return i.is_integer when finite.
        let arg = c.func_(Func::Arg, vec![b.clone()]);
        let i = c.div_(&c.mul_(vec![arg, x.clone()]), &pi);
        if t(&i, Fact::Complex) {
            return is(&i, Fact::Integer);
        }
    }
    None
}

fn pow_imaginary(c: &Context, b: &Expr, x: &Expr) -> Option<bool> {
    if b.maybe_nc() && fl(b, Fact::Commutative) {
        return Some(false);
    }
    if t(b, Fact::Imaginary) && t(x, Fact::Integer) {
        return is(x, Fact::Odd);
    }
    if matches!(b.node(), Node::Special(Special::E)) {
        let fac = c.div_(
            &c.mul_(vec![c.int(2), x.clone()]),
            &c.mul_(vec![c.special(Special::Pi), c.imaginary_unit()]),
        );
        if t(&fac, Fact::Even) {
            return Some(false);
        }
        if t(&fac, Fact::Odd) {
            return Some(true);
        }
        return None;
    }
    if t(x, Fact::Imaginary) && t(&c.func_(Func::Log, vec![b.clone()]), Fact::Imaginary) {
        return Some(false);
    }
    if t(b, Fact::ExtendedReal) && t(x, Fact::ExtendedReal) {
        if t(b, Fact::Positive) {
            return Some(false);
        }
        let rat = is(x, Fact::Rational);
        if rat != Some(true) {
            return rat;
        }
        if t(x, Fact::Integer) {
            return Some(false);
        }
        let h = is(&c.mul_(vec![c.int(2), x.clone()]), Fact::Integer);
        if h == Some(true) {
            // `x` may still be an integer (`n/2`): a negative base then
            // gives a real power. Only a proven half-integer is imaginary.
            return match is(b, Fact::Negative) {
                Some(true) => fl(x, Fact::Integer).then_some(true),
                sign => sign,
            };
        }
        return h;
    }
    if fl(b, Fact::ExtendedReal) && t(x, Fact::Real) {
        // i = arg(b)*e/pi; (2*i).is_odd
        let arg = c.func_(Func::Arg, vec![b.clone()]);
        let i = c.div_(&c.mul_(vec![arg, x.clone()]), &c.special(Special::Pi));
        return is(&c.mul_(vec![c.int(2), i]), Fact::Odd);
    }
    None
}

fn pow_integer(c: &Context, e: &Expr, b: &Expr, x: &Expr) -> Option<bool> {
    // (3/2)**x can be 2 for an irrational x.
    if t(b, Fact::Rational) && fl(b, Fact::Integer) && t(x, Fact::Rational) && t(x, Fact::Positive)
    {
        return Some(false);
    }
    if t(b, Fact::Integer) && t(x, Fact::Integer) {
        if b.as_number().is_some_and(Number::is_minus_one) {
            return Some(true);
        }
        if t(x, Fact::Nonnegative) || t(x, Fact::Positive) {
            return Some(true);
        }
    }
    if t(b, Fact::Integer) && t(x, Fact::Negative) && (t(x, Fact::Finite) || t(x, Fact::Integer)) {
        let m1 = c.sub_(b, &c.one());
        let p1 = c.add_(vec![b.clone(), c.one()]);
        if fuzzy_not(is(&m1, Fact::Zero)) == Some(true)
            && fuzzy_not(is(&p1, Fact::Zero)) == Some(true)
        {
            return Some(false);
        }
    }
    // `b.is_Number and e.is_Number`: oo, -oo and nan are Numbers too.
    let is_number_class = |v: &Expr| {
        v.is_number()
            || matches!(
                v.node(),
                Node::Special(Special::Infinity | Special::NegativeInfinity | Special::NaN)
            )
    };
    if is_number_class(b) && is_number_class(x) {
        let check = c.rebuild_or_defer(e.node(), e.args().to_vec());
        return Some(matches!(check.as_number(), Some(Number::Integer(_))));
    }
    if t(x, Fact::Negative) && t(b, Fact::Positive) && t(&c.sub_(b, &c.one()), Fact::Positive) {
        return Some(false);
    }
    if t(x, Fact::Negative)
        && t(b, Fact::Negative)
        && t(&c.add_(vec![b.clone(), c.one()]), Fact::Negative)
    {
        return Some(false);
    }
    None
}

fn pow_rational(c: &Context, b0: &Expr, x0: &Expr) -> Option<bool> {
    if t(x0, Fact::Integer)
        && t(b0, Fact::Rational)
        && fuzzy_not(fuzzy_and([is(x0, Fact::Negative), is(b0, Fact::Zero)])) == Some(true)
    {
        return Some(true);
    }
    let (sb, se) = c.as_base_exp(&c.raw_pow(b0, x0));
    let p = c.pow_(&sb, &se);
    if !matches!(p.node(), Node::Pow(_)) {
        return is(&p, Fact::Rational);
    }
    let (b, x) = c.as_base_exp(&p);
    let exact = |y: &Expr| y.as_number().is_some_and(Number::is_exact);
    if exact(&x) && exact(&b) {
        return Some(false);
    }
    if t(&x, Fact::Integer) {
        if t(&b, Fact::Rational) {
            if fuzzy_not(is(&b, Fact::Zero)) == Some(true) || t(&x, Fact::Nonnegative) {
                return Some(true);
            }
            if b == x {
                return Some(true);
            }
        } else if t(&b, Fact::Irrational) {
            // Irrationality alone is preserved only by inversion (and
            // the identity). E and pi are stronger: a nonzero integer
            // power of a transcendental number cannot be algebraic.
            if matches!(b.node(), Node::Special(Special::E | Special::Pi)) {
                return is(&x, Fact::Zero);
            }
            if t(&x, Fact::Zero) {
                return Some(true);
            }
            if x.is_one() || x.as_number().is_some_and(|n| *n == Number::int(-1)) {
                return Some(false);
            }
        }
    }
    if matches!(b.node(), Node::Special(Special::E))
        && t(&x, Fact::Rational)
        && t(&x, Fact::Nonzero)
    {
        return Some(false);
    }
    None
}

/// Whether `exp(x)` is zero: its real part must be negative infinity.
pub(super) fn exp_zero(x: &Expr) -> Option<bool> {
    if matches!(x.node(), Node::Special(Special::NegativeInfinity)) {
        Some(true)
    } else if x.never_infinite()
        || !may_be_infinite(x) && !crate::build::expr_series_support::has_illegal(x)
        || t(x, Fact::ExtendedNonnegative)
    {
        Some(false)
    } else {
        None
    }
}

fn pow_zero(c: &Context, b: &Expr, x: &Expr) -> Option<bool> {
    if t(b, Fact::Zero) {
        if t(x, Fact::ExtendedPositive) {
            return Some(true);
        } else if t(x, Fact::ExtendedNonpositive) {
            return Some(false);
        }
    } else if matches!(b.node(), Node::Special(Special::E)) {
        return exp_zero(x);
    } else if fl(b, Fact::Zero) {
        if t(b, Fact::Finite) && t(x, Fact::Finite) {
            return Some(false);
        } else if t(x, Fact::Negative) {
            return is(b, Fact::Infinite);
        } else if t(x, Fact::Nonnegative) {
            return Some(false);
        } else if t(x, Fact::Infinite) && t(x, Fact::ExtendedReal) {
            let a = c.sub_(&c.one(), &c.func_(Func::Abs, vec![b.clone()]));
            if t(&a, Fact::ExtendedPositive) {
                return is(x, Fact::ExtendedPositive);
            } else if t(&a, Fact::ExtendedNegative) {
                return is(x, Fact::ExtendedNegative);
            }
        }
    } else if t(b, Fact::Finite) && t(x, Fact::Negative) {
        return Some(false);
    }
    None
}

fn pow_algebraic(c: &Context, b: &Expr, x: &Expr) -> Option<bool> {
    let is_one = |y: &Expr| is(&c.sub_(y, &c.one()), Fact::Zero);
    // Zero to a negative power is a pole, not an algebraic number.
    // Unknown exponent sign must not imply finiteness (#30523).
    if t(b, Fact::Zero) {
        if t(x, Fact::ExtendedNegative) {
            return Some(false);
        }
        if t(x, Fact::ExtendedNonnegative) {
            return Some(true);
        }
        return None;
    }
    if is_one(b) == Some(true) {
        return Some(true);
    }
    if matches!(b.node(), Node::Special(Special::E)) {
        // `Pow(E, x)` (with `exp_is_pow`, or unevaluated): re-evaluated,
        // a different expression answers for it.
        let s = c.pow_(b, x);
        if !matches!(s.node(), Node::Pow([sb, _]) if sb == b) {
            return is(&s, Fact::Algebraic);
        }
        if t(x, Fact::Nonzero) {
            if t(x, Fact::Algebraic) {
                return Some(false);
            } else if t(&c.div_(x, &c.special(Special::Pi)), Fact::Rational) {
                return Some(false);
            }
            let ipi = c.mul_(vec![c.imaginary_unit(), c.special(Special::Pi)]);
            if t(&c.div_(x, &ipi), Fact::Rational) {
                return Some(true);
            }
        }
        return None;
    }
    if t(x, Fact::Rational) {
        // Reciprocals of infinite bases are zero, despite the base itself
        // being non-algebraic. Do not confuse these with transcendental
        // finite bases (#30667).
        if t(b, Fact::Infinite) {
            if t(x, Fact::Positive) {
                return Some(false);
            }
            if t(x, Fact::Nonpositive) {
                return Some(true);
            }
            return None;
        }
        if fl(b, Fact::Algebraic) {
            // log(-k) for an integer k >= 0 isn't algebraic, but may be
            // infinite, where its reciprocal is 0.
            return is(x, Fact::Zero).filter(|zero| {
                *zero
                    || t(x, Fact::Positive)
                    || t(b, Fact::Finite)
                    || matches!(b.node(), Node::Symbol(_))
            });
        }
        if fl(b, Fact::Zero) {
            if t(x, Fact::Nonzero) {
                return is(b, Fact::Algebraic);
            } else if t(b, Fact::Algebraic) {
                return Some(true);
            }
        }
        if t(x, Fact::Positive) {
            return is(b, Fact::Algebraic);
        }
    } else if t(b, Fact::Algebraic) && t(x, Fact::Algebraic) {
        if (fuzzy_not(is(b, Fact::Zero)) == Some(true) && fuzzy_not(is_one(b)) == Some(true))
            || fl(b, Fact::Integer)
            || t(b, Fact::Irrational)
        {
            return is(x, Fact::Rational);
        }
    }
    None
}
