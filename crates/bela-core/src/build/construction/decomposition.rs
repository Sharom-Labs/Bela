use super::*;

impl Context {
    /// `e.as_numer_denom()`.
    pub fn numer_denom(&self, e: &Expr) -> Result<(Expr, Expr)> {
        self.check(e)?;
        Ok(self.as_numer_denom(e))
    }

    /// `e.as_base_exp()`.
    pub fn base_exp(&self, e: &Expr) -> Result<(Expr, Expr)> {
        self.check(e)?;
        Ok(self.as_base_exp(e))
    }

    /// `e.could_extract_minus_sign()`.
    pub fn has_minus_sign(&self, e: &Expr) -> Result<bool> {
        self.check(e)?;
        Ok(self.could_extract_minus_sign(e))
    }

    // -- decompositions --

    /// `e.as_coeff_Mul()`: a number and the rest of a product.
    pub fn as_coeff_mul(&self, e: &Expr) -> (Coeff, Expr) {
        if let Some(c) = Coeff::of(e).filter(Coeff::is_number_class) {
            return (c, self.one());
        }
        if let Node::Mul(xs) = e.node() {
            // A raw product of several numbers (`Mul._from_args((1/2, -1,
            // x))`): `args[0]` in SymPy's order, if a number, and the rest
            // as they are.
            let numbers = xs
                .iter()
                .filter(|x| Coeff::of(x).is_some_and(|n| n.is_number_class()))
                .count();
            if numbers > 1 && !e.is_ordered() {
                let args: Vec<Expr> = crate::order::sympy_args_iter(e).cloned().collect();
                return match Coeff::of(&args[0]).filter(Coeff::is_number_class) {
                    Some(c) => (c, self.raw_mul(args[1..].to_vec())),
                    None => (Coeff::int(1), e.clone()),
                };
            }
            if let Some(c) = mul_leading_number(e, xs) {
                return (c, self.mul_rest(xs));
            }
        }
        (Coeff::int(1), e.clone())
    }

    /// `e.as_coeff_Mul(rational=True)`.
    pub fn as_coeff_mul_rational(&self, e: &Expr) -> (Coeff, Expr) {
        if let Node::Mul(xs) = e.node() {
            if let Some(c) = mul_leading_number(e, xs) {
                if c.is_rational() {
                    return (c, self.mul_rest(xs));
                }
                if c.is_negative() {
                    let mut rest: Vec<Expr> = xs
                        .iter()
                        .filter(|x| Coeff::of(x).is_none_or(|n| !n.is_number_class()))
                        .cloned()
                        .collect();
                    rest.push(c.neg().expr(self));
                    return (Coeff::int(-1), self.raw_mul(rest));
                }
            }
        }
        (Coeff::int(1), e.clone())
    }

    /// The arguments of a product other than its numeric coefficient.
    fn mul_rest(&self, xs: &[Expr]) -> Expr {
        let mut skipped = false;
        let rest: Vec<Expr> = xs
            .iter()
            .filter(|x| {
                if !skipped && Coeff::of(x).is_some_and(|n| n.is_number_class()) {
                    skipped = true;
                    false
                } else {
                    true
                }
            })
            .cloned()
            .collect();
        self.raw_mul(rest)
    }

    /// `e.as_base_exp()`.
    pub fn as_base_exp(&self, e: &Expr) -> (Expr, Expr) {
        match e.node() {
            Node::Pow([b, x]) => {
                if let Node::Number(Number::Rational(r)) = b.node() {
                    if r.numer().is_one() {
                        return (
                            self.number(Number::Integer(r.denom().clone())),
                            self.neg_(x),
                        );
                    }
                }
                (b.clone(), x.clone())
            }
            Node::Func(Func::Exp, args) => (self.special(Special::E), args[0].clone()),
            // exp_polar.as_base_exp: ExpBase's, but exp_polar(0) is its own
            // base
            Node::Func(Func::ExpPolar, args) if !args[0].is_zero() => (
                self.intern(Node::Func(Func::ExpPolar, vec![self.one()].into())),
                args[0].clone(),
            ),
            Node::Special(Special::ImaginaryUnit) => {
                (self.int(-1), self.rat(Integer::ONE, Integer::Small(2)))
            }
            // Mul.as_base_exp: a common integer exponent of every factor,
            // as (x*y, 2) for x**2*y**2.
            Node::Mul(_) => {
                let mut e1: Option<Expr> = None;
                let mut bases = Vec::new();
                // (at most one noncommutative base)
                let mut nc = 0;
                for m in crate::order::sympy_args(e) {
                    let (b, x) = self.as_base_exp(&m);
                    if !crate::assume::commutes(&b) {
                        nc += 1;
                    }
                    match &e1 {
                        None => e1 = Some(x),
                        Some(e1) => {
                            if x != *e1
                                || nc > 1
                                || !matches!(x.as_number(), Some(Number::Integer(_)))
                            {
                                return (e.clone(), self.one());
                            }
                        }
                    }
                    bases.push(b);
                }
                (self.mul_(bases), e1.unwrap_or_else(|| self.one()))
            }
            _ => (e.clone(), self.one()),
        }
    }

    /// `Mul.make_args(e)`.
    pub fn make_mul_args(&self, e: &Expr) -> Vec<Expr> {
        match e.node() {
            _ if crate::opaque::assoc_is_mul(e) == Some(true) => sympy_args(e),
            _ => vec![e.clone()],
        }
    }

    /// `Add.make_args(e)`.
    pub fn make_add_args(&self, e: &Expr) -> Vec<Expr> {
        match e.node() {
            _ if crate::opaque::assoc_is_mul(e) == Some(false) => sympy_args(e),
            _ => vec![e.clone()],
        }
    }

    /// `_keep_coeff(coeff, factors)` from `sympy/core/mul.py` (with SymPy's
    /// defaults `clear=True, sign=False`).
    pub fn keep_coeff(&self, coeff: &Expr, factors: &Expr) -> Expr {
        self.keep_coeff_with(coeff, factors, true, false)
    }
}
