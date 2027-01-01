use super::*;

impl Evaluator<'_> {
    // -- arithmetic -----------------------------------------------------------

    pub(super) fn evalf_add(self, v: &Expr, prec: i64, o: &mut Opts) -> R {
        if let Some((h, c)) = self.pure_complex(v) {
            let re = self.evalf_(&h.expr(self.0), prec, o)?;
            let im = self.evalf_(&c.expr(self.0), prec, o)?;
            let (Res::Val(re), Res::Val(im)) = (re, im) else {
                return Err(Fail::NotImpl);
            };
            return Ok(val(re.re, im.re, re.re_acc, im.re_acc));
        }
        let oldmaxprec = o.maxprec();
        let mut prec = prec;
        let target_prec = prec;
        let mut i = 0u32;
        let args = sympy_args(v);
        let (re, im, re_acc, im_acc) = loop {
            o.maxprec = Some(oldmaxprec.min(2 * prec));
            let mut terms = Vec::with_capacity(args.len());
            for a in &args {
                terms.push(self.evalf_(a, prec + 10, o)?);
            }
            let n = terms.iter().filter(|t| matches!(t, Res::Zoo)).count();
            if n >= 2 {
                return Ok(real(Mpf::nan(), prec));
            }
            let quads: Vec<&Quad> = terms
                .iter()
                .filter_map(|t| match t {
                    Res::Val(q) => Some(q),
                    Res::Zoo => None,
                })
                .collect();
            let re_terms: Vec<(Mpf, i64)> = quads
                .iter()
                .filter_map(|q| q.re.clone().map(|m| (m, q.re_acc)))
                .collect();
            let im_terms: Vec<(Mpf, i64)> = quads
                .iter()
                .filter_map(|q| q.im.clone().map(|m| (m, q.im_acc)))
                .collect();
            let (re, re_acc) = add_terms(re_terms, prec, target_prec);
            let (im, im_acc) = add_terms(im_terms, prec, target_prec);
            if n == 1 {
                let bad = |m: &Option<Mpf>| m.as_ref().is_some_and(is_inf_nan);
                if bad(&re) || bad(&im) {
                    return Ok(real(Mpf::nan(), prec));
                }
                return Ok(Res::Zoo);
            }
            let r = val(re.clone(), im.clone(), re_acc, im_acc);
            let acc = complex_accuracy(&r);
            if acc >= target_prec {
                break (re, im, re_acc, im_acc);
            }
            if prec - target_prec > o.maxprec() {
                break (re, im, re_acc, im_acc);
            }
            prec += (10 + (1i64 << i.min(40))).max(target_prec - acc);
            i += 1;
            if evalf_ceiling::past_precision_ceiling(prec) {
                break (re, im, re_acc, im_acc);
            }
        };
        o.maxprec = Some(oldmaxprec);
        Ok(val(re, im, re_acc, im_acc))
    }

    pub(super) fn evalf_mul(self, v: &Expr, prec: i64, o: &mut Opts) -> R {
        if let Some((_, h)) = self.pure_complex(v) {
            let Res::Val(im) = self.evalf_(&h.expr(self.0), prec, o)? else {
                return Err(Fail::NotImpl);
            };
            return Ok(val(None, im.re, 0, im.re_acc));
        }
        let args = sympy_args(v);
        let mut has_zero = false;
        let mut special_zoo = false;
        let mut special_inf: Vec<bool> = Vec::new();
        // Evaluated as `evalf_factors` needs them: twice for every product
        // would double the work at each level of nesting.
        let factor_prec = factor_precision(&args, prec);
        let mut known = Vec::with_capacity(args.len());
        for arg in &args {
            let value = self.evalf_(arg, factor_prec, o)?;
            known.push(value.clone());
            match value {
                Res::Zoo => special_zoo = true,
                Res::Val(q) => match q.re {
                    None => {
                        if q.im.is_none() {
                            has_zero = true;
                        }
                    }
                    Some(re) => {
                        if re.is_nan() {
                            return Ok(real(Mpf::nan(), prec));
                        }
                        if re.is_inf() || re.is_ninf() {
                            special_inf.push(re.is_inf());
                        }
                    }
                },
            }
        }
        if special_zoo || !special_inf.is_empty() {
            if has_zero {
                return Ok(real(Mpf::nan(), prec));
            }
            // evalf(Mul(*special), prec + 4, {})
            if special_zoo {
                return Ok(Res::Zoo);
            }
            let negative = special_inf.iter().filter(|p| !**p).count() % 2 == 1;
            return Ok(real(
                if negative { Mpf::ninf() } else { Mpf::inf() },
                prec + 4,
            ));
        }
        if has_zero {
            return Ok(zero());
        }
        let maxprec = o.maxprec();
        let mut extra = 0;
        loop {
            let (r, several_complex) = self.evalf_factors(args.clone(), known, prec + extra, o)?;
            let Res::Val(mut q) = r else { return Ok(r) };
            // One part of a product of complex numbers can cancel, or be
            // small beside the other one.
            let missing = |part: &Option<Mpf>, acc: i64| match part {
                Some(part) if !part.is_zero() => prec - acc,
                _ => 0,
            };
            let missing = missing(&q.re, q.re_acc).max(missing(&q.im, q.im_acc));
            q.re_acc = q.re_acc.min(prec);
            q.im_acc = q.im_acc.min(prec);
            if !several_complex
                || missing <= OUTPUT_GUARD_BITS
                || extra > maxprec
                || evalf_ceiling::past_precision_ceiling(prec + 2 * extra + missing)
            {
                return Ok(Res::Val(q));
            }
            extra = (2 * extra).max(extra + missing + 10);
            known = vec![];
        }
    }

    /// The product of `args`, none of which is zero or infinite, and whether
    /// more than one of them is complex. `known` has their values at the
    /// `factor_precision`, or nothing.
    fn evalf_factors(
        self,
        mut args: Vec<Expr>,
        known: Vec<Res>,
        prec: i64,
        o: &mut Opts,
    ) -> Result<(Res, bool), Fail> {
        let working_prec = factor_precision(&args, prec);
        let mut acc = working_prec;
        let (mut man, mut exp, mut bc) = (Int::from(1), bela_mp::exponent::Exponent::ZERO, 1i64);
        let last = args.len();
        let mut direction = 0i64;
        args.push(self.one());
        let mut complex_factors: Vec<(usize, Quad)> = Vec::new();
        for i in 0..args.len() {
            let arg = args[i].clone();
            if i != last && self.pure_complex(&arg).is_some() {
                let prod = self.mul_(vec![args[last].clone(), arg]);
                args[last] = self.expand_(&prod);
                continue;
            } else if i == last && arg.is_one() {
                continue;
            }
            let value = match known.get(i) {
                Some(value) => value.clone(),
                None => self.evalf_(&arg, working_prec, o)?,
            };
            let Res::Val(q) = value else {
                return Err(Fail::NotImpl);
            };
            let (m, w_acc) = match (&q.re, &q.im) {
                (Some(_), Some(_)) => {
                    complex_factors.push((i, q));
                    continue;
                }
                (Some(re), None) => (re.clone(), q.re_acc),
                (None, Some(im)) => {
                    direction += 1;
                    (im.clone(), q.im_acc)
                }
                (None, None) => return Ok((zero(), false)),
            };
            direction += 2 * i64::from(m.sign);
            man *= &m.man;
            exp += m.exp.clone();
            bc += m.bc;
            while bc > 3 * working_prec {
                man >>= working_prec as usize;
                exp += working_prec;
                bc -= working_prec;
            }
            acc = acc.min(w_acc);
        }
        // `z*conjugate(z)` is real: its imaginary part would be noise.
        let mut single: Vec<Quad> = Vec::new();
        while let Some((i, q)) = complex_factors.pop() {
            let conjugate = (!complex_factors.is_empty()).then(|| self.conjugate_(&args[i]));
            let Some(j) = complex_factors
                .iter()
                .position(|(j, _)| Some(&args[*j]) == conjugate.as_ref())
            else {
                single.push(q);
                continue;
            };
            complex_factors.remove(j);
            let (Some(re), Some(im)) = (&q.re, &q.im) else {
                unreachable!("complex");
            };
            let m = mp::mpf_add(
                &mp::mpf_mul(re, re, 0, FAST),
                &mp::mpf_mul(im, im, 0, FAST),
                working_prec,
                FAST,
            );
            acc = acc.min(complex_accuracy(&Res::Val(q.clone())) - 1);
            man *= &m.man;
            exp += m.exp.clone();
        }
        let complex_factors = single;
        let sign = ((direction & 2) >> 1) as u8;
        if complex_factors.is_empty() {
            let bcm = bitcount(&man);
            let v = mp::normalize(sign, man, exp, bcm, prec, RND);
            let v = if direction & 1 == 1 {
                imag(v, acc.min(prec))
            } else {
                real(v, acc.min(prec))
            };
            return Ok((v, false));
        }
        let bcm = bitcount(&man);
        let (mut re, mut im) = (Mpf::new(sign, man, exp, bcm), Mpf::zero());
        let (mut re_acc, mut im_acc) = (acc, acc);
        for w in &complex_factors {
            let (wre, wim) = (
                w.re.as_ref().expect("complex"),
                w.im.as_ref().expect("complex"),
            );
            let p = working_prec;
            let a = mp::mpf_mul(&re, wre, p, FAST);
            let b = mp::mpf_mul(&mp::mpf_neg(&im, 0, FAST), wim, p, FAST);
            let c = mp::mpf_mul(&re, wim, p, FAST);
            let d = mp::mpf_mul(&im, wre, p, FAST);
            // Each part has the larger of the errors of its two terms.
            let part = |x: &Mpf, x_acc: i64, y: &Mpf, y_acc: i64| {
                let sum = mp::mpf_add(x, y, p, FAST);
                let error = |t: &Mpf, acc: i64| (!t.is_zero()).then(|| fastlog(Some(t)) - acc);
                match error(x, x_acc).max(error(y, y_acc)) {
                    // The size of the error, as for a sum.
                    Some(error) if sum.is_zero() => (mp::mpf_shift(&Mpf::one(), error), -1),
                    Some(error) => {
                        let accuracy = accuracy_bound(&(fastlog(Some(&sum)) - error));
                        (sum, accuracy)
                    }
                    None => (sum, prec),
                }
            };
            let (nre, nre_acc) = part(&a, re_acc.min(w.re_acc), &b, im_acc.min(w.im_acc));
            let (nim, nim_acc) = part(&c, re_acc.min(w.im_acc), &d, im_acc.min(w.re_acc));
            (re, im, re_acc, im_acc) = (nre, nim, nre_acc, nim_acc);
        }
        if direction & 1 == 1 {
            (re, im, re_acc, im_acc) = (mp::mpf_neg(&im, 0, FAST), re, im_acc, re_acc);
        }
        let value = val(Some(re), Some(im), re_acc.min(prec), im_acc.min(prec));
        Ok((value, complex_factors.len() > 1))
    }

    /// A divisor compatible with zero may be smaller by any factor. Its
    /// reciprocal has no bounded size: do not pass a spurious small number
    /// to a sum or turn an accuracy sentinel into a precision request.
    fn evalf_divisor(self, divisor: &Expr, prec: i64, o: &mut Opts) -> R {
        let strict = std::mem::replace(&mut o.strict, false);
        let maxprec = o.maxprec;
        let known = self.evalf_(divisor, prec, o).and_then(|known| {
            if complex_accuracy(&known) < 1 && o.maxprec() < o.allowed {
                o.maxprec = Some(o.allowed);
                self.evalf_(divisor, prec, o)
            } else {
                Ok(known)
            }
        });
        (o.strict, o.maxprec) = (strict, maxprec);
        match known? {
            known if complex_accuracy(&known) < 1 => Err(Fail::MagnitudeUnknown),
            known => Ok(known),
        }
    }

    pub(super) fn evalf_pow(self, base: &Expr, exp: &Expr, prec: i64, o: &mut Opts) -> R {
        let target_prec = prec;
        let mut prec = prec;
        if let Some(Number::Integer(p)) = exp.as_number() {
            if p.is_zero() {
                return Ok(real(Mpf::one(), prec));
            }
            let pb = p.to_big();
            let loss = log2_floor(&pb);
            prec += loss;
            let carried = |acc: i64| carried_accuracy(acc, &loss.into(), target_prec);
            let known = if p.is_negative() {
                self.evalf_divisor(base, prec + 5, o)?
            } else {
                self.evalf_(base, prec + 5, o)?
            };
            let Res::Val(q) = known else {
                return Ok(if p.is_negative() { zero() } else { Res::Zoo });
            };
            if [&q.re, &q.im].into_iter().flatten().any(Mpf::is_nan) {
                // mpmath divides by zero for powers below -1.
                return Ok(real(Mpf::nan(), target_prec));
            }
            let pow = |m: &Mpf| mp::mpf_pow_int(m, &pb, target_prec, FAST).map_err(numeric_failure);
            match (&q.re, &q.im) {
                (Some(re), None) => return Ok(real(pow(re)?, carried(q.re_acc))),
                (None, Some(im)) => {
                    let z = pow(im)?;
                    let acc = carried(q.im_acc);
                    let case = pb.mod_floor_4();
                    return Ok(match case {
                        0 => real(z, acc),
                        1 => imag(z, acc),
                        2 => real(mp::mpf_neg(&z, 0, FAST), acc),
                        _ => imag(mp::mpf_neg(&z, 0, FAST), acc),
                    });
                }
                (None, None) => {
                    return Ok(if p.is_negative() { Res::Zoo } else { zero() });
                }
                (Some(re), Some(im)) => {
                    let z = mc::mpc_pow_int(&(re.clone(), im.clone()), &pb, prec, FAST)
                        .map_err(numeric_failure)?;
                    return finalize_complex(z.0, z.1, carried(complex_accuracy(&Res::Val(q))));
                }
            }
        }
        let reciprocal = exp.as_number().is_some_and(Number::is_negative);
        let evaluate_base = |prec, o: &mut Opts| {
            if reciprocal {
                self.evalf_divisor(base, prec, o)
            } else {
                self.evalf_(base, prec, o)
            }
        };
        let result = evaluate_base(prec + 5, o)?;
        let Res::Val(bq) = result else {
            if let Some(n) = exp.as_number().filter(|n| n.is_exact()) {
                return Ok(if n.is_negative() { zero() } else { Res::Zoo });
            }
            return Err(Fail::NotImpl);
        };
        // Pure square root
        if is_half(exp) {
            if let Some(xim) = &bq.im {
                if bq.im_acc < 1
                    && bq.re_acc >= 1
                    && self.has_zero_imaginary_part(base)
                    && let Some(xre) = &bq.re
                {
                    // On the cut, or on the positive axis.
                    let accuracy = carried_accuracy(bq.re_acc, &0.into(), prec);
                    let root = mp::mpf_sqrt(&mp::mpf_abs(xre, 0, FAST), prec, FAST)
                        .map_err(numeric_failure)?;
                    return Ok(if xre.sign == 1 {
                        imag(root, accuracy)
                    } else {
                        real(root, accuracy)
                    });
                }
                if bq.im_acc < 1
                    && bq.re_acc >= 8
                    && complex_component_gap(&bq) >= 6
                    && let Some(re) = self.real_reciprocal_radicand(base, prec, o)
                {
                    // The imaginary input was exactly zero, so use the
                    // principal value on the cut, not a rounded approach
                    // from either side.
                    let magnitude = mp::mpf_sqrt(&mp::mpf_abs(&re, 0, FAST), prec, FAST)
                        .map_err(numeric_failure)?;
                    return Ok(if re.sign == 1 {
                        imag(magnitude, prec)
                    } else {
                        real(magnitude, prec)
                    });
                }
                let z = (bq.re.clone().unwrap_or_else(Mpf::zero), xim.clone());
                let (re, im) = mc::mpc_sqrt(&z, prec, FAST).map_err(numeric_failure)?;
                // mpc_sqrt computes the small component by division, not
                // by subtracting nearly equal magnitudes.
                if complex_component_gap(&bq) >= 6
                    && fastlog(bq.re.as_ref()) > fastlog(bq.im.as_ref())
                {
                    // The larger part of the root comes from the real part,
                    // and the smaller one is proportional to the imaginary.
                    let small = prec.min(bq.im_acc).min(bq.re_acc);
                    let large = prec.min(bq.re_acc);
                    let negative = bq.re.as_ref().is_some_and(|x| x.sign == 1);
                    let (re_acc, im_acc) = if negative {
                        (small, if bq.im_acc < 1 { -1 } else { large })
                    } else {
                        (large, small)
                    };
                    return Ok(val(Some(re), Some(im), re_acc, im_acc));
                }
                let known = complex_accuracy(&Res::Val(bq));
                return finalize_complex(re, im, carried_accuracy(known, &0.into(), prec));
            }
            let Some(xre) = &bq.re else { return Ok(zero()) };
            if mp::mpf_lt(xre, &Mpf::zero()) {
                let s = mp::mpf_sqrt(&mp::mpf_neg(xre, 0, FAST), prec, FAST)
                    .map_err(numeric_failure)?;
                return Ok(imag(s, carried_accuracy(bq.re_acc, &0.into(), prec)));
            }
            let s = mp::mpf_sqrt(xre, prec, FAST).map_err(numeric_failure)?;
            return Ok(real(s, carried_accuracy(bq.re_acc, &0.into(), prec)));
        }
        prec += 10;
        let Res::Val(mut y) = self.evalf_(exp, prec, o)? else {
            return Ok(real(Mpf::nan(), prec));
        };
        if y.re.is_none() && y.im.is_none() {
            return Ok(real(Mpf::one(), prec));
        }
        let ysize = fastlog(y.re.as_ref());
        // The imaginary part is an angle, which is reduced.
        let both = ysize.clone().max(fastlog(y.im.as_ref()));
        if both > 5 {
            let needed = prec + &both;
            let most = if o.integrand {
                512
            } else {
                MAX_POWER_REDUCTION
            };
            if ysize > most
                && let Some(bound) = self.vanishing_power(base, &y, o)?
            {
                return Ok(bound);
            }
            if o.integrand && ysize > MAX_INTEGRAND_EXPONENT
                || both > super::mpmath::MAX_REDUCTION_BITS
            {
                return Err(Fail::NotImpl);
            }
            prec = evalf_workprec(&needed)?;
            let Res::Val(y2) = self.evalf_(exp, prec, o)? else {
                return Err(Fail::NotImpl);
            };
            y = y2;
        }
        let z0 = Mpf::zero;
        if matches!(base.node(), Node::Special(Special::E)) {
            if let Some(yim) = &y.im {
                let z = (y.re.clone().unwrap_or_else(z0), yim.clone());
                let (re, im) = mc::mpc_exp(&z, prec, FAST);
                // The generic finish assumes a common absolute error in
                // both components. That needlessly loses bits when sin(b)
                // is small simply because b is small. For |b| < 1/2, both
                // sin(b) and cos(b) have relative condition number <= 1.
                // Keep the ordinary component accounting when the gap fits
                // in the output guard bits or the angle may have cancellation.
                if fastlog(Some(yim)) <= -1
                    && !is_inf_nan(&re)
                    && !is_inf_nan(&im)
                    && re != Mpf::zero()
                    && im != Mpf::zero()
                    && fastlog(Some(&re)) - fastlog(Some(&im)) > OUTPUT_GUARD_BITS
                {
                    // exp(a) has relative error governed by *absolute*
                    // error in a. A missing real part is exact zero, not
                    // an estimate with the Quad placeholder accuracy 0.
                    let magnitude_acc =
                        y.re.as_ref()
                            .map_or(prec, |re| accuracy_bound(&(y.re_acc - fastlog(Some(re)))));
                    // cos(b) moves by b times the error of b, so a b without an
                    // accurate bit (a zero not told from rounding) still
                    // leaves the real part known.
                    let cosine_acc = accuracy_bound(&(fastlog(Some(yim)) * -2 + y.im_acc));
                    let magnitude_acc = target_prec.min(magnitude_acc);
                    return Ok(val(
                        Some(re),
                        Some(im),
                        magnitude_acc.min(cosine_acc),
                        magnitude_acc.min(y.im_acc),
                    ));
                }
                let known = exponent_accuracy(&y, &0.into(), target_prec);
                return finalize_complex(re, im, known);
            }
            let yre = y.re.expect("nonzero");
            let acc = carried_accuracy(y.re_acc, &fastlog(Some(&yre)), target_prec);
            return Ok(real(ef::mpf_exp(&yre, target_prec, FAST), acc));
        }
        let negative_real_part = y.re_acc >= 1 && y.re.as_ref().is_some_and(|re| re.sign == 1);
        let value = if !reciprocal && negative_real_part {
            self.evalf_divisor(base, prec + 5, o)?
        } else {
            evaluate_base(prec + 5, o)?
        };
        let Res::Val(mut xq) = value else {
            return Err(Fail::NotImpl);
        };
        if xq.im.is_some() && xq.im_acc < 1 && xq.re_acc >= 1 && self.has_zero_imaginary_part(base)
        {
            xq.im = None;
        }
        if xq.re.is_none() && xq.im.is_none() {
            if y.im.is_some() {
                return Ok(real(Mpf::nan(), prec));
            }
            if y.re.as_ref().is_some_and(|m| m.sign == 1) {
                return Ok(Res::Zoo);
            }
            return Ok(zero());
        }
        let nf = numeric_failure;
        // The cut of a power that isn't a whole one, on an unknown side of it.
        let unknown_side = xq.im.is_some()
            && xq.im_acc < 1
            && xq.re_acc >= 1
            && xq.re.as_ref().is_some_and(|x| x.sign == 1);
        if let Some(yim) = &y.im {
            let z = (
                xq.re.clone().unwrap_or_else(z0),
                xq.im.clone().unwrap_or_else(z0),
            );
            let w = (y.re.clone().unwrap_or_else(z0), yim.clone());
            let (re, im) = mc::mpc_pow(&z, &w, target_prec, FAST).map_err(nf)?;
            let from_exponent = exponent_accuracy(&y, &logarithm_size(&xq), target_prec);
            let size = fastlog(y.re.as_ref()).max(fastlog(Some(yim)));
            let known = carried_accuracy(complex_accuracy(&Res::Val(xq)), &size, target_prec);
            let known = if unknown_side { -1 } else { known };
            return finalize_complex(re, im, known.min(from_exponent));
        }
        let yre = y.re.clone().expect("nonzero");
        if let Some(xim) = &xq.im {
            let z = (xq.re.clone().unwrap_or_else(z0), xim.clone());
            let (re, im) = mc::mpc_pow_mpf(&z, &yre, target_prec, FAST).map_err(nf)?;
            let from_exponent = exponent_accuracy(&y, &logarithm_size(&xq), target_prec);
            let size = fastlog(Some(&yre));
            let known = carried_accuracy(complex_accuracy(&Res::Val(xq)), &size, target_prec);
            let power = finalize_complex(re, im, known.min(from_exponent))?;
            return Ok(match power {
                // The two sides have conjugate values.
                Res::Val(q) if unknown_side => val(q.re, q.im, q.re_acc, -1),
                power => power,
            });
        }
        let xre = xq.re.expect("nonzero");
        if mp::mpf_lt(&xre, &Mpf::zero()) {
            let (re, im) = mc::mpc_pow_mpf(&(xre.clone(), Mpf::zero()), &yre, target_prec, FAST)
                .map_err(nf)?;
            let base = val(Some(xre), None, xq.re_acc, -1);
            let Res::Val(base) = base else {
                return Err(Fail::NotImpl);
            };
            let known = exponent_accuracy(&y, &logarithm_size(&base), target_prec);
            let power = finalize_complex(re, im, known)?;
            return Ok(match power {
                Res::Val(q) if xq.re_acc < 1 => val(q.re, q.im, -1, -1),
                power => power,
            });
        }
        // x**y moves by y times the relative error of x, and by y*log(x)
        // times that of y.
        let size = fastlog(Some(&yre));
        let log_size = bitcount(&fastlog(Some(&xre)).to_big().abs());
        // A small power of a value not told from zero isn't known either.
        let from_base = if xq.re_acc < 1 {
            -1
        } else {
            carried_accuracy(xq.re_acc, &size, target_prec)
        };
        let acc = carried_accuracy(y.re_acc, &(size + log_size), from_base);
        Ok(real(
            ef::mpf_pow(&xre, &yre, target_prec, FAST).map_err(nf)?,
            acc.min(from_base),
        ))
    }
}

