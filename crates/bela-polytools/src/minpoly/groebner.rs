use super::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait MinpolyGroebnerContextInternal {
    fn mp_collect(&self, e: &Expr, x: &Expr) -> Result<Expr>;
    /// `_minpoly_groebner(ex, x, cls)` up to the Groebner basis, which
    /// raises `NotImplementedError`.
    fn mp_groebner(&self, ex: &Expr, x: &Expr) -> Result<Expr>;
    /// `p` primitive, with a positive leading coefficient in `x`.
    fn mp_normalized(&self, p: &Expr, x: &Expr) -> Result<Expr>;
    /// `simpler_inverse(ex)` of `_minpoly_groebner`.
    fn mp_simpler_inverse(&self, ex: &Expr) -> Result<bool>;
    /// `bottom_up_scan(ex)` of `_minpoly_groebner`, for its errors only.
    fn mp_bottom_up_scan(&self, ex: &Expr, x: &Expr) -> Result<()>;
}

impl MinpolyGroebnerContextInternal for crate::Context {
    fn mp_collect(&self, e: &Expr, x: &Expr) -> Result<Expr> {
        match self.collect(e, std::slice::from_ref(x), true, None)? {
            Ok(r) => Ok(r),
            Err(_) => unreachable!("collect with evaluate=True"),
        }
    }
    fn mp_groebner(&self, ex: &Expr, x: &Expr) -> Result<Expr> {
        let mut ex = self.expand_multinomial(ex);
        let mut inverted = false;
        let mut result;
        if let Some((p, q)) = fraction(&ex) {
            result = self.sub_(&self.mp_m2(&self.mp_int(q), x), &self.mp_int(p));
        } else {
            inverted = self.mp_simpler_inverse(&ex)?;
            if inverted {
                ex = self.pow_(&ex, &self.int(-1));
            }
            let mut res = None;
            if let Node::Pow([b, e]) = ex.node() {
                let inv = self.div_(&self.one(), e);
                if matches!(inv.as_number(), Some(Number::Integer(_))) {
                    res = self.mp_minimal_polynomial_sq(b, &inv, x)?;
                }
            } else if self.mp_is_sum_surds(&ex) {
                res = self.mp_minimal_polynomial_sq(&ex, &self.one(), x)?;
            }
            match res {
                Some(r) => result = r,
                None => {
                    // SymPy's Groebner basis gives the elimination
                    // polynomial, of which the factor vanishing at `ex`
                    // (primitive, with a positive leading coefficient) is
                    // the minimal polynomial. The composition algorithm
                    // computes the same polynomial.
                    self.mp_bottom_up_scan(&ex, x)?;
                    let r = self.mp_compose(&ex, x, &MinpolyDomain::default())?;
                    result = self.mp_normalized(&r, x)?;
                }
            }
        }
        if inverted {
            result = self.mp_invertx(&result, x)?;
            let deg = self.mp_degree(&result, x)?;
            let c = self.expr_coeff(&result, &self.pow_(x, &self.int(deg)));
            if c.as_number().is_some_and(Number::is_negative) {
                result = self.expand_mul_deep(&self.neg_(&result));
            }
        }
        Ok(result)
    }
    fn mp_normalized(&self, p: &Expr, x: &Expr) -> Result<Expr> {
        let mut r = self.mp_primitive(p).1;
        let deg = self.mp_degree(&r, x)?;
        let c = self.expr_coeff(&r, &self.pow_(x, &self.int(deg)));
        if c.as_number().is_some_and(Number::is_negative) {
            r = self.expand_mul_deep(&self.neg_(&r));
        }
        Ok(r)
    }
    fn mp_simpler_inverse(&self, ex: &Expr) -> Result<bool> {
        let gt0 = |e: &Expr| -> Result<bool> {
            match e.as_number() {
                Some(n) => Ok(n.is_positive()),
                None => Err(Error::Type(
                    "cannot determine truth value of Relational".into(),
                )),
            }
        };
        if let Node::Pow([b, e]) = ex.node() {
            let inv = self.div_(&self.one(), e);
            if ask(&inv, Fact::Integer) == Some(true)
                && !gt0(e)?
                && !e.is_zero()
                && matches!(b.node(), Node::Add(_))
            {
                return Ok(true);
            }
        }
        if let Node::Mul(_) = ex.node() {
            for p in sympy_args(ex) {
                if let Node::Add(_) = p.node() {
                    return Ok(false);
                }
                if let Node::Pow([b, e]) = p.node() {
                    if matches!(b.node(), Node::Add(_)) && gt0(e)? {
                        return Ok(false);
                    }
                }
            }
            return Ok(true);
        }
        Ok(false)
    }
    fn mp_bottom_up_scan(&self, ex: &Expr, x: &Expr) -> Result<()> {
        match ex.node() {
            Node::Special(Special::ImaginaryUnit) => return Ok(()),
            _ if is_rational(ex) => return Ok(()),
            Node::Add(_) | Node::Mul(_) => {
                for a in sympy_args(ex) {
                    self.mp_bottom_up_scan(&a, x)?;
                }
                return Ok(());
            }
            Node::Pow([b, e]) if is_rational(e) => {
                let en = e.as_number().unwrap();
                if en.is_negative() {
                    // invert(x, minpoly_base)
                    if self.mp_groebner(b, x)? == *x {
                        return Err(Error::Polynomial("NotInvertible: zero divisor".into()));
                    }
                }
                let base = if matches!(en, Number::Integer(_)) {
                    b.clone()
                } else {
                    let (p, _) = en.as_fraction().unwrap();
                    self.expand_(&self.pow_(b, &self.number(Number::Integer(p))))
                };
                return self.mp_bottom_up_scan(&base, x);
            }
            _ => {}
        }
        Err(Error::Polynomial(format!(
            "NotAlgebraic: {} does not seem to be an algebraic number",
            to_str(ex)
        )))
    }
}
