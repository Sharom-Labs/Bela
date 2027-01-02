use super::*;

impl Evaluator<'_> {
    // -- complex parts ------------------------------------------------------

    pub(super) fn get_abs(self, expr: &Expr, prec: i64, o: &mut Opts) -> R {
        let r = self.evalf_(expr, prec + 2, o)?;
        let Res::Val(mut q) = r else {
            return Ok(real(Mpf::inf(), prec));
        };
        if q.re.is_none() {
            std::mem::swap(&mut q.re, &mut q.im);
            std::mem::swap(&mut q.re_acc, &mut q.im_acc);
        }
        if let Some(im) = &q.im {
            if let Some(re) = &q.re
                && !is_inf_nan(re)
                && !is_inf_nan(im)
                && complex_accuracy(&Res::Val(q.clone())) >= prec
                && let Ok(modulus) = mc::mpc_abs(&(re.clone(), im.clone()), prec, RND)
            {
                return Ok(real(modulus, prec));
            }
            if is_number(expr) {
                // SymPy passes the binary precision as the digit count here.
                let n = self.evalf(expr, prec + 2, &EvalfOptions::default())?;
                let accuracy = self.accuracy_of_number(&n);
                let a = self.func_(Func::Abs, vec![n]);
                let Res::Val(r) = self.evalf_(&a, prec + 2, o)? else {
                    return Err(Fail::NotImpl);
                };
                return Ok(val(r.re, None, r.re_acc.min(accuracy), 0));
            }
            if o.subs.is_some() {
                let re = q.re.clone().expect("swapped");
                let a = mc::mpc_abs(&(re, im.clone()), prec, FAST).map_err(|_| Fail::NotImpl)?;
                return Ok(real(a, q.re_acc));
            }
            return Err(Fail::NotImpl);
        }
        match q.re {
            Some(re) => Ok(real(mp::mpf_abs(&re, 0, FAST), q.re_acc)),
            None => Ok(zero()),
        }
    }

    /// The accuracy of a complex number from the precision of its parts, which
    /// is one bit when they may be anything.
    fn accuracy_of_number(self, n: &Expr) -> i64 {
        let Some((re, im)) = self.numeric_real_imag(n) else {
            return INF;
        };
        let part = |e: &Expr| match e.as_number() {
            Some(Number::Float(f)) => {
                let accuracy = if f.prec() <= 1 { -1 } else { f.prec() };
                (Some(f.mpf().clone()), accuracy)
            }
            _ => (None, 0),
        };
        let ((re, re_acc), (im, im_acc)) = (part(&re), part(&im));
        complex_accuracy(&val(re, im, re_acc, im_acc))
    }

    pub(super) fn get_complex_part(self, expr: &Expr, no: usize, prec: i64, o: &mut Opts) -> R {
        // Where no digit can be known, as for a value beside a cut whose side
        // stays open, a higher precision doesn't make the value more accurate.
        const PRECISION_WITHOUT_GAIN: i64 = 1 << 13;
        let mut workprec = prec;
        let mut i = 0u32;
        let mut best = i64::MIN;
        loop {
            let Res::Val(q) = self.evalf_(expr, workprec, o)? else {
                return Ok(real(Mpf::nan(), prec));
            };
            let (value, accuracy) = if no == 0 {
                (q.re, q.re_acc)
            } else {
                (q.im, q.im_acc)
            };
            match value {
                None => return Ok(val(None, None, accuracy, 0)),
                Some(v) if accuracy >= prec || -v.exp.clone() > prec || workprec > 1 << 20 => {
                    return Ok(real(v, accuracy));
                }
                Some(_)
                    if accuracy < 1 && accuracy <= best && workprec > PRECISION_WITHOUT_GAIN =>
                {
                    return Err(Fail::MagnitudeUnknown);
                }
                Some(v) if accuracy <= best && workprec > PRECISION_WITHOUT_GAIN => {
                    return Ok(real(v, accuracy));
                }
                _ => {}
            }
            best = best.max(accuracy);
            workprec += 30i64.max(1i64 << i.min(40));
            i += 1;
        }
    }
}
