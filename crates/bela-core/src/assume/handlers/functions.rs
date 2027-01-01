use super::*;

pub(super) fn function(e: &Expr, func: Func, args: &[Expr], f: Fact) -> R {
    if matches!(func, Func::Min | Func::Max) {
        return minmax(func, args, f);
    }
    if func == Func::Piecewise {
        return piecewise(args, f);
    }
    let c = e.context();
    if func.is_codegen_fn() {
        if let Some(r) = crate::build::codegen_fact(&c, func, args, f) {
            return Some(r);
        }
    }
    if func.is_special_fn() || func.is_function_payload() {
        if let Some(r) = crate::build::special_hook::special_fn_fact(&c, func, args, f) {
            return Some(r);
        }
    }
    let a = &args[0];
    let ext = |positive: bool| positive_negative(e, positive);
    let pi = c.special(Special::Pi);
    Some(match (func, f) {
        // Expr's numeric sign test, for functions without their own.
        (Func::Exp, Fact::ExtendedPositive) => {
            if t(a, Fact::ExtendedReal) {
                fuzzy_not(super::powers::exp_zero(a))
            } else if t(a, Fact::Imaginary) {
                let v = c.div_(&c.mul_(vec![c.neg_(&c.imaginary_unit()), a.clone()]), &pi);
                is(&v, Fact::Even)
            } else {
                None
            }
        }
        // log(-oo) is oo.
        (Func::Log, Fact::ExtendedPositive | Fact::ExtendedNonnegative) => {
            is(&c.sub_(a, &c.one()), f).filter(|known| *known || !may_be_infinite(a))
        }
        (Func::Cosh, Fact::ExtendedPositive) if t(a, Fact::ExtendedReal) => Some(true),
        (Func::Abs, Fact::ExtendedPositive) | (Func::Abs, Fact::ExtendedNonzero) => {
            fuzzy_not(is(a, Fact::Zero))
        }
        (_, Fact::ExtendedPositive) => ext(true),
        (_, Fact::ExtendedNegative) => ext(false),

        (Func::Sin | Func::Cos, Fact::Complex) => {
            (t(a, Fact::ExtendedReal) || t(a, Fact::Complex)).then_some(true)
        }
        (Func::Sin | Func::Cos | Func::Sinh | Func::Tanh | Func::Asinh, Fact::ExtendedReal) => {
            if func == Func::Asinh {
                is(a, Fact::ExtendedReal)
            } else {
                t(a, Fact::ExtendedReal).then_some(true)
            }
        }
        (Func::Sin | Func::Cos, Fact::Finite) => t(a, Fact::ExtendedReal).then_some(true),
        (
            Func::Sin | Func::Cos | Func::Tan | Func::Cot | Func::Sec | Func::Csc,
            Fact::Algebraic,
        ) => trig_algebraic(&c, func, a),
        // ReciprocalTrigonometricFunction: the reciprocal's own handler
        (Func::Sec | Func::Csc, Fact::ExtendedReal) => {
            let r = c.func_(reciprocal_of(func), vec![a.clone()]);
            match r.node() {
                // A constant, or what the angle was the inverse of.
                Node::Number(_) | Node::Symbol(_) | Node::Func(Func::Cosh, _) => {
                    if t(&r, Fact::Zero) {
                        return Some(Some(false));
                    }
                    let real = fl(&r, Fact::Zero) && t(&r, Fact::ExtendedReal);
                    return Some(real.then_some(true));
                }
                Node::Special(_) | Node::Compound(crate::expr::Compound::AccumBounds, _) => {
                    return Some(None);
                }
                _ => {}
            }
            handler(&r, Fact::ExtendedReal).flatten()
        }
        (Func::Sec | Func::Csc | Func::Sech | Func::Csch, Fact::Finite) => {
            let r = c.func_(reciprocal_of(func), vec![a.clone()]);
            is(&c.div_(&c.one(), &r), Fact::Finite)
        }
        (Func::Sec, Fact::Complex) => {
            let half = c.rat(Integer::ONE, Integer::Small(2));
            let v = c.sub_(&c.div_(a, &pi), &half);
            (t(a, Fact::Complex) && fl(&v, Fact::Integer)).then_some(true)
        }
        (Func::Csc, Fact::Complex) => {
            (t(a, Fact::Real) && fl(&c.div_(a, &pi), Fact::Integer)).then_some(true)
        }
        (Func::Sech | Func::Csch, Fact::ExtendedReal) => {
            let r = c.func_(reciprocal_of(func), vec![a.clone()]);
            // A real denominator can vanish, making its reciprocal zoo.
            if t(&r, Fact::Zero) {
                Some(false)
            } else if fl(&r, Fact::Zero) {
                is(&r, Fact::ExtendedReal)
            } else {
                None
            }
        }
        // sech(oo) is 0.
        (Func::Sech, Fact::Positive) => t(a, Fact::Real).then_some(true),
        (Func::Csch, Fact::Positive) => {
            if t(a, Fact::ExtendedReal) {
                is(a, Fact::Positive)
            } else {
                None
            }
        }
        (Func::Csch, Fact::Negative) => {
            if t(a, Fact::ExtendedReal) {
                is(a, Fact::Negative)
            } else {
                None
            }
        }
        (Func::Asec, Fact::ExtendedReal) => {
            if fl(a, Fact::ExtendedReal) {
                Some(false)
            } else {
                fuzzy_or([
                    is(&c.sub_(a, &c.one()), Fact::Nonnegative),
                    is(&c.sub_(&c.neg_(a), &c.one()), Fact::Nonnegative),
                ])
            }
        }
        (Func::Asech, Fact::ExtendedReal) => fuzzy_and([
            is(a, Fact::ExtendedReal),
            is(a, Fact::Nonnegative),
            is(&c.sub_(&c.one(), a), Fact::Nonnegative),
        ]),
        (Func::Asech | Func::Acsch, Fact::Finite) => fuzzy_not(is(a, Fact::Zero)),
        (Func::Acsch, Fact::Zero) => is(a, Fact::Infinite),
        (Func::Acsch, Fact::ExtendedReal) => is(a, Fact::ExtendedReal),
        (Func::Cot, Fact::Complex) => cot_regular(&c, a),
        (Func::Cot, Fact::Real | Fact::ExtendedReal) if t(a, Fact::Finite) && fl(a, Fact::Real) => {
            // The imaginary part of tan (and cot) is nonzero off the real
            // line: its numerator is ±sinh(2*im(a)).
            Some(false)
        }
        (Func::Cot, Fact::Real) => cot_regular(&c, a),
        (Func::Cot, Fact::Finite) => {
            if cot_regular(&c, a) == Some(true) || t(a, Fact::Imaginary) {
                Some(true)
            } else {
                None
            }
        }
        (Func::Cot, Fact::ExtendedReal) => is(a, Fact::ExtendedReal),
        (Func::Cot, Fact::Zero) => {
            let (rest, m) = c.peeloff_pi_pub(a);
            if !m.is_zero() && t(&rest, Fact::Zero) {
                is(
                    &c.sub_(&m, &c.rat(Integer::ONE, Integer::Small(2))),
                    Fact::Integer,
                )
            } else {
                None
            }
        }
        (Func::Acot, Fact::ExtendedReal) => is(a, Fact::ExtendedReal),
        (Func::Acot, Fact::Negative) => is(a, Fact::Negative),
        (Func::Acot, Fact::Positive) => is(a, Fact::Nonnegative),
        (Func::Acoth, Fact::ExtendedReal) => fuzzy_and([
            is(a, Fact::ExtendedReal),
            fuzzy_or([
                is(&c.sub_(a, &c.one()), Fact::ExtendedNonnegative),
                is(&c.add_(vec![a.clone(), c.one()]), Fact::ExtendedNonpositive),
            ]),
        ]),
        (Func::Acoth, Fact::Finite) => fuzzy_not(fuzzy_or([
            is(&c.sub_(a, &c.one()), Fact::Zero),
            is(&c.add_(vec![a.clone(), c.one()]), Fact::Zero),
        ])),
        (Func::Coth, Fact::Negative) => {
            if t(a, Fact::ExtendedReal) {
                is(a, Fact::ExtendedNegative)
            } else {
                None
            }
        }
        (Func::Coth, Fact::Positive) => {
            if t(a, Fact::ExtendedReal) {
                is(a, Fact::ExtendedPositive)
            } else {
                None
            }
        }
        // TrigonometricFunction._eval_is_rational: s = self.func(*self.args)
        (Func::Sin | Func::Cos | Func::Tan | Func::Cot | Func::Sec | Func::Csc, Fact::Rational) => {
            let s = c.func_(func, vec![a.clone()]);
            match s.node() {
                Node::Func(g, sa) if *g == func => {
                    let sa = &sa[0];
                    if t(sa, Fact::Rational) && fuzzy_not(is(sa, Fact::Zero)) == Some(true) {
                        Some(false)
                    } else {
                        None
                    }
                }
                _ => is(&s, Fact::Rational),
            }
        }
        (Func::Sin | Func::Tan, Fact::Zero) => {
            let (rest, m) = c.peeloff_pi_pub(a);
            if t(&rest, Fact::Zero) {
                is(&m, Fact::Integer)
            } else {
                None
            }
        }
        (Func::Cos, Fact::Zero) => {
            let (rest, m) = c.peeloff_pi_pub(a);
            if t(&rest, Fact::Zero) && !m.is_zero() {
                is(
                    &c.sub_(&m, &c.rat(Integer::ONE, Integer::Small(2))),
                    Fact::Integer,
                )
            } else {
                None
            }
        }
        (Func::Tan, Fact::Complex) => tan_regular(&c, a),
        (Func::Tan, Fact::Real | Fact::ExtendedReal) if t(a, Fact::Finite) && fl(a, Fact::Real) => {
            // The imaginary part of tan (and cot) is nonzero off the real
            // line: its numerator is ±sinh(2*im(a)).
            Some(false)
        }
        (Func::Tan, Fact::Real) => tan_regular(&c, a),
        (Func::Tan, Fact::Finite) => {
            if tan_regular(&c, a) == Some(true) || t(a, Fact::Imaginary) {
                Some(true)
            } else {
                None
            }
        }
        (Func::Tan, Fact::ExtendedReal) => is(a, Fact::ExtendedReal),

        (Func::Asin | Func::Acos, Fact::ExtendedReal) => asin_real(&c, a),
        (Func::Asin, Fact::Negative) => py_and(asin_real(&c, a), || is(a, Fact::Negative)),
        (Func::Asin, Fact::Positive) => py_and(asin_real(&c, a), || is(a, Fact::Positive)),
        (Func::Acos, Fact::Nonnegative) => asin_real(&c, a),
        (Func::Asin | Func::Acos | Func::Atan | Func::Acot, Fact::Rational) => {
            let s = c.func_(func, vec![a.clone()]);
            match s.node() {
                Node::Func(g, sa) if *g == func => {
                    if t(&sa[0], Fact::Rational) {
                        // Transcendental but for the value zero.
                        match func {
                            Func::Atan | Func::Asin => is(&sa[0], Fact::Zero),
                            Func::Acos => is(&c.sub_(&sa[0], &c.one()), Fact::Zero),
                            _ => Some(false),
                        }
                    } else {
                        None
                    }
                }
                _ => is(&s, Fact::Rational),
            }
        }
        (Func::Atan, Fact::Nonnegative) => is(a, Fact::ExtendedNonnegative),
        (Func::Atan, Fact::Positive) => is(a, Fact::ExtendedPositive),
        (Func::Atan, Fact::Real) => is(a, Fact::ExtendedReal),
        (Func::Atan | Func::Asinh, Fact::Zero) => is(a, Fact::Zero),
        (Func::Atan2, Fact::ExtendedReal) => only_if(args.iter().all(|a| t(a, Fact::ExtendedReal))),

        (Func::Sinh | Func::Cosh | Func::Asinh | Func::Acosh, Fact::Finite) => is(a, Fact::Finite),
        // tanh(-oo) is -1, and sinh(-oo) is infinite: not `Negative`.
        (Func::Sinh | Func::Tanh, Fact::Negative) => {
            if t(a, Fact::ExtendedReal) {
                let sign = match func {
                    Func::Tanh => Fact::ExtendedNegative,
                    _ => Fact::Negative,
                };
                is(a, sign)
            } else {
                None
            }
        }
        (Func::Sinh | Func::Tanh, Fact::Positive) => {
            if t(a, Fact::ExtendedReal) {
                let sign = match func {
                    Func::Tanh => Fact::ExtendedPositive,
                    _ => Fact::Positive,
                };
                is(a, sign)
            } else {
                None
            }
        }
        // sinh/cosh/tanh._eval_is_real: (im % pi).is_zero
        (Func::Sinh, Fact::Real) | (Func::Cosh, Fact::Real) | (Func::Tanh, Fact::Real) => {
            if t(a, Fact::Real) || (func == Func::Cosh && t(a, Fact::Imaginary)) {
                return Some(Some(true));
            }
            if func != Func::Tanh && !t(a, Fact::Finite) {
                return Some(None);
            }
            let (re, im) = c.as_real_imag_full(a, true);
            if func == Func::Tanh {
                let half_pi = c.div_(&pi, &c.int(2));
                if re.is_zero()
                    && super::hyperbolic::remainder(&c, &im, &pi) == Some(half_pi.clone())
                {
                    return Some(None);
                }
                super::hyperbolic::remainder(&c, &im, &half_pi).and_then(|m| is(&m, Fact::Zero))
            } else {
                // The imaginary part of cosh has the factor sinh(re) too.
                super::hyperbolic::remainder(&c, &im, &pi)
                    .and_then(|m| is(&m, Fact::Zero))
                    .filter(|real| *real || func == Func::Sinh || fl(&re, Fact::Zero))
            }
        }
        // sinh/cosh._eval_is_zero, through _peeloff_ipi
        (Func::Sinh, Fact::Zero) => {
            let (rest, m) = c.peeloff_ipi_pub(a);
            if t(&rest, Fact::Zero) {
                is(&m, Fact::Integer)
            } else {
                None
            }
        }
        (Func::Cosh, Fact::Zero) => {
            let (rest, m) = c.peeloff_ipi_pub(a);
            if !m.is_zero() && t(&rest, Fact::Zero) {
                is(
                    &c.sub_(&m, &c.rat(Integer::ONE, Integer::Small(2))),
                    Fact::Integer,
                )
            } else {
                None
            }
        }
        (Func::Tanh, Fact::Zero) => {
            if t(a, Fact::Zero) {
                Some(true)
            } else if t(a, Fact::ExtendedReal) && fl(a, Fact::Zero) {
                // tanh is strictly increasing on the real axis. Do not
                // numerically probe an already known nonzero real value;
                // exp(huge) may exceed the numeric exponent range.
                Some(false)
            } else {
                None
            }
        }
        (Func::Atanh, Fact::Zero) => t(a, Fact::Zero).then_some(true),
        // cosh._eval_is_positive / _eval_is_nonnegative
        (Func::Cosh, Fact::Nonnegative) | (Func::Cosh, Fact::Positive) => {
            hyperbolic::cosh_sign(a, f).filter(|known| !*known || t(a, Fact::Finite))
        }
        (Func::Tanh, Fact::Finite) => {
            // denom = cos(im)**2 + sinh(re)**2
            let (re, im) = c.as_real_imag_full(a, true);
            let sq = |x: Expr| c.pow_(&x, &c.int(2));
            let denom = c.add_(vec![
                sq(c.func_(Func::Cos, vec![im])),
                sq(c.func_(Func::Sinh, vec![re])),
            ]);
            if denom.is_zero() {
                Some(false)
            } else if is_number(&denom) {
                Some(true)
            } else if t(a, Fact::ExtendedReal) {
                Some(true)
            } else {
                None
            }
        }
        (Func::Acosh, Fact::ExtendedReal) => fuzzy_and([
            is(a, Fact::ExtendedReal),
            is(&c.sub_(a, &c.one()), Fact::ExtendedNonnegative),
        ])
        // acosh(-oo) is oo.
        .filter(|known| *known || !may_be_infinite(a)),
        (Func::Acosh, Fact::Zero) => t(&c.sub_(a, &c.one()), Fact::Zero).then_some(true),
        (Func::Atanh, Fact::ExtendedReal) => fuzzy_and([
            is(a, Fact::ExtendedReal),
            is(&c.sub_(&c.one(), a), Fact::Nonnegative),
            is(&c.add_(vec![a.clone(), c.one()]), Fact::Nonnegative),
        ]),
        (Func::Atanh, Fact::Finite) => fuzzy_not(fuzzy_or([
            is(&c.sub_(a, &c.one()), Fact::Zero),
            is(&c.add_(vec![a.clone(), c.one()]), Fact::Zero),
        ])),
        (Func::Atanh, Fact::Imaginary) => {
            is(a, Fact::Imaginary).filter(|known| *known || t(a, Fact::Finite))
        }

        (Func::Exp, Fact::ExtendedReal) => {
            if t(a, Fact::ExtendedReal) {
                Some(true)
            } else if t(a, Fact::Imaginary) {
                let v = c.div_(&c.mul_(vec![c.int(-2), c.imaginary_unit(), a.clone()]), &pi);
                is(&v, Fact::Even)
            } else {
                None
            }
        }
        (Func::Exp, Fact::Complex) => {
            let complex = fuzzy_or([is(a, Fact::Complex), is(a, Fact::ExtendedNegative)]);
            // exp(-oo + I*t) can be zero even though the argument is
            // neither Complex (finite) nor ExtendedNegative (real).
            complex.filter(|known| {
                *known
                    || t(a, Fact::ExtendedReal)
                    || !may_be_infinite(a) && !crate::build::expr_series_support::has_illegal(a)
            })
        }
        (Func::Exp, Fact::Finite) => {
            if t(a, Fact::Infinite) {
                if t(a, Fact::ExtendedNegative) {
                    Some(true)
                } else if t(a, Fact::ExtendedPositive) {
                    Some(false)
                } else if t(a, Fact::Finite) {
                    Some(true)
                } else {
                    None
                }
            } else if t(a, Fact::Finite) {
                Some(true)
            } else {
                None
            }
        }
        (Func::Exp, Fact::Rational) => {
            // s = self.func(*self.args): an unevaluated exp asks its value.
            let s = c.func_(Func::Exp, vec![a.clone()]);
            let a = match s.node() {
                Node::Func(Func::Exp, sa) => sa[0].clone(),
                _ => return Some(is(&s, Fact::Rational)),
            };
            let a = &a;
            let z = is(a, Fact::Zero);
            if z == Some(true) {
                Some(true)
            } else if t(a, Fact::Rational) && fuzzy_not(z) == Some(true) {
                Some(false)
            } else {
                None
            }
        }
        (Func::Exp, Fact::Zero) => super::powers::exp_zero(a),
        (Func::Exp, Fact::Algebraic) => {
            let ipi = c.mul_(vec![pi.clone(), c.imaginary_unit()]);
            if t(&c.div_(a, &ipi), Fact::Rational) {
                Some(true)
            } else if fuzzy_not(is(a, Fact::Zero)) == Some(true) {
                if t(a, Fact::Algebraic) || t(&c.div_(a, &pi), Fact::Rational) {
                    Some(false)
                } else {
                    None
                }
            } else {
                None
            }
        }

        (Func::Log, Fact::ExtendedReal) => {
            is(a, Fact::ExtendedPositive).filter(|known| *known || !may_be_infinite(a))
        }
        (Func::Log, Fact::Complex) => {
            fuzzy_and([is(a, Fact::Complex), fuzzy_not(is(a, Fact::Zero))])
        }
        (Func::Log, Fact::Finite) => {
            // Finite arguments can still be zero, where log is not finite.
            fuzzy_and([is(a, Fact::Finite), fuzzy_not(is(a, Fact::Zero))])
        }
        (Func::Log, Fact::Zero) => is(&c.sub_(a, &c.one()), Fact::Zero),
        (Func::Log, Fact::Rational) => {
            let s = c.func_(Func::Log, vec![a.clone()]);
            let sa = match s.node() {
                Node::Func(Func::Log, sa) => sa[0].clone(),
                _ => return Some(is(&s, Fact::Rational)),
            };
            let m1 = is(&c.sub_(a, &c.one()), Fact::Zero);
            if m1 == Some(true) {
                Some(true)
            } else if t(&sa, Fact::Rational) && fuzzy_not(m1) == Some(true) {
                Some(false)
            } else {
                None
            }
        }
        (Func::Log, Fact::Algebraic) => {
            let s = c.func_(Func::Log, vec![a.clone()]);
            if !matches!(s.node(), Node::Func(Func::Log, _)) {
                return Some(is(&s, Fact::Algebraic));
            }
            let m1 = is(&c.sub_(a, &c.one()), Fact::Zero);
            if m1 == Some(true) {
                Some(true)
            } else if fuzzy_not(m1) == Some(true) && t(a, Fact::Algebraic) {
                Some(false)
            } else {
                None
            }
        }

        (Func::Conjugate, Fact::Algebraic) => is(a, Fact::Algebraic),
        // The absolute value of the transcendental number exp(I) is one.
        (Func::Re | Func::Abs, Fact::Algebraic) => of_real(a, f),
        (Func::Im, Fact::Algebraic) => only_if(t(a, Fact::Algebraic)),
        // Conjugation preserves the modulus of every finite complex value.
        // In particular, leaving this unknown for a finite numeric function
        // can send a Gram coefficient down the nonfinite approximation path.
        (Func::Conjugate, Fact::Finite) => t(a, Fact::Finite).then_some(true),
        (Func::Re | Func::Im, Fact::Complex) | (Func::Re | Func::Im, Fact::Finite) => {
            t(a, Fact::Finite).then_some(true)
        }
        // An infinite multiple of I is not `Imaginary`.
        (Func::Re, Fact::Zero) => fuzzy_or([is(a, Fact::Imaginary), is(a, Fact::Zero)])
            .filter(|known| *known || !may_be_infinite(a)),
        (Func::Im, Fact::Zero) => is(a, Fact::ExtendedReal),
        // sign(oo*I) is I, and oo*I is not `Imaginary`.
        (Func::Sign, Fact::Imaginary) => {
            is(a, Fact::Imaginary).filter(|known| *known || !may_be_infinite(a))
        }
        (Func::Sign, Fact::Integer) => is(a, Fact::ExtendedReal),
        (Func::Sign, Fact::Nonnegative) => t(a, Fact::Nonnegative).then_some(true),
        (Func::Sign, Fact::Nonpositive) => t(a, Fact::Nonpositive).then_some(true),
        (Func::Sign, Fact::Zero) => is(a, Fact::Zero),
        (Func::Abs, Fact::Even) => {
            if t(a, Fact::ExtendedReal) {
                is(a, Fact::Even)
            } else {
                None
            }
        }
        (Func::Abs, Fact::Odd) => {
            if t(a, Fact::ExtendedReal) {
                is(a, Fact::Odd)
            } else {
                None
            }
        }
        (Func::Abs, Fact::Integer) => {
            if t(a, Fact::ExtendedReal) {
                is(a, Fact::Integer)
            } else {
                None
            }
        }
        (Func::Abs, Fact::Rational) => {
            if t(a, Fact::ExtendedReal) {
                is(a, Fact::Rational)
            } else {
                None
            }
        }
        (Func::Abs, Fact::Real) => t(a, Fact::Finite).then_some(true),
        (Func::Abs, Fact::Zero) => is(a, Fact::Zero),

        // RoundFunction
        (Func::Floor | Func::Ceiling, Fact::Finite) => is(a, Fact::Finite),
        // They round the real and the imaginary part, so the value for one
        // that isn't real may still be.
        (Func::Floor | Func::Ceiling, Fact::Real | Fact::Integer) => only_if(t(a, Fact::Real)),
        (Func::Floor, Fact::Negative | Fact::Nonnegative)
        | (Func::Ceiling, Fact::Positive | Fact::Nonpositive) => of_real(a, f),
        (Func::Frac, Fact::Finite) => Some(true),
        (Func::Frac, Fact::Real) => only_if(t(a, Fact::ExtendedReal)),
        (Func::Frac, Fact::Imaginary) => {
            let part = c.mul_(vec![c.neg_(&c.imaginary_unit()), a.clone()]);
            only_if(t(a, Fact::Imaginary) && fl(&part, Fact::Integer))
        }
        (Func::Frac, Fact::Integer | Fact::Zero) => of_real(a, Fact::Integer),
        (Func::Frac, Fact::Negative) => Some(false),
        (Func::Mod, Fact::Integer) => {
            let (p, q) = (&args[0], &args[1]);
            let all = fuzzy_and([
                is(p, Fact::Integer),
                is(q, Fact::Integer),
                fuzzy_not(is(q, Fact::Zero)),
            ]);
            (all == Some(true)).then_some(true)
        }
        (Func::Mod, Fact::Nonnegative) => only_if(t(a, Fact::Real) && t(&args[1], Fact::Positive)),
        (Func::Mod, Fact::Nonpositive) => only_if(t(a, Fact::Real) && t(&args[1], Fact::Negative)),
        (
            Func::Factorial
            | Func::Factorial2
            | Func::Binomial
            | Func::RisingFactorial
            | Func::FallingFactorial
            | Func::Gamma
            | Func::LogGamma
            | Func::Polygamma
            | Func::Zeta
            | Func::Beta
            | Func::Catalan,
            _,
        ) => return crate::ext::old_facts::specialist_fact(&c, func, args, f),
        _ => return None,
    })
}
