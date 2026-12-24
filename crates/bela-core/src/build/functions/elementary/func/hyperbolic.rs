use super::*;

impl Context {
    /// `ReciprocalHyperbolicFunction.eval` for `sech` and `csch`.
    pub(super) fn eval_recip_hyperbolic(&self, f: Func, arg: &Expr) -> Option<Expr> {
        let odd = f == Func::Csch;
        if self.could_extract_minus_sign(arg) {
            return Some(self.reflect(f, arg, odd));
        }
        let t = self.eval_hyperbolic(if odd { Func::Sinh } else { Func::Cosh }, arg);
        let inverse = if odd { Func::Acsch } else { Func::Asech };
        if let Node::Func(g, a) = arg.node() {
            if *g == inverse {
                return Some(a[0].clone());
            }
        }
        t.and_then(|t| self.py_div(&self.one(), &t).map_err(raise_eval).ok())
    }

    pub(super) fn eval_coth(&self, arg: &Expr) -> Option<Expr> {
        if let Some(c) = Coeff::of(arg).filter(Coeff::is_number_class) {
            return match c {
                Coeff::NaN => Some(self.nan()),
                Coeff::Inf => Some(self.one()),
                Coeff::NegInf => Some(self.int(-1)),
                c if c.is_zero() => Some(self.zoo()),
                c if c.is_negative() => Some(self.reflect(Func::Coth, arg, true)),
                _ => None,
            };
        }
        if is_special(arg, Special::ComplexInfinity) {
            return Some(self.nan());
        }
        if let Some(i) = self.imaginary_coefficient(arg) {
            let i_unit = self.imaginary_unit();
            if self.could_extract_minus_sign(&i) {
                let c = self.func_(Func::Cot, vec![self.neg_(&i)]);
                return self.py_mul(&i_unit, &c).map_err(raise_eval).ok();
            }
            let c = self.func_(Func::Cot, vec![i]);
            return self
                .py_mul(&self.neg_(&i_unit), &c)
                .map_err(raise_eval)
                .ok();
        }
        if self.could_extract_minus_sign(arg) {
            return Some(self.reflect(Func::Coth, arg, true));
        }
        if let Node::Add(_) = arg.node() {
            if let Some((x, m)) = self.peeloff_ipi(arg) {
                let ipi = self.mul_(vec![m, self.pi(), self.imaginary_unit()]);
                let cothm = self.func_(Func::Coth, vec![ipi]);
                if is_special(&cothm, Special::ComplexInfinity) {
                    return Some(self.func_(Func::Coth, vec![x]));
                }
                return Some(self.func_(Func::Tanh, vec![x]));
            }
        }
        if facts(arg).zero() == Some(true) {
            return Some(self.zoo());
        }
        let sq = |x: &Expr| self.pow_(x, &self.int(2));
        let sqrt = |x: Expr| self.pow_(&x, &self.half());
        match arg.node() {
            Node::Func(Func::Asinh, a) => {
                let x = &a[0];
                Some(self.div_(&sqrt(self.add_(vec![self.one(), sq(x)])), x))
            }
            Node::Func(Func::Acosh, a) => {
                let x = &a[0];
                let m = sqrt(self.sub_(x, &self.one()));
                let p = sqrt(self.add_(vec![x.clone(), self.one()]));
                Some(self.div_(x, &self.mul_(vec![m, p])))
            }
            Node::Func(Func::Atanh, a) => Some(self.div_(&self.one(), &a[0])),
            Node::Func(Func::Acoth, a) => Some(a[0].clone()),
            _ => None,
        }
    }

