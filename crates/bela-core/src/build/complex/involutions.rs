use super::*;

impl Context {
    /// `e._eval_conjugate()`, or `None` to leave `conjugate(e)` unevaluated.
    pub(crate) fn eval_conjugate(&self, e: &Expr) -> Option<Expr> {
        let default = || {
            let f = facts(e);
            if f.extended_real() == Some(true) {
                Some(e.clone())
            } else if f.imaginary() == Some(true) {
                Some(self.neg_(e))
            } else {
                None
            }
        };
        match e.node() {
            Node::Opaque(c, _) if let Some(ext) = c.ext() => match ext.conjugate(self, e)? {
                Ok(r) => Some(r),
                Err(err) => {
                    super::super::defer_error(err);
                    None
                }
            },
            // A user class's `_eval_conjugate`.
            Node::Opaque(c, _) if c.has(crate::opaque::hooks::CONJUGATE) => {
                c.def().conjugate(e).filter(|r| self.owns(r))
            }
            Node::Compound(k, _) if k.is_vector() => {
                match crate::ext::native_vector::conjugate(self, e)? {
                    Ok(r) => Some(r),
                    Err(err) => {
                        super::super::defer_error(err);
                        None
                    }
                }
            }
            Node::Compound(crate::expr::Compound::CRootOf, _) => {
                crate::ext::polys::polys().crootof_conjugate(self, e).ok()
            }
            Node::Number(_) => Some(e.clone()),
            Node::Special(Special::NaN) => Some(e.clone()),
            Node::Special(Special::ImaginaryUnit) => Some(self.neg_(e)),
            Node::Add(_) => {
                Some(self.add_(sympy_args(e).iter().map(|t| self.conjugate_(t)).collect()))
            }
            Node::Mul(_) => {
                Some(self.mul_(sympy_args(e).iter().map(|t| self.conjugate_(t)).collect()))
            }
            Node::Pow([b, x]) => {
                let (i, p) = (facts(x).integer(), facts(b).positive());
                if i == Some(true) {
                    return Some(self.pow_(&self.conjugate_(b), x));
                }
                if p == Some(true) {
                    return Some(self.pow_(b, &self.conjugate_(x)));
                }
                if i == Some(false) && p == Some(false) {
                    let expanded = self.expand_complex(e);
                    if expanded != *e {
                        return Some(self.conjugate_(&expanded));
                    }
                }
                (facts(e).extended_real() == Some(true)).then(|| e.clone())
            }
            // `Piecewise._eval_conjugate`
            Node::Func(Func::Piecewise, _) => Some(self.piecewise_map(e, |x| self.conjugate_(x))),
            // `Order._eval_conjugate`
            Node::Compound(crate::expr::Compound::Order, a) => {
                let inner = self.eval_conjugate(&a[0])?;
                let vp: Vec<(Expr, Expr)> = a[1..]
                    .iter()
                    .map(|t| (t.args()[0].clone(), t.args()[1].clone()))
                    .collect();
                match self.order(&inner, Some(&vp)) {
                    Ok(o) => Some(o),
                    Err(err) => {
                        super::super::defer_error(err);
                        Some(self.nan())
                    }
                }
            }
            // `AddWithLimits._eval_conjugate` and `Product._eval_conjugate`
            Node::Compound(
                k @ (crate::expr::Compound::Sum
                | crate::expr::Compound::Product
                | crate::expr::Compound::Integral
                | crate::expr::Compound::NonElementaryIntegral),
                a,
            ) => {
                let real = a[1..]
                    .iter()
                    .flat_map(|l| l.args().iter())
                    .all(|x| facts(x).real() == Some(true));
                if *k != crate::expr::Compound::Product && !real {
                    return None;
                }
                self.limits_new_(*k, &self.conjugate_(&a[0]), a[1..].to_vec(), 1)
                    .ok()
            }
            Node::Func(f, args) => match f {
                Func::Sin
                | Func::Cos
                | Func::Tan
                | Func::Cot
                | Func::Sinh
                | Func::Cosh
                | Func::Tanh
                | Func::Coth
                | Func::Sec
                | Func::Csc
                | Func::Sech
                | Func::Csch
                | Func::Exp
                | Func::ExpPolar => Some(self.f1(*f, &self.conjugate_(&args[0]))),
                Func::Atan2 => Some(self.func_(
                    Func::Atan2,
                    vec![self.conjugate_(&args[0]), self.conjugate_(&args[1])],
                )),
                Func::Acos => {
                    let z = &args[0];
                    let r = self.f1(Func::Acos, &self.conjugate_(z));
                    let fz = facts(z);
                    if fz.extended_real() == Some(false) {
                        return Some(r);
                    }
                    let lo = facts(&self.add_(vec![z.clone(), self.one()])).nonnegative();
                    let hi = facts(&self.sub_(z, &self.one())).nonpositive();
                    (fz.extended_real() == Some(true) && lo == Some(true) && hi == Some(true))
                        .then_some(r)
                }
                Func::Sign => Some(self.f1(Func::Sign, &self.conjugate_(&args[0]))),
                Func::Conjugate => Some(args[0].clone()),
                Func::Adjoint => Some(self.transpose_(&args[0])),
                Func::Transpose => Some(self.adjoint_(&args[0])),
                // An overridden hook returning None means "unevaluated",
                // not "fall back to Expr._eval_conjugate". In particular,
                // BesselBase deliberately keeps uncertain branch-cut values.
                f if f.is_bessel() => self.special_fn_conjugate(*f, args),
                f if f.is_orthopoly() => crate::ext::special_functions::get()
                    .and_then(|methods| methods.conjugate(self, *f, args))
                    .or_else(default),
                f if f.is_special_fn() || f.is_function_payload() => {
                    self.special_fn_conjugate(*f, args).or_else(default)
                }
                _ => default(),
            },
            _ => default(),
        }
    }

