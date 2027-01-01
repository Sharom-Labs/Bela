use super::*;

impl Context {
    /// `fdiff` of each built-in function.
    pub(super) fn builtin_fdiff(&self, e: &Expr, f: Func, a: &[Expr], i: usize) -> Expr {
        let x = &a[0];
        let one = self.one();
        let sq = |v: &Expr| self.pow_(v, &self.int(2));
        let sqrt = |v: &Expr| self.pow_(v, &self.half());
        let inv = |v: &Expr| self.div_(&one, v);
        let one_minus_sq = || self.sub_(&one, &sq(x));
        let one_plus_sq = || self.add_(vec![one.clone(), sq(x)]);
        match f {
            Func::Exp => e.clone(),
            Func::Log => inv(x),
            Func::Sin => self.func_(Func::Cos, vec![x.clone()]),
            Func::Cos => self.neg_(&self.func_(Func::Sin, vec![x.clone()])),
            Func::Tan => self.add_(vec![one.clone(), sq(e)]),
            Func::Cot => self.sub_(&self.int(-1), &sq(e)),
            Func::Asin => inv(&sqrt(&one_minus_sq())),
            Func::Acos => self.div_(&self.int(-1), &sqrt(&one_minus_sq())),
            Func::Atan => inv(&one_plus_sq()),
            Func::Acot => self.div_(&self.int(-1), &one_plus_sq()),
            Func::Atan2 => {
                let (y, x) = (&a[0], &a[1]);
                let r = self.add_(vec![sq(x), sq(y)]);
                if i == 0 {
                    self.div_(x, &r)
                } else {
                    self.div_(&self.neg_(y), &r)
                }
            }
            Func::Sinh => self.func_(Func::Cosh, vec![x.clone()]),
            Func::Cosh => self.func_(Func::Sinh, vec![x.clone()]),
            Func::Tanh => self.sub_(&one, &sq(&self.func_(Func::Tanh, vec![x.clone()]))),
            Func::Coth => {
                let s = sq(&self.func_(Func::Sinh, vec![x.clone()]));
                self.div_(&self.int(-1), &s)
            }
            Func::Asinh => inv(&sqrt(&self.add_(vec![sq(x), one.clone()]))),
            Func::Acosh => {
                let m = sqrt(&self.sub_(x, &one));
                let p = sqrt(&self.add_(vec![x.clone(), one.clone()]));
                inv(&self.mul_(vec![m, p]))
            }
            Func::Atanh | Func::Acoth => inv(&one_minus_sq()),
            Func::Sec => self.mul_(vec![
                self.func_(Func::Tan, vec![x.clone()]),
                self.func_(Func::Sec, vec![x.clone()]),
            ]),
            Func::Csc => self.mul_(vec![
                self.neg_(&self.func_(Func::Cot, vec![x.clone()])),
                self.func_(Func::Csc, vec![x.clone()]),
            ]),
            Func::Sech => self.neg_(&self.mul_(vec![
                self.func_(Func::Tanh, vec![x.clone()]),
                self.func_(Func::Sech, vec![x.clone()]),
            ])),
            Func::Csch => self.mul_(vec![
                self.neg_(&self.func_(Func::Coth, vec![x.clone()])),
                self.func_(Func::Csch, vec![x.clone()]),
            ]),
            Func::Asec | Func::Acsc => {
                // (-)1/(x**2*sqrt(1 - 1/x**2))
                let r = sqrt(&self.sub_(&one, &inv(&sq(x))));
                let d = self.mul_(vec![sq(x), r]);
                let n = if f == Func::Asec {
                    one.clone()
                } else {
                    self.int(-1)
                };
                self.div_(&n, &d)
            }
            Func::Asech => {
                // Principal branches: combining the roots loses the sign
                // for z < -1 (SymPy #30454).
                let numerator = self.neg_(&sqrt(&inv(&self.add_(vec![x.clone(), one.clone()]))));
                let denominator = self.mul_(vec![x.clone(), sqrt(&self.sub_(&one, x))]);
                self.div_(&numerator, &denominator)
            }
            Func::Acsch => {
                // -1/(z**2*sqrt(1 + 1/z**2))
                let r = sqrt(&self.add_(vec![one.clone(), inv(&sq(x))]));
                let d = self.mul_(vec![sq(x), r]);
                self.div_(&self.int(-1), &d)
            }
            Func::Abs => self.func_(Func::Sign, vec![x.clone()]),
            Func::Heaviside
            | Func::Factorial
            | Func::Gamma
            | Func::LogGamma
            | Func::Binomial
            | Func::Polygamma
            | Func::Zeta
            | Func::Beta
            | Func::Catalan
            | Func::Harmonic => unreachable!("F1 fdiff dispatch"),
            Func::Factorial2 | Func::RisingFactorial | Func::FallingFactorial => {
                unreachable!("default fdiff")
            }
            Func::Jacobi
            | Func::Gegenbauer
            | Func::ChebyshevT
            | Func::ChebyshevU
            | Func::ChebyshevTRoot
            | Func::ChebyshevURoot
            | Func::Legendre
            | Func::AssocLegendre
            | Func::Hermite
            | Func::HermiteProb
            | Func::Laguerre
            | Func::AssocLaguerre => unreachable!("orthopoly_fdiff"),
            Func::Fibonacci
            | Func::Lucas
            | Func::Tribonacci
            | Func::Bernoulli
            | Func::Bell
            | Func::Euler
            | Func::Genocchi
            | Func::Andre
            | Func::Partition
            | Func::Motzkin
            | Func::Totient
            | Func::ReducedTotient
            | Func::Mobius
            | Func::Primenu
            | Func::Primeomega
            | Func::Primepi
            | Func::DivisorSigma
            | Func::UdivisorSigma
            | Func::LegendreSymbol
            | Func::JacobiSymbol
            | Func::KroneckerSymbol
            | Func::KroneckerDelta => unreachable!("default fdiff"),
            Func::Min | Func::Max => self.minmax_fdiff(f, a, i),
            Func::Piecewise => unreachable!("Piecewise has its own _eval_derivative"),
            Func::DiracDelta => unreachable!("F1 fdiff dispatch"),
            // re, im, sign, arg and conjugate have their own
            // _eval_derivative and never reach fdiff.
            Func::Re | Func::Im | Func::Sign | Func::Arg | Func::Conjugate => {
                unreachable!("{} has its own _eval_derivative", f.name())
            }
            Func::Floor
            | Func::Ceiling
            | Func::Frac
            | Func::Mod
            | Func::Adjoint
            | Func::Transpose => {
                unreachable!("{} has no fdiff", f.name())
            }
            _ => unreachable!("special_fdiff"),
        }
    }

