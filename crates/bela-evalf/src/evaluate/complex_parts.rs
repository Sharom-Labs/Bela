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
            if is_number(expr) {
                // SymPy passes the binary precision as the digit count here.
                let n = self.evalf(expr, prec + 2, &EvalfOptions::default())?;
                let a = self.func_(Func::Abs, vec![n]);
                let Res::Val(r) = self.evalf_(&a, prec + 2, o)? else {
                    return Err(Fail::NotImpl);
                };
                return Ok(val(r.re, None, r.re_acc, 0));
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

    pub(super) fn get_complex_part(self, expr: &Expr, no: usize, prec: i64, o: &mut Opts) -> R {
        let mut workprec = prec;
        let mut i = 0u32;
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
                _ => {}
            }
            workprec += 30i64.max(1i64 << i.min(40));
            i += 1;
        }
    }
}