/// The accuracy of a power, as far as it depends on that of the exponent `y`:
/// the relative error is the error of `y` times the logarithm of the base,
/// which has about the size `log_size`.
fn exponent_accuracy(y: &Quad, log_size: &bela_mp::exponent::Exponent, prec: i64) -> i64 {
    let size = fastlog(y.re.as_ref()).max(fastlog(y.im.as_ref()));
    let accuracy = match (&y.re, &y.im) {
        (Some(_), None) => y.re_acc,
        (None, Some(_)) => y.im_acc,
        (None, None) => return prec,
        (re, im) => {
            let error = (fastlog(re.as_ref()) - y.re_acc).max(fastlog(im.as_ref()) - y.im_acc);
            accuracy_bound(&(size.clone() - error))
        }
    };
    carried_accuracy(accuracy, &(size + log_size), prec)
}

/// Log2 of the size of the logarithm of a base that isn't 0.
fn logarithm_size(base: &Quad) -> bela_mp::exponent::Exponent {
    let size = fastlog(base.re.as_ref()).max(fastlog(base.im.as_ref()));
    (bitcount(&size.to_big().abs()) + 1).max(2).into()
}

/// The size of an exponent, in bits, past which a vanishing power is bounded
/// instead of computed: its own exponent has 20000 decimal digits.
pub(super) const MAX_POWER_REDUCTION: i64 = 1 << 16;
/// The size of the exponent of a growing power, in bits, past which an
/// integrand isn't evaluated: quadrature would compute it at every node.
pub(super) const MAX_INTEGRAND_EXPONENT: i64 = 1 << 12;
/// No value below this is told from zero: 2 to this power stands, with no
/// accurate bit, for a power too small to compute.
pub(super) const VANISHING_EXPONENT: i64 = -(1 << 62);