    pub(super) fn eval_hyperbolic(&self, f: Func, arg: &Expr) -> Option<Expr> {
        let odd = f != Func::Cosh;
        if let Some(c) = Coeff::of(arg).filter(Coeff::is_number_class) {
            return match c {
                Coeff::NaN => Some(self.nan()),
                Coeff::Inf => Some(match f {
                    Func::Tanh => self.one(),
                    _ => self.special(Special::Infinity),
                }),
                Coeff::NegInf => Some(match f {
                    Func::Sinh => self.special(Special::NegativeInfinity),
                    Func::Cosh => self.special(Special::Infinity),
                    _ => self.int(-1),
                }),
                c if c.is_zero() => Some(if odd { self.zero() } else { self.one() }),
                c if c.is_negative() => Some(self.reflect(f, arg, odd)),
                _ => None,
            };
        }
        if is_special(arg, Special::ComplexInfinity) {
            return Some(self.nan());
        }
        if let Some(i) = self.imaginary_coefficient(arg) {
            return match f {
                Func::Sinh => {
                    let s = self.func_(Func::Sin, vec![i]);
                    self.py_mul(&self.imaginary_unit(), &s)
                        .map_err(raise_eval)
                        .ok()
                }
                Func::Cosh => Some(self.func_(Func::Cos, vec![i])),
                _ => {
                    // These are Python products, not Mul constructors. In
                    // particular tan(oo)'s bounds have reflected priority.
                    let (factor, angle) = if self.could_extract_minus_sign(&i) {
                        (self.neg_(&self.imaginary_unit()), self.neg_(&i))
                    } else {
                        (self.imaginary_unit(), i)
                    };
                    let t = self.func_(Func::Tan, vec![angle]);
                    self.py_mul(&factor, &t).map_err(raise_eval).ok()
                }
            };
        }
        if self.could_extract_minus_sign(arg) {
            return Some(self.reflect(f, arg, odd));
        }
        if let Node::Add(_) = arg.node() {
            if let Some((x, m)) = self.peeloff_ipi(arg) {
                let ipi = self.mul_(vec![m, self.pi(), self.imaginary_unit()]);
                let fx = |g: Func, a: &Expr| self.func_(g, vec![a.clone()]);
                return match f {
                    Func::Sinh => {
                        let a = self.mul_(vec![fx(Func::Sinh, &ipi), fx(Func::Cosh, &x)]);
                        let b = self.mul_(vec![fx(Func::Cosh, &ipi), fx(Func::Sinh, &x)]);
                        Some(self.add_(vec![a, b]))
                    }
                    Func::Cosh => {
                        let a = self.mul_(vec![fx(Func::Cosh, &ipi), fx(Func::Cosh, &x)]);
                        let b = self.mul_(vec![fx(Func::Sinh, &ipi), fx(Func::Sinh, &x)]);
                        Some(self.add_(vec![a, b]))
                    }
                    _ => {
                        let tanhm = fx(Func::Tanh, &ipi);
                        if is_special(&tanhm, Special::ComplexInfinity) {
                            Some(fx(Func::Coth, &x))
                        } else {
                            Some(fx(Func::Tanh, &x))
                        }
                    }
                };
            }
        }
        if facts(arg).zero() == Some(true) {
            return Some(if odd { self.zero() } else { self.one() });
        }
        let sq = |x: &Expr| self.pow_(x, &self.int(2));
        let sqrt = |x: Expr| self.pow_(&x, &self.half());
        match (f, arg.node()) {
            (Func::Sinh, Node::Func(Func::Asinh, a))
            | (Func::Cosh, Node::Func(Func::Acosh, a))
            | (Func::Tanh, Node::Func(Func::Atanh, a)) => Some(a[0].clone()),
            (Func::Sinh | Func::Tanh, Node::Func(Func::Acosh, a)) => {
                let x = &a[0];
                let m = sqrt(self.sub_(x, &self.one()));
                let p = sqrt(self.add_(vec![x.clone(), self.one()]));
                let prod = self.mul_(vec![m, p]);
                Some(if f == Func::Sinh {
                    prod
                } else {
                    self.div_(&prod, x)
                })
            }
            (Func::Sinh, Node::Func(Func::Atanh, a)) => {
                let x = &a[0];
                Some(self.div_(x, &sqrt(self.sub_(&self.one(), &sq(x)))))
            }
            (Func::Cosh, Node::Func(Func::Asinh, a)) => {
                Some(sqrt(self.add_(vec![self.one(), sq(&a[0])])))
            }
            (Func::Cosh, Node::Func(Func::Atanh, a)) => {
                Some(self.div_(&self.one(), &sqrt(self.sub_(&self.one(), &sq(&a[0])))))
            }
            (Func::Sinh | Func::Cosh, Node::Func(Func::Acoth, a)) => {
                // `sqrt(x - 1)*sqrt(x + 1)` has the other sign on (-1, 0).
                let x = &a[0];
                let square = self.pow_(x, &self.int(-2));
                let cosh = self.div_(&self.one(), &sqrt(self.sub_(&self.one(), &square)));
                Some(if f == Func::Sinh {
                    self.div_(&cosh, x)
                } else {
                    cosh
                })
            }
            (Func::Tanh, Node::Func(Func::Acoth, a)) => Some(self.div_(&self.one(), &a[0])),
            (Func::Tanh, Node::Func(Func::Asinh, a)) => {
                let x = &a[0];
                Some(self.div_(x, &sqrt(self.add_(vec![self.one(), sq(x)]))))
            }
            _ => None,
        }
    }

    /// `_peeloff_ipi(arg)`: split off a multiple of `pi*I/2` from a sum.
    fn peeloff_ipi(&self, arg: &Expr) -> Option<(Expr, Expr)> {
        let (rest, m2) = self.peeloff_ipi_pub(arg);
        (!m2.is_zero()).then_some((rest, m2))
    }

    /// `_peeloff_ipi(arg)` as SymPy returns it: `(rest, m)` with `m` the
    /// multiple of `pi*I/2` (`(arg, 0)` when there is none).
    pub(crate) fn peeloff_ipi_pub(&self, arg: &Expr) -> (Expr, Expr) {
        let ipi = self.mul_(vec![self.pi(), self.imaginary_unit()]);
        let terms = match arg.node() {
            Node::Add(_) => sympy_args(arg),
            _ => vec![arg.clone()],
        };
        let mut k = None;
        for a in terms {
            if a == ipi {
                k = Some(Number::one());
                break;
            }
            if let Node::Mul(_) = a.node() {
                let args = sympy_args(&a);
                let (kk, p) = if args.len() == 2 {
                    (args[0].clone(), args[1].clone())
                } else {
                    (args[0].clone(), self.raw_mul(args[1..].to_vec()))
                };
                if p == ipi {
                    if let Some(n) = kk.as_number().filter(|n| n.is_exact()) {
                        k = Some(n.clone());
                        break;
                    }
                }
            }
        }
        let Some(k) = k else {
            return (arg.clone(), self.zero());
        };
        let half = Self::rnum(1, 2);
        let m1 = Self::rat_mod(&k, &half);
        let m2 = k.add(&m1.neg()).unwrap();
        let shift = self.mul_(vec![self.number(m2.clone()), ipi]);
        (self.sub_(arg, &shift), self.number(m2))
    }
}
