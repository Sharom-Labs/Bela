use super::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait FuTrigMatchingContext {
    /// `sincos_to_sum(expr)`.
    fn sincos_to_sum(&self, e: &Expr) -> Result<Expr>;
}

impl FuTrigMatchingContext for crate::Context {
    fn sincos_to_sum(&self, e: &Expr) -> Result<Expr> {
        if !has_funcs(e, &[Func::Cos, Func::Sin]) {
            return Ok(e.clone());
        }
        let p = self.trpower(e)?;
        self.tr8(&self.expand_mul_deep(&p), true)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait FuTrigMatchingContextInternal {
    /// `trig_split(a, b, two)`: `(gcd, n1, n2, a, b, flag)`.
    #[allow(clippy::type_complexity)]
    fn trig_split(
        &self,
        a: &Expr,
        b: &Expr,
        two: bool,
    ) -> Result<Option<(Expr, i64, i64, Expr, Expr, bool)>>;
    /// `as_f_sign_1(e)`: `(g, f, s)` with `e = g*(f + s)`, `s` = +/-1.
    fn as_f_sign_1(&self, e: &Expr) -> Result<Option<(Expr, Expr, Expr)>>;
}

impl FuTrigMatchingContextInternal for crate::Context {
    #[allow(clippy::type_complexity)]
    fn trig_split(
        &self,
        a: &Expr,
        b: &Expr,
        two: bool,
    ) -> Result<Option<(Expr, i64, i64, Expr, Expr, bool)>> {
        let fa = self.fac_new(a);
        let fb = self.fac_new(b);
        let (mut ua, mut ub) = self.fac_normal(&fa, &fb)?;
        let mut gcd = self.fac_expr(&self.fac_gcd(&fa, &fb)?);
        let (mut n1, mut n2) = (1i64, 1i64);
        let m1 = self.fi(-1);
        if ua.contains(&m1) {
            ua = self.fac_quo_neg1(&ua)?;
            n1 = -n1;
        } else if ub.contains(&m1) {
            ub = self.fac_quo_neg1(&ub)?;
            n2 = -n2;
        }
        let (a, b) = (self.fac_expr(&ua), self.fac_expr(&ub));
        let half = self.rat(Integer::ONE, Integer::Small(2));
        let is_sqrt = |x: &Expr| matches!(x.node(), Node::Pow([_, e]) if *e == half);
        // `pow_cos_sin`: (co, c, s), `None` for a failure.
        #[allow(clippy::type_complexity)]
        let pow_cos_sin = |a: &Expr| -> Option<(Option<Expr>, Option<Expr>, Option<Expr>)> {
            let (mut c, mut s) = (None, None);
            if is_mul(a) {
                let (co, a) = self.as_coeff_mul(a);
                let mut co = co.expr(self);
                if a.args().len() > 2 || !two {
                    return None;
                }
                let mut args = if is_mul(&a) { sympy_args(&a) } else { vec![a] };
                let a = args.remove(0);
                if is_f(&a, Func::Cos) {
                    c = Some(a);
                } else if is_f(&a, Func::Sin) {
                    s = Some(a);
                } else if is_sqrt(&a) {
                    co = self.fm(&co, &a);
                } else {
                    return None;
                }
                if let Some(b) = args.first() {
                    if is_f(b, Func::Cos) {
                        if c.is_some() {
                            s = Some(b.clone());
                        } else {
                            c = Some(b.clone());
                        }
                    } else if is_f(b, Func::Sin) {
                        if s.is_some() {
                            c = Some(b.clone());
                        } else {
                            s = Some(b.clone());
                        }
                    } else if is_sqrt(b) {
                        co = self.fm(&co, b);
                    } else {
                        return None;
                    }
                }
                return Some(((!co.is_one()).then_some(co), c, s));
            } else if is_f(a, Func::Cos) {
                c = Some(a.clone());
            } else if is_f(a, Func::Sin) {
                s = Some(a.clone());
            }
            if c.is_none() && s.is_none() {
                return None;
            }
            Some((None, c, s))
        };
        let Some((mut coa, mut ca, mut sa)) = pow_cos_sin(&a) else {
            return Ok(None);
        };
        let Some((mut cob, mut cb, mut sb)) = pow_cos_sin(&b) else {
            return Ok(None);
        };
        if ca.is_none() && cb.is_some() || ca.as_ref().is_some_and(|x| is_f(x, Func::Sin)) {
            std::mem::swap(&mut coa, &mut cob);
            std::mem::swap(&mut ca, &mut cb);
            std::mem::swap(&mut sa, &mut sb);
            std::mem::swap(&mut n1, &mut n2);
        }
        if !two {
            let (Some(c), Some(s)) = (ca.or(sa), cb.or(sb)) else {
                return Ok(None);
            };
            if func_of(&c) != func_of(&s) {
                return Ok(None);
            }
            let iscos = is_f(&c, Func::Cos);
            return Ok(Some((gcd, n1, n2, arg0(&c), arg0(&s), iscos)));
        }
        if coa.is_none() && cob.is_none() {
            if let (Some(ca), Some(cb), Some(sa), Some(sb)) = (&ca, &cb, &sa, &sb) {
                if (func_of(ca) == func_of(sa)) != (func_of(cb) == func_of(sb)) {
                    return Ok(None);
                }
                let args = [ca.args().to_vec(), sa.args().to_vec()];
                if ![cb, sb].iter().all(|i| args.contains(&i.args().to_vec())) {
                    return Ok(None);
                }
                let same = func_of(ca) == func_of(sa);
                return Ok(Some((gcd, n1, n2, arg0(ca), arg0(sa), same)));
            }
        }
        if ca.is_some() && sa.is_some()
            || cb.is_some() && sb.is_some()
            || ca.is_none() && sa.is_none()
            || cb.is_none() && sb.is_none()
        {
            return Ok(None);
        }
        let c = ca.or(sa).unwrap();
        let s = cb.or(sb).unwrap();
        if c.args() != s.args() {
            return Ok(None);
        }
        let coa = coa.unwrap_or_else(|| self.one());
        let cob = cob.unwrap_or_else(|| self.one());
        let pi = self.special(Special::Pi);
        let root = |n: i64| self.pow_(&self.fi(n), &half);
        if coa == cob {
            gcd = self.fm(&gcd, &root(2));
            return Ok(Some((
                gcd,
                n1,
                n2,
                arg0(&c),
                self.div_(&pi, &self.fi(4)),
                false,
            )));
        }
        let r = self.div_(&coa, &cob);
        if r == root(3) {
            gcd = self.fm(&gcd, &self.fm(&self.fi(2), &cob));
            return Ok(Some((
                gcd,
                n1,
                n2,
                arg0(&c),
                self.div_(&pi, &self.fi(3)),
                false,
            )));
        }
        if r == self.div_(&self.one(), &root(3)) {
            gcd = self.fm(&gcd, &self.fm(&self.fi(2), &coa));
            return Ok(Some((
                gcd,
                n1,
                n2,
                arg0(&c),
                self.div_(&pi, &self.fi(6)),
                false,
            )));
        }
        Ok(None)
    }
    fn as_f_sign_1(&self, e: &Expr) -> Result<Option<(Expr, Expr, Expr)>> {
        if !is_add(e) || sympy_args(e).len() != 2 {
            return Ok(None);
        }
        let args = sympy_args(e);
        let (mut a, mut b) = (args[0].clone(), args[1].clone());
        let m1 = self.fi(-1);
        if a == m1 || a == self.one() {
            let mut g = self.one();
            if is_mul(&b) {
                let b0 = sympy_args(&b)[0].clone();
                if is_number_class(&b0) && Coeff::of(&b0).unwrap().is_negative() {
                    a = self.neg_(&a);
                    b = self.neg_(&b);
                    g = self.neg_(&g);
                }
            }
            return Ok(Some((g, b, a)));
        }
        let fa = self.fac_new(&a);
        let fb = self.fac_new(&b);
        let (mut ua, mut ub) = self.fac_normal(&fa, &fb)?;
        let mut gcd = self.fac_expr(&self.fac_gcd(&fa, &fb)?);
        let (mut n1, mut n2);
        if ua.contains(&m1) {
            ua = self.fac_quo_neg1(&ua)?;
            n1 = -1;
            n2 = 1;
        } else if ub.contains(&m1) {
            ub = self.fac_quo_neg1(&ub)?;
            n1 = 1;
            n2 = -1;
        } else {
            n1 = 1;
            n2 = 1;
        }
        let (mut a, mut b) = (self.fac_expr(&ua), self.fac_expr(&ub));
        if a.is_one() {
            std::mem::swap(&mut a, &mut b);
            std::mem::swap(&mut n1, &mut n2);
        }
        if n1 == -1 {
            gcd = self.neg_(&gcd);
            n2 = -n2;
        }
        if b.is_one() {
            return Ok(Some((gcd, a, self.fi(n2))));
        }
        Ok(None)
    }
}

// Trace-only counterparts; ordinary implementations above are unchanged.
include!(concat!(env!("OUT_DIR"), "/trace_8.rs"));