impl Evaluator<'_> {
    /// `base**y` for an exponent so large that reducing it takes too much
    /// precision, when the power vanishes (`exp(-exp(10**14))`): an upper
    /// bound of its size that claims no accuracy, like a sum that cancels.
    /// `None` for any other power, among them one too large to represent.
    fn vanishing_power(self, base: &Expr, y: &Quad, o: &mut Opts) -> Result<Option<Res>, Fail> {
        const BITS: i64 = 64;
        let Some(yre) = y.re.as_ref().filter(|m| !is_inf_nan(m) && y.re_acc > 1) else {
            return Ok(None);
        };
        // log|base|, where it is known to a factor of two
        let log = if matches!(base.node(), Node::Special(Special::E)) {
            Mpf::one()
        } else {
            let Res::Val(Quad {
                re: Some(x),
                im: None,
                re_acc,
                ..
            }) = self.evalf_(base, BITS, o)?
            else {
                return Ok(None);
            };
            if y.im.is_some() || is_inf_nan(&x) || x.sign == 1 || re_acc < BITS / 2 {
                return Ok(None);
            }
            match ef::mpf_log(&x, BITS, RND) {
                Ok(log) if !is_inf_nan(&log) && fastlog(Some(&log)) > -BITS / 4 => log,
                _ => return Ok(None),
            }
        };
        let product = mp::mpf_mul(yre, &log, BITS, RND);
        // |base**y| = 2**(product/log(2)) < 2**product for product < 0
        if product.sign == 0 || fastlog(Some(&product)) < 64 {
            return Ok(None);
        }
        let bound = mp::mpf_shift(&Mpf::one(), VANISHING_EXPONENT);
        let im = y.im.as_ref().map(|_| bound.clone());
        Ok(Some(val(Some(bound), im, -1, -1)))
    }
}