    /// `_eval_derivative` of the built-in functions.
    pub(super) fn eval_derivative_func(
        &self,
        e: &Expr,
        f: Func,
        a: &[Expr],
        s: &Expr,
    ) -> Result<Option<Expr>> {
        if matches!(f, Func::Hyper | Func::Meijerg) {
            return self.special_fn_param_derivative(e, f, a, s);
        }
        if f.is_transform()
            && a[1] == *s
            && let Node::Symbol(bound) = s.node()
        {
            // Rename only bound occurrences. The same symbol may also
            // occur freely in the target; generic argument-wise chain
            // rules must not differentiate the bound integrand/variable.
            let dummy = self.dummy(Some(bound.name()), bound.given(), None)?;
            let mut args = a.to_vec();
            args[0] = self.subs_(&args[0], s, &dummy)?;
            args[1] = dummy;
            return self.diff1(&self.func_(f, args), s).map(Some);
        }
        let x = &a[0];
        let dx = || self.diff1(x, s);
        let fx = facts(x);
        let fs = facts(s);
        let i = self.imaginary_unit();
        Ok(match f {
            // `Piecewise((diff(e, x), c) for e, c in self.args)`
            Func::Piecewise => {
                let mut pairs = vec![];
                for p in a {
                    let (pe, pc) = super::super::piecewise::pair(p).expect("pairs");
                    pairs.push((self.diff1(pe, s)?, pc.clone()));
                }
                self.derivative_at_lone_point(a, &mut pairs, s)?;
                Some(self.piecewise(pairs, true))
            }
            Func::Abs => {
                if fx.extended_real() == Some(true) || fx.imaginary() == Some(true) {
                    let c = self.func_(Func::Conjugate, vec![x.clone()]);
                    Some(self.mul_(vec![dx()?, self.func_(Func::Sign, vec![c])]))
                } else {
                    let (re, im) = (self.re_(x), self.im_(x));
                    let n = self.add_(vec![
                        self.mul_(vec![re.clone(), self.diff1(&re, s)?]),
                        self.mul_(vec![im.clone(), self.diff1(&im, s)?]),
                    ]);
                    let rv = self.div_(&n, &self.func_(Func::Abs, vec![x.clone()]));
                    Some(self.rewrite(&rv, crate::rewrite::Target::Sign)?)
                }
            }
            Func::Re | Func::Im => {
                let (same, other) = if f == Func::Re {
                    (Func::Re, Func::Im)
                } else {
                    (Func::Im, Func::Re)
                };
                if fs.extended_real() == Some(true) || fx.extended_real() == Some(true) {
                    Some(self.func_(same, vec![dx()?]))
                } else if fs.imaginary() == Some(true) || fx.imaginary() == Some(true) {
                    let r = self.func_(other, vec![dx()?]);
                    Some(self.mul_(vec![self.neg_(&i), r]))
                } else {
                    None
                }
            }
            Func::Sign => {
                // 2*Derivative(arg, x)*DiracDelta(arg) (or of -I*arg)
                if fx.extended_real() == Some(true) {
                    let dd = self.func_(Func::DiracDelta, vec![x.clone()]);
                    Some(self.mul_(vec![self.mul_(vec![self.int(2), dx()?]), dd]))
                } else if fx.imaginary() == Some(true) {
                    let a = self.mul_(vec![self.neg_(&i), x.clone()]);
                    let dd = self.func_(Func::DiracDelta, vec![a]);
                    Some(self.mul_(vec![self.mul_(vec![self.int(2), dx()?]), dd]))
                } else {
                    None
                }
            }
            Func::Arg => {
                let (re, im) = self.as_real_imag_full(x, true);
                let n = self.sub_(
                    &self.mul_(vec![re.clone(), self.diff1(&im, s)?]),
                    &self.mul_(vec![im.clone(), self.diff1(&re, s)?]),
                );
                let d = self.add_(vec![
                    self.pow_(&re, &self.int(2)),
                    self.pow_(&im, &self.int(2)),
                ]);
                Some(self.div_(&n, &d))
            }
            Func::Conjugate => {
                if fs.real() == Some(true) {
                    Some(self.func_(Func::Conjugate, vec![dx()?]))
                } else if fs.imaginary() == Some(true) {
                    Some(self.neg_(&self.func_(Func::Conjugate, vec![dx()?])))
                } else {
                    None
                }
            }
            _ => Some(self.function_eval_derivative(e, s)?),
        })
    }

