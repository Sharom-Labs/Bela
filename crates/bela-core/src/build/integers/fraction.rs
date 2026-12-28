use super::*;

impl Context {
    // -- frac -----------------------------------------------------------------

    /// `frac.eval`.
    pub(crate) fn eval_frac(&self, arg: &Expr) -> Option<Expr> {
        let i_unit = self.imaginary_unit();
        let eval = |a: &Expr| -> Expr {
            if is_special(a, Special::Infinity) || is_special(a, Special::NegativeInfinity) {
                return self
                    .accum_new(&self.zero(), &self.one())
                    .expect("valid bounds");
            }
            // For an integer-valued Float, a - floor(a) is exactly zero.
            // Test the compact mpf exponent instead of materializing a floor
            // integer that can have billions of bits (e.g. exp(2e10)).
            if matches!(a.as_number(), Some(Number::Float(f))
                if f.is_integer_valued() && f.mpf().exp.to_i64().is_some())
                || facts(a).integer() == Some(true)
            {
                return self.zero();
            }
            if is_number(a) {
                if is_special(a, Special::NaN) || is_special(a, Special::ComplexInfinity) {
                    return self.nan();
                }
                return self.sub_(a, &self.func_(Func::Floor, vec![a.clone()]));
            }
            self.intern(Node::Func(Func::Frac, Box::new([a.clone()])))
        };
        let (mut real, mut imag) = (self.zero(), self.zero());
        for t in self.make_add_args(arg) {
            // Two checks are needed for complex arguments.
            if facts(&t).imaginary() == Some(true)
                || facts(&self.mul_(vec![i_unit.clone(), t.clone()])).real() == Some(true)
            {
                let i = self.im_(&t);
                if !has_i(&i) {
                    imag = self.add_(vec![imag, i]);
                } else {
                    real = self.add_(vec![real, t]);
                }
            } else {
                real = self.add_(vec![real, t]);
            }
        }
        // What is left of a number may have an imaginary part as well.
        if !imag.is_zero() && is_number(arg) && facts(&real).extended_real() != Some(true) {
            return Some(eval(arg));
        }
        let real = eval(&real);
        let imag = eval(&imag);
        Some(self.add_(vec![real, self.mul_(vec![i_unit, imag])]))
    }
}
