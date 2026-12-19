use super::*;

impl Context {
    /// `re.eval` (`real = true`) and `im.eval`.
    pub(crate) fn eval_re_im(&self, arg: &Expr, real: bool) -> Option<Expr> {
        if is_special(arg, Special::NaN) || is_special(arg, Special::ComplexInfinity) {
            return Some(self.nan());
        }
        let f = facts(arg);
        if f.extended_real() == Some(true) {
            return Some(if real { arg.clone() } else { self.zero() });
        }
        let i = self.imaginary_unit();
        let imaginary = if f.imaginary() == Some(true) {
            true
        } else {
            let product = match self.py_mul(&i, arg) {
                Ok(value) => value,
                Err(error) => {
                    super::super::defer_error(error);
                    return None;
                }
            };
            facts(&product).extended_real() == Some(true)
        };
        if imaginary {
            return Some(if real {
                self.zero()
            } else {
                self.mul_(vec![self.neg_(&i), arg.clone()])
            });
        }
        if let Node::Func(Func::Conjugate, a) = arg.node() {
            return Some(if real {
                self.re_(&a[0])
            } else {
                self.neg_(&self.im_(&a[0]))
            });
        }
        let args = self.make_add_args(arg);
        let (mut included, mut reverted, mut excluded) = (Vec::new(), Vec::new(), Vec::new());
        for term in &args {
            if let Some(coeff) = self.as_coefficient(term, Special::ImaginaryUnit) {
                if facts(&coeff).extended_real() != Some(true) {
                    reverted.push(coeff);
                } else if !real {
                    excluded.push(coeff);
                }
            } else if real && !self.has_i(term) && facts(term).extended_real() == Some(true) {
                excluded.push(term.clone());
            } else if real || self.has_i(term) || facts(term).extended_real() != Some(true) {
                match self.as_real_imag(term, true, Some(arg)) {
                    Some((r, im)) => excluded.push(if real { r } else { im }),
                    None => included.push(term.clone()),
                }
            }
        }
        if args.len() == included.len() {
            return None;
        }
        let a = self.add_(included);
        let b = self.add_(reverted);
        let c = self.add_(excluded);
        Some(if real {
            // re(a) - im(b) + c
            let s = self.sub_(&self.re_(&a), &self.im_(&b));
            self.add_(vec![s, c])
        } else {
            // im(a) + re(b) + c
            self.add_(vec![self.im_(&a), self.re_(&b), c])
        })
    }
}
