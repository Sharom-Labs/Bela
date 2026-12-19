use super::*;

impl Context {
    /// `exp(a).as_real_imag(deep)`: `exp(re)*cos(im)`, `exp(re)*sin(im)`.
    pub(super) fn exp_real_imag(
        &self,
        a: &Expr,
        deep: bool,
        hints: Option<&Hints>,
    ) -> (Expr, Expr) {
        let (mut re, mut im) = self.as_real_imag_full(a, true);
        if deep {
            re = self.expand_in(&re, hints, true);
            im = self.expand_in(&im, hints, true);
        }
        let er = self.f1(Func::Exp, &re);
        (
            self.mul_(vec![er.clone(), self.f1(Func::Cos, &im)]),
            self.mul_(vec![er, self.f1(Func::Sin, &im)]),
        )
    }

    /// `TrigonometricFunction._as_real_imag`: the parts of the argument.
    pub(super) fn trig_real_imag(
        &self,
        a: &Expr,
        deep: bool,
        hints: Option<&Hints>,
    ) -> (Expr, Expr) {
        if facts(a).extended_real() == Some(true) {
            return (
                if deep {
                    self.expand_in(a, hints, false)
                } else {
                    a.clone()
                },
                self.zero(),
            );
        }
        let src = if deep {
            self.expand_in(a, hints, true)
        } else {
            a.clone()
        };
        self.as_real_imag_full(&src, true)
    }
}