    /// Corrects the derivative at the point of `Piecewise((v, Eq(x, c)), (w, True))`
    /// and of `Piecewise((w, Ne(x, c)), (v, True))`, where `derivatives` has those
    /// of the branches. A value at one point has no derivative of its own: where the
    /// function is continuous and `w` is smooth, the derivative there is that of `w`.
    fn derivative_at_lone_point(
        &self,
        branches: &[Expr],
        derivatives: &mut [(Expr, Expr)],
        x: &Expr,
    ) -> Result<()> {
        let [first, second] = branches else {
            return Ok(());
        };
        let split = |p: &Expr| {
            super::super::piecewise::pair(p)
                .map(|(value, condition)| (value.clone(), condition.clone()))
        };
        let (Some((e1, c1)), Some((e2, c2))) = (split(first), split(second)) else {
            return Ok(());
        };
        if c2 != self.boolean(true) {
            return Ok(());
        }
        let (point, value, around, sides) = match c1.node() {
            Node::Compound(Compound::Equality, sides) => (0, &e1, &e2, sides),
            Node::Compound(Compound::Unequality, sides) => (1, &e2, &e1, sides),
            _ => return Ok(()),
        };
        let center = match (&sides[0], &sides[1]) {
            (a, c) if a == x && !self.has_free_expr(c, x) => c,
            (c, a) if a == x && !self.has_free_expr(c, x) => c,
            _ => return Ok(()),
        };
        // Sums, products, and powers with a positive whole exponent, also of
        // functions without singular points.
        let smooth = post_order(std::slice::from_ref(around))
            .iter()
            .all(|e| match e.node() {
                Node::Number(_) | Node::Symbol(_) | Node::Add(_) | Node::Mul(_) => true,
                Node::Pow([_, n]) => {
                    facts(n).integer() == Some(true) && facts(n).positive() == Some(true)
                }
                Node::Func(Func::Exp | Func::Sin | Func::Cos | Func::Sinh | Func::Cosh, _) => true,
                _ => !self.has_free_expr(e, x),
            });
        if !smooth || self.subs_(around, x, center)? != self.subs_(value, x, center)? {
            return Ok(());
        }
        let slope = self.subs_(&derivatives[1 - point].0, x, center)?;
        if facts(&slope).finite() == Some(false)
            || self.subs_(&derivatives[point].0, x, center)? == slope
        {
            return Ok(());
        }
        derivatives[point].0 = slope;
        Ok(())
    }
}