    /// `transpose.eval(arg)`.
    pub(crate) fn eval_transpose_func(&self, arg: &Expr) -> Option<Expr> {
        self.eval_transpose(arg)
    }

    /// `adjoint.eval(arg)`.
    pub(crate) fn eval_adjoint_func(&self, arg: &Expr) -> Option<Expr> {
        if let Some(r) = self
            .eval_adjoint(arg)
            .filter(|r| !crate::opaque::is_none(r))
        {
            return Some(r);
        }
        self.eval_transpose(arg)
            .filter(|r| !crate::opaque::is_none(r))
            .map(|t| self.conjugate_(&t))
    }

    /// `Expr._eval_transpose`.
    fn expr_eval_transpose(&self, e: &Expr) -> Option<Expr> {
        use crate::assume::{Fact, ask};
        if ask(e, Fact::Commutative) == Some(true) {
            Some(e.clone())
        } else if ask(e, Fact::Hermitian) == Some(true) {
            Some(self.conjugate_(e))
        } else if ask(e, Fact::Antihermitian) == Some(true) {
            Some(self.neg_(&self.conjugate_(e)))
        } else {
            None
        }
    }

    /// `e._eval_transpose()`, or `None` to leave `transpose(e)` unevaluated.
    pub(crate) fn eval_transpose(&self, e: &Expr) -> Option<Expr> {
        match e.node() {
            Node::Add(_) => {
                Some(self.add_(sympy_args(e).iter().map(|t| self.transpose_(t)).collect()))
            }
            Node::Mul(_) => Some(
                self.mul_(
                    sympy_args(e)
                        .iter()
                        .rev()
                        .map(|t| self.transpose_(t))
                        .collect(),
                ),
            ),
            Node::Pow([b, x]) if is_special(b, Special::E) => {
                Some(self.pow_(b, &self.transpose_(x)))
            }
            Node::Pow([b, x]) => {
                let i = facts(x).integer();
                let fb = facts(b);
                let p = py_or(fb.complex(), fb.infinite());
                if p == Some(true) {
                    return Some(self.pow_(b, x));
                }
                if i == Some(true) {
                    return Some(self.pow_(&self.transpose_(b), x));
                }
                if i == Some(false) && p == Some(false) {
                    let expanded = self.expand_complex(e);
                    if expanded != *e {
                        return Some(self.transpose_(&expanded));
                    }
                }
                None
            }
            Node::Func(Func::Piecewise, _) => Some(self.piecewise_map(e, |x| self.transpose_(x))),
            Node::Func(Func::Exp, a) => Some(self.f1(Func::Exp, &self.transpose_(&a[0]))),
            Node::Func(Func::Conjugate, a) => Some(self.adjoint_(&a[0])),
            Node::Func(Func::Adjoint, a) => Some(self.conjugate_(&a[0])),
            Node::Func(Func::Transpose, a) => Some(a[0].clone()),
            // `Order._eval_transpose`
            Node::Compound(crate::expr::Compound::Order, a) => {
                let inner = self.eval_transpose(&a[0])?;
                let vp: Vec<(Expr, Expr)> = a[1..]
                    .iter()
                    .map(|t| (t.args()[0].clone(), t.args()[1].clone()))
                    .collect();
                match self.order(&inner, Some(&vp)) {
                    Ok(o) => Some(o),
                    Err(err) => {
                        super::super::defer_error(err);
                        Some(self.nan())
                    }
                }
            }
            // `Wavefunction._eval_transpose`
            Node::Opaque(..)
                if crate::ext::opaque::has(e, crate::ext::opaque_flags::SELF_TRANSPOSE) =>
            {
                Some(e.clone())
            }
            _ => self.expr_eval_transpose(e),
        }
    }