/// The precision for each of the factors `args` of a product.
fn factor_precision(args: &[Expr], prec: i64) -> i64 {
    prec + args.len() as i64 + 5
}

fn complex_component_gap(q: &Quad) -> i64 {
    match (&q.re, &q.im) {
        (Some(re), Some(im)) if !is_inf_nan(re) && !is_inf_nan(im) => {
            accuracy_bound(&(fastlog(Some(re)) - fastlog(Some(im)))).abs()
        }
        _ => 0,
    }
}

/// `add_terms(terms, prec, target_prec)`: the sum of `(value, accuracy)`
/// terms. A sum that cancels to zero is SymPy's scaled zero, returned as
/// the power of two of its error with accuracy -1.
fn add_terms(terms: Vec<(Mpf, i64)>, prec: i64, target_prec: i64) -> (Option<Mpf>, i64) {
    let terms: Vec<(Mpf, i64)> = terms
        .into_iter()
        .filter(|(m, _)| *m != Mpf::zero())
        .collect();
    if terms.is_empty() {
        return (None, 0);
    }
    if terms.len() == 1 {
        let (m, a) = terms.into_iter().next().expect("one term");
        return (Some(m), a);
    }
    // NaN or infinities: evalf(Add(*special), prec + 4, {})
    let specials: Vec<&Mpf> = terms
        .iter()
        .map(|(m, _)| m)
        .filter(|m| is_inf_nan(m))
        .collect();
    if !specials.is_empty() {
        let nan = specials.iter().any(|m| m.is_nan())
            || (specials.iter().any(|m| m.is_inf()) && specials.iter().any(|m| m.is_ninf()));
        let v = if nan {
            Mpf::nan()
        } else if specials[0].is_inf() {
            Mpf::inf()
        } else {
            Mpf::ninf()
        };
        return (Some(v), prec + 4);
    }
    let working_prec = 2 * prec;
    let (mut sum_man, mut sum_exp) = (Int::zero(), bela_mp::exponent::Exponent::ZERO);
    let mut absolute_err = Vec::with_capacity(terms.len());
    for (x, accuracy) in &terms {
        let man = if x.sign == 1 {
            -x.man.clone()
        } else {
            x.man.clone()
        };
        let (exp, bc) = (x.exp.clone(), x.bc);
        absolute_err.push(bc + &exp - *accuracy);
        let delta = &exp - &sum_exp;
        if exp >= sum_exp {
            if delta > working_prec
                && (sum_man.is_zero() || &delta - bitcount(&sum_man.abs()) > working_prec)
            {
                sum_man = man;
                sum_exp = exp;
            } else {
                sum_man += bela_mp::int::shl(&man, delta);
            }
        } else {
            let delta = -delta;
            if &delta - bc > working_prec {
                if sum_man.is_zero() {
                    sum_man = man;
                    sum_exp = exp;
                }
            } else {
                sum_man = bela_mp::int::shl(&sum_man, delta) + man;
                sum_exp = exp;
            }
        }
    }
    let absolute_error = absolute_err.iter().max().expect("terms").clone();
    if sum_man.is_zero() {
        // scaled_zero(absolute_error), unscaled
        return (Some(mp::mpf_shift(&Mpf::one(), absolute_error)), -1);
    }
    let sum_sign = u8::from(sum_man.is_negative());
    let sum_man = sum_man.abs();
    let sum_bc = bitcount(&sum_man);
    let sum_accuracy = &sum_exp + sum_bc - absolute_error;
    (
        Some(mp::normalize(
            sum_sign,
            sum_man,
            sum_exp,
            sum_bc,
            target_prec,
            RND,
        )),
        accuracy_bound(&sum_accuracy),
    )
}
