use super::*;

impl Evaluator<'_> {
    // -- functions ------------------------------------------------------------

    pub(super) fn evalf_trig(self, v: &Expr, f: Func, arg: &Expr, prec: i64, o: &mut Opts) -> R {
        let func = |m: &Mpf, p: i64| -> Result<Mpf, Fail> {
            match f {
                Func::Cos => Ok(ef::mpf_cos(m, p, RND)),
                Func::Sin => Ok(ef::mpf_sin(m, p, RND)),
                _ => ef::mpf_tan(m, p, RND).map_err(|_| Fail::NotImpl),
            }
        };
        let mut xprec = prec + 20;
        let q = unpack(self.evalf_(arg, xprec, o)?)?;
        if q.im.is_some() {
            return self.evalf_fallback(v, prec, o);
        }
        let Some(mut re) = q.re else {
            return Ok(if f == Func::Cos {
                real(Mpf::one(), prec)
            } else {
                zero()
            });
        };
        let xsize = fastlog(Some(&re));
        if xsize > super::mpmath::MAX_REDUCTION_BITS {
            return Err(Fail::NotImpl);
        }
        if xsize < 1 {
            // cos(x) moves by x**2 times the relative error of x.
            let loss = match f {
                Func::Cos => (xsize.clone() + xsize + 2).min(0.into()),
                _ => 0.into(),
            };
            return Ok(real(
                func(&re, prec)?,
                carried_accuracy(q.re_acc, &loss, prec),
            ));
        }
        if xsize >= 10 {
            xprec = evalf_workprec(&(prec + &xsize))?;
            let q = unpack(self.evalf_(arg, xprec, o)?)?;
            re = q.re.ok_or(Fail::NotImpl)?;
        }
        loop {
            let y = func(&re, prec)?;
            let ysize = fastlog(Some(&y));
            let gap = -ysize;
            let accuracy = accuracy_bound(&((xprec - &xsize) - &gap));
            if accuracy < prec {
                if xprec > o.maxprec() {
                    return Ok(real(y, accuracy));
                }
                xprec = evalf_workprec(&(xprec + gap))?;
                let q = unpack(self.evalf_(arg, xprec, o)?)?;
                re = q.re.ok_or(Fail::NotImpl)?;
                continue;
            }
            return Ok(real(y, prec));
        }
    }

    /// `log(abs(re + I*im))` for a number with `known` accurate bits, unless
    /// the modulus is so close to one that the logarithm loses accuracy.
    fn log_modulus(self, re: Option<&Mpf>, im: &Mpf, known: i64, prec: i64) -> Option<Quad> {
        let parts = (re.cloned().unwrap_or_else(Mpf::zero), im.clone());
        if is_inf_nan(&parts.0) || is_inf_nan(&parts.1) {
            return None;
        }
        let modulus = bela_mp::mpc::mpc_abs(&parts, prec + 10, FAST).ok()?;
        let log = ef::mpf_log(&modulus, prec, RND).ok()?;
        let size = fastlog(Some(&log));
        if size < -1 {
            return None;
        }
        let accuracy = carried_accuracy(known, &-size, prec);
        (accuracy >= prec).then(|| unpack(real(log, accuracy)).ok())?
    }

    /// Whether `e` is proved real, rather than merely rounded to the real axis.
    pub(super) fn has_zero_imaginary_part(self, e: &Expr) -> bool {
        // For a small expression built from entire functions that commute with
        // conjugation, canonicalization can prove equality with its conjugate
        // even when the expression is transcendental. In particular, the two
        // independently rounded exponentials in exp(z) + exp(conjugate(z))
        // should not pick opposite sides of a cut at different precisions.
        let mut pending = vec![e];
        let mut budget = 256;
        let mut conjugation_safe = true;
        while let Some(part) = pending.pop() {
            if budget == 0 || part.is_ordered() {
                conjugation_safe = false;
                break;
            }
            budget -= 1;
            match part.node() {
                Node::Number(n) if n.is_exact() => {}
                Node::Special(Special::ImaginaryUnit | Special::E | Special::Pi) => {}
                Node::Add(a) | Node::Mul(a) => pending.extend(a.iter()),
                Node::Pow([base, exponent])
                    if matches!(base.node(), Node::Special(Special::E))
                        || matches!(exponent.as_number(), Some(Number::Integer(_))) =>
                {
                    pending.extend([base, exponent]);
                }
                Node::Func(Func::Exp | Func::Sin | Func::Cos | Func::Sinh | Func::Cosh, a)
                    if a.len() == 1 =>
                {
                    pending.extend(a.iter());
                }
                _ => {
                    conjugation_safe = false;
                    break;
                }
            }
        }
        if conjugation_safe {
            // The conjugate can have a factor `I` on the other side of a sum.
            let conjugate = self.conjugate_(e);
            if conjugate == *e || self.expand_mul_(&conjugate) == self.expand_mul_(e) {
                return true;
            }
            // Or on the other side of a quotient, as in `2*I/(exp(5*I) - exp(-5*I))`.
            let (top, bottom) = self.fraction(e, true);
            if bottom != self.one() {
                let left = self.mul_(vec![top.clone(), self.conjugate_(&bottom)]);
                let right = self.mul_(vec![self.conjugate_(&top), bottom]);
                if self.expand_mul_(&left) == self.expand_mul_(&right) {
                    return true;
                }
            }
        }
        self.algebraic_imaginary_part_is_zero(e) || self.is_real_termwise(e)
    }

    fn algebraic_imaginary_part_is_zero(self, e: &Expr) -> bool {
        let im = self.intern(Node::Func(Func::Im, vec![e.clone()].into()));
        kernel::ext::certified_sign::algebraic_zero(&im) == Ok(Some(true))
    }

    /// Whether each term of `e` is an algebraic number on the real axis times
    /// real factors of any kind, like `(1 - sqrt(3)*I)**3*exp(-9/10)`.
    fn is_real_termwise(self, e: &Expr) -> bool {
        let terms = match e.node() {
            Node::Add(terms) => &terms[..],
            _ => std::slice::from_ref(e),
        };
        terms.iter().all(|term| {
            let factors = match term.node() {
                Node::Mul(factors) => &factors[..],
                _ => std::slice::from_ref(term),
            };
            let rest: Vec<Expr> = factors
                .iter()
                .filter(|f| kernel::assume::ask(f, kernel::assume::Fact::Real) != Some(true))
                .cloned()
                .collect();
            rest.is_empty() || self.algebraic_imaginary_part_is_zero(&self.mul_(rest))
        })
    }

    pub(super) fn evalf_log(self, arg: &Expr, prec: i64, o: &mut Opts) -> R {
        let workprec = prec + 10;
        let Res::Val(q) = self.evalf_(arg, workprec, o)? else {
            return Ok(Res::Zoo);
        };
        let (mut xre, xim, arg_acc) = (q.re, q.im, q.re_acc);
        let arg_im_acc = q.im_acc;
        // An exact zero, unlike a value without accurate bits, is no bound.
        let exact_zero = xre.is_none() && xim.is_none();
        if exact_zero {
            xre = Some(Mpf::zero());
        }
        if let Some(xim) = xim {
            let known = complex_accuracy(&val(xre.clone(), Some(xim.clone()), arg_acc, arg_im_acc));
            let re = match self.log_modulus(xre.as_ref(), &xim, known, prec) {
                Some(re) => re,
                None => {
                    // log(Abs(arg, evaluate=False), evaluate=False)
                    let abs = self.intern(Node::Func(Func::Abs, vec![arg.clone()].into()));
                    let Res::Val(re) = self.evalf_log(&abs, prec, o)? else {
                        return Err(Fail::NotImpl);
                    };
                    re
                }
            };
            let im_acc = angle_accuracy(xre.as_ref(), &xim, (arg_acc, arg_im_acc), prec);
            // On the cut the sign of the noise in a zero imaginary part
            // would decide the angle, and beside 0 the noise would be one.
            if arg_im_acc < 1
                && arg_acc >= 1
                && let Some(x) = &xre
                && self.has_zero_imaginary_part(arg)
            {
                let angle = (x.sign == 1).then(|| ef::mpf_pi(prec, RND));
                return Ok(val(re.re, angle, re.re_acc, prec));
            }
            let im = ef::mpf_atan2(&xim, &xre.unwrap_or_else(Mpf::zero), prec, FAST)
                .map_err(|_| Fail::NotImpl)?;
            return Ok(val(re.re, Some(im), re.re_acc, im_acc));
        }
        let xre = xre.expect("set above");
        if !exact_zero && arg_acc < 1 && super::function_accuracy::vanishes(&xre) {
            // Only a bound of the argument is known.
            return Err(Fail::NotImpl);
        }
        let imaginary_term = mp::mpf_cmp(&xre, &Mpf::zero()) < 0;
        let mut re =
            ef::mpf_log(&mp::mpf_abs(&xre, 0, FAST), prec, RND).map_err(|_| Fail::NotImpl)?;
        let size = fastlog(Some(&re));
        // The absolute error of a log is the relative one of its argument.
        let mut acc = carried_accuracy(arg_acc, &-size.clone(), prec);
        let substituted = |o: &Opts, arg: &Expr| match &o.subs {
            Some(subs) => self.subs_all(arg, &subs.clone()),
            None => arg.clone(),
        };
        if prec - &size > workprec && !is_inf_nan(&re) && arg.as_number().is_none() && {
            let arg = substituted(o, arg);
            let one = self.int(if imaginary_term { 1 } else { -1 });
            let rest = || self.add_(vec![arg.clone(), one]);
            self.has_plain_unit_modulus(&arg)
                || kernel::ext::certified_sign::algebraic_zero(&rest()) == Ok(Some(true))
        } {
            // |arg| = 1, proved without expanding: log|arg| is exactly 0,
            // where evaluating |arg| - 1 climbs to the most precision.
            re = Mpf::zero();
            acc = prec;
        } else if prec - &size > workprec && !is_inf_nan(&re) {
            // #28790: even a rounded log(1) may hide a nonzero increment.
            // Recover |arg| - 1 accurately before restoring the leading 1.
            let one = self.int(if imaginary_term { 1 } else { -1 });
            // The sum is exact where the 1 in `arg` cancels.
            let add = self.add([one, arg.clone()]).map_err(|_| Fail::NotImpl)?;
            let Res::Val(xq) = self.evalf_(&add, prec, o)? else {
                return Err(Fail::NotImpl);
            };
            if let Some(xre) = xq.re
                && xre != Mpf::zero()
                && xq.re_acc > 1
            {
                if fastlog(Some(&xre)) < -workprec {
                    // log(1 + d) = d - d**2/2 + ...
                    let d = if imaginary_term {
                        mp::mpf_neg(&xre, 0, FAST)
                    } else {
                        xre
                    };
                    re = mp::mpf_pos(&d, prec, RND);
                } else {
                    let prec2 = evalf_workprec(&(workprec - fastlog(Some(&xre))))?;
                    let one = if imaginary_term {
                        Mpf::none()
                    } else {
                        Mpf::one()
                    };
                    let s = mp::mpf_add(&xre, &one, prec2, FAST);
                    re = ef::mpf_log(&mp::mpf_abs(&s, 0, FAST), prec, RND)
                        .map_err(|_| Fail::NotImpl)?;
                }
                acc = carried_accuracy(xq.re_acc, &0.into(), prec);
            } else if acc < 1 {
                let arg = substituted(o, arg);
                if (arg.as_number().is_some() && re.is_zero()) || self.has_unit_modulus(&arg) {
                    re = Mpf::zero();
                    acc = prec;
                } else {
                    // Not told from log(1): the size of the error.
                    re = mp::mpf_shift(&Mpf::one(), -arg_acc.max(1));
                }
            }
        }
        if imaginary_term {
            // Without an accurate bit, not even the sign is known.
            let im_acc = if arg_acc < 1 { -1 } else { prec };
            Ok(val(Some(re), Some(ef::mpf_pi(prec, FAST)), acc, im_acc))
        } else {
            Ok(real(re, acc))
        }
    }

    /// `v`, the inverse tangent of `arg`.
    pub(super) fn evalf_atan(self, v: &Expr, arg: &Expr, prec: i64, o: &mut Opts) -> R {
        let result = self.evalf_(arg, prec + 5, o)?;
        if matches!(result, Res::Zoo) {
            // A non-directional infinity does not select a numerical atan.
            // Fall back to the preserved symbolic expression, not infinity.
            return Err(Fail::NotImpl);
        }
        let q = unpack(result)?;
        if q.im.is_some() {
            // As the other inverse functions. Giving up here would evaluate a
            // whole sum around `v` without following its accuracy.
            return self.evalf_fallback(v, prec, o);
        }
        let Some(xre) = q.re else { return Ok(zero()) };
        Ok(real(
            ef::mpf_atan(&xre, prec, RND),
            carried_accuracy(q.re_acc, &0.into(), prec),
        ))
    }
}

/// The accuracy of `atan2(y, x)`, at most `prec`, from those of `x` and `y`.
fn angle_accuracy(x: Option<&Mpf>, y: &Mpf, (x_acc, y_acc): (i64, i64), prec: i64) -> i64 {
    let Some(x) = x else {
        // On the imaginary axis only the sign of y counts.
        return if y_acc < 1 { -1 } else { prec };
    };
    if x.sign == 1 && y_acc < 1 {
        // On either side of the cut.
        return -1;
    }
    // (x*dy - y*dx)/(x**2 + y**2)
    let (x_size, y_size) = (fastlog(Some(x)), fastlog(Some(y)));
    let size = x_size.clone().max(y_size.clone());
    let angle = if x.sign == 1 {
        0.into()
    } else {
        (y_size.clone() - x_size.clone()).min(0.into())
    };
    let loss = x_size + y_size - size.clone() - size - angle;
    // An error in a small x is small beside y, also if x has no digit.
    let acc = carried_accuracy(x_acc.min(y_acc), &loss, prec);
    // But without a digit of y, its size is only a bound, and x may be larger.
    if y_acc < 1 { acc.min(y_acc) } else { acc }
}