    /// `e._eval_adjoint()`, or `None`.
    pub(crate) fn eval_adjoint(&self, e: &Expr) -> Option<Expr> {
        use crate::assume::{Fact, ask};
        match e.node() {
            Node::Add(_) => {
                Some(self.add_(sympy_args(e).iter().map(|t| self.adjoint_(t)).collect()))
            }
            Node::Mul(_) => Some(
                self.mul_(
                    sympy_args(e)
                        .iter()
                        .rev()
                        .map(|t| self.adjoint_(t))
                        .collect(),
                ),
            ),
            Node::Pow([b, x]) => {
                let (i, p) = (facts(x).integer(), facts(b).positive());
                if i == Some(true) {
                    return Some(self.pow_(&self.adjoint_(b), x));
                }
                if p == Some(true) {
                    return Some(self.pow_(b, &self.adjoint_(x)));
                }
                if i == Some(false) && p == Some(false) {
                    let expanded = self.expand_complex(e);
                    if expanded != *e {
                        return Some(self.adjoint_(&expanded));
                    }
                }
                None
            }
            Node::Func(Func::Piecewise, _) => Some(self.piecewise_map(e, |x| self.adjoint_(x))),
            Node::Func(Func::Exp, a) => Some(self.f1(Func::Exp, &self.adjoint_(&a[0]))),
            Node::Func(Func::Conjugate, a) => Some(self.transpose_(&a[0])),
            Node::Func(Func::Adjoint, a) => Some(a[0].clone()),
            Node::Func(Func::Transpose, a) => Some(self.conjugate_(&a[0])),
            Node::Opaque(c, _) if c.ext().is_none() && c.has(crate::opaque::hooks::ADJOINT) => {
                c.def().adjoint(e).filter(|r| self.owns(r))
            }
            Node::Opaque(c, _) if let Some(r) = c.ext().and_then(|x| x.adjoint(self, e)) => match r
            {
                Ok(r) => Some(r),
                Err(err) => {
                    super::super::defer_error(err);
                    None
                }
            },
            _ => {
                // Expr._eval_adjoint
                if ask(e, Fact::Hermitian) == Some(true) {
                    return Some(e.clone());
                }
                if ask(e, Fact::Antihermitian) == Some(true) {
                    return Some(self.neg_(e));
                }
                if let Some(c) = self.eval_conjugate(e) {
                    return Some(self.transpose_(&c));
                }
                self.eval_transpose(e).map(|t| self.conjugate_(&t))
            }
        }
    }
}
