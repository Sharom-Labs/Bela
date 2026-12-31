use super::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait MinpolyAlgebraicOpsContextInternal {
    /// `_invertx(p, x)`.
    fn mp_invertx(&self, p: &Expr, x: &Expr) -> Result<Expr>;
    /// `_muly(p, x, y)`.
    fn mp_muly(&self, p: &Expr, x: &Expr, y: &Expr) -> Result<Expr>;
    /// `_minpoly_pow(ex, pw, x, dom, mp)`.
    fn mp_pow(&self, ex: &Expr, pw: &Expr, x: &Expr, dom: &MinpolyDomain) -> Result<Expr>;
}

impl MinpolyAlgebraicOpsContextInternal for crate::Context {
    fn mp_invertx(&self, p: &Expr, x: &Expr) -> Result<Expr> {
        let p1 = self.mp_poly_auto(p, std::slice::from_ref(x))?;
        let n = self.poly_degree(&p1, 0).unwrap_or(0) as usize;
        let a = self
            .poly_terms(&p1)
            .into_iter()
            .map(|(m, c)| self.mp_m2(&c, &self.mp_powi(x, n - m[0])))
            .collect();
        Ok(self.add_(a))
    }
    fn mp_muly(&self, p: &Expr, x: &Expr, y: &Expr) -> Result<Expr> {
        let p1 = self.mp_poly_auto(p, std::slice::from_ref(x))?;
        let n = self.poly_degree(&p1, 0).unwrap_or(0) as usize;
        let a = self
            .poly_terms(&p1)
            .into_iter()
            .map(|(m, c)| self.mul_(vec![c, self.mp_powi(x, m[0]), self.mp_powi(y, n - m[0])]))
            .collect();
        Ok(self.add_(a))
    }
    fn mp_pow(&self, ex: &Expr, pw: &Expr, x: &Expr, dom: &MinpolyDomain) -> Result<Expr> {
        let mut mp = self.mp_compose(ex, x, dom)?;
        if !is_rational(pw) {
            if ask(pw, Fact::Rational) == Some(true) {
                return Err(Error::Type(
                    "cannot determine truth value of Relational".into(),
                ));
            }
            return Err(not_algebraic(ex));
        }
        let mut ex = ex.clone();
        let mut pw = pw.as_number().unwrap().clone();
        if pw.is_negative() {
            if mp == *x {
                return Err(Error::ZeroDivision(format!("{} is zero", to_str(&ex))));
            }
            mp = self.mp_invertx(&mp, x)?;
            if pw.is_minus_one() {
                return Ok(mp);
            }
            pw = pw.neg();
            ex = self.div_(&self.one(), &ex);
        }
        let y = self.dummy(Some(&to_str(x)), &[], None)?;
        let mp = self.mp_subs(&mp, x, &y)?;
        let (n, d) = pw.as_fraction().unwrap();
        let rhs = self.sub_(
            &self.pow_(x, &self.number(Number::Integer(d))),
            &self.pow_(&y, &self.number(Number::Integer(n))),
        );
        let res = self.mp_resultant(&mp, &rhs, std::slice::from_ref(&y))?;
        let factors = self.mp_factor_over(&res, x, dom)?;
        let v = self.pow_(&ex, &self.number(pw));
        self.mp_choose_factor(&factors, x, &v, dom)
    }
}

/// Helpers whose argument or result types are internal to this implementation.
pub(super) trait MinpolyAlgebraicOpsLocalContextInternal {
    fn mp_op_algebraic_element(
        &self,
        op: Op,
        ex1: &Expr,
        ex2: &Expr,
        x: &Expr,
        dom: &MinpolyDomain,
        mp1: Option<Expr>,
        mp2: Option<Expr>,
    ) -> Result<Expr>;
    /// `_minpoly_add(x, dom, *a)` and `_minpoly_mul`.
    fn mp_add_mul(&self, op: Op, x: &Expr, dom: &MinpolyDomain, a: &[Expr]) -> Result<Expr>;
}

impl MinpolyAlgebraicOpsLocalContextInternal for crate::Context {
    fn mp_op_algebraic_element(
        &self,
        op: Op,
        ex1: &Expr,
        ex2: &Expr,
        x: &Expr,
        dom: &MinpolyDomain,
        mp1: Option<Expr>,
        mp2: Option<Expr>,
    ) -> Result<Expr> {
        let y = self.dummy(Some(&to_str(x)), &[], None)?;
        let mp1 = match mp1 {
            Some(m) => m,
            None => self.mp_compose(ex1, x, dom)?,
        };
        let mp2 = match mp2 {
            None => self.mp_compose(ex2, &y, dom)?,
            Some(m) => self.mp_subs(&m, x, &y)?,
        };
        let r = if op == Op::Add && dom.is_qq() {
            let p1 = self.mp_series_of(&mp1)?;
            let p2 = self.mp_series_of(&mp2)?;
            let sum = rs_compose_add(&p1, &p2)
                .ok_or_else(|| Error::NotImplemented("work limit reached".into()))?;
            self.mp_from_series(&sum, x)
        } else {
            let mp1a = if op == Op::Add {
                let xy = self.sub_(x, &y);
                let polys = match self
                    .parallel_poly_from_expr(&[mp1.clone(), xy], &[x.clone(), y.clone()])?
                {
                    Ok(p) => p,
                    Err(_) => {
                        return Err(Error::Polynomial(
                            "PolificationFailed: can't construct polynomials".into(),
                        ));
                    }
                };
                let r = self.poly_compose(&polys[0], &polys[1])?;
                self.poly_as_expr(&r)
            } else {
                self.mp_muly(&mp1, x, &y)?
            };
            self.mp_resultant(&mp1a, &mp2, &[y.clone(), x.clone()])?
        };
        let deg1 = self.mp_degree(&mp1, x)?;
        let deg2 = self.mp_degree(&mp2, &y)?;
        if (op == Op::Mul && deg1 == 1) || deg2 == 1 {
            return Ok(r);
        }
        let factors = self.mp_factor_over(&r, x, dom)?;
        let v = match op {
            Op::Add => self.mp_a2(ex1, ex2),
            Op::Mul => self.mp_m2(ex1, ex2),
        };
        self.mp_choose_factor(&factors, x, &v, dom)
    }

    fn mp_add_mul(&self, op: Op, x: &Expr, dom: &MinpolyDomain, a: &[Expr]) -> Result<Expr> {
        let comb = |p: &Expr, q: &Expr| match op {
            Op::Add => self.mp_a2(p, q),
            Op::Mul => self.mp_m2(p, q),
        };
        let mut mp = self.mp_op_algebraic_element(op, &a[0], &a[1], x, dom, None, None)?;
        let mut p = comb(&a[0], &a[1]);
        for px in &a[2..] {
            mp = self.mp_op_algebraic_element(op, &p, px, x, dom, Some(mp), None)?;
            p = comb(&p, px);
        }
        Ok(mp)
    }
}
