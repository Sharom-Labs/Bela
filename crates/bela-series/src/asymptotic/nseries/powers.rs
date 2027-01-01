use super::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait AsymptoticNseriesPowersContextInternal {
    /// `Pow._eval_nseries`.
    fn pow_eval_nseries(
        &self,
        e: &Expr,
        x: &Expr,
        n: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr>;
    /// `Pow._eval_nseries` for `E**e` (an unevaluated power of `E`).
    fn exp_eval_nseries_pow(
        &self,
        e: &Expr,
        ex: &Expr,
        x: &Expr,
        n: &Expr,
        logx: Logx,
    ) -> Result<Expr>;
}

fn has_func_any(e: &Expr, fs: &[Func]) -> bool {
    fs.iter().any(|f| has_func(e, *f))
}

impl AsymptoticNseriesPowersContextInternal for crate::Context {
    fn pow_eval_nseries(
        &self,
        e: &Expr,
        x: &Expr,
        n: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr> {
        let Node::Pow([b0, e0]) = e.node() else {
            unreachable!()
        };
        if is_special(b0, Special::E) {
            return self.exp_eval_nseries_pow(e, e0, x, n, logx);
        }
        // `powdenest(force=True)` takes every symbol for a positive one,
        // which would replace `conjugate(c)` by `c`.
        let branch_sensitive = crate::traverse::any_post_order(std::slice::from_ref(e), |p| {
            matches!(p.node(), Node::Pow([base, outer])
                if matches!(outer.as_number(), Some(Number::Rational(_)))
                    && matches!(base.node(), Node::Pow([_, inner])
                        if inner.as_number().is_some()))
        });
        let denested = if branch_sensitive {
            // Posifying x does not posify a shifted or composite base such
            // as x - 3. Use only branch-preserving denesting here.
            self.powdenest(e)
        } else if has_func_any(
            e,
            &[
                Func::Conjugate,
                Func::Re,
                Func::Im,
                Func::Abs,
                Func::Arg,
                Func::Sign,
            ],
        ) {
            e.clone()
        } else {
            self.powdenest_f(e)?
        };
        let selfp = self.trigsimp_series(&denested)?;
        let (mut b, ex) = self.as_base_exp(&selfp);
        let mut selfp = selfp;
        if has_illegal(&ex) {
            return Err(pole(""));
        }
        if has(&ex, x) {
            let r = self.exp_(&self.mul_r(vec![ex.clone(), self.log_(&b)?])?)?;
            return self.asymptotic_eval_nseries(&r, x, n, logx, cdir);
        }
        if let Some(lx) = logx
            && has_func(&b, Func::Log)
        {
            b = self.replace_log_cx(&b, x, lx)?;
            selfp = self.pow_r(&b, &ex)?;
        }
        let _ = &selfp;
        b = self.remove_o(&b);
        let m = {
            let r = if (has_func(&b, Func::Polygamma) || has_special(&b, Special::EulerGamma))
                && logx.is_some()
            {
                Err(value_err(""))
            } else {
                self.asymptotic_leadterm(&b, x, None, &self.zero())
            };
            match r {
                Ok((_, m)) => m,
                Err(err) if matches!(exc(&err), Exc::Value | Exc::NotImpl | Exc::Pole) => {
                    let two = self.int(2);
                    let nn = if self.py_gt(&two, n)? { two } else { n.clone() };
                    let whole = b.clone();
                    let expand = |order: &Expr| -> Result<(Expr, Expr)> {
                        let b = self
                            .remove_o(&self.asymptotic_eval_nseries(&whole, x, order, logx, cdir)?);
                        if has_special(&b, Special::NaN)
                            || has_special(&b, Special::ComplexInfinity)
                        {
                            return Err(not_impl(""));
                        }
                        let m = self.asymptotic_leadterm(&b, x, None, &self.zero())?.1;
                        Ok((b, m))
                    };
                    let (first, m) = expand(&nn)?;
                    // For `b ~ x**m` an error x**k in `b` is one of
                    // x**(k + m*(ex - 1)) in the power. With a negative
                    // exponent that is larger than x**k.
                    let need = self.ceiling_(&self.add_r(vec![
                        n.clone(),
                        m.clone(),
                        self.mul_r(vec![self.int(-1), m.clone(), ex.clone()])?,
                    ])?)?;
                    let (expanded, m) = if need.as_number().is_some() && self.py_gt(&need, &nn)? {
                        expand(&need)?
                    } else {
                        (first, m)
                    };
                    b = expanded;
                    m
                }
                Err(err) => return Err(err),
            }
        };
        let mut ex = ex;
        if has_func(&ex, Func::Log) {
            ex = self.cancel_(&self.logcombine(&ex, false))?;
        }
        let numeric_complex = crate::assume::is_number(&ex)
            && finite(&ex) == Some(true)
            && facts(&ex).real() == Some(false);
        if !(zero(&m) == Some(true)
            || crate::assume::is_number(&ex) && facts(&ex).real() == Some(true)
            || numeric_complex && facts(&m).real() == Some(true))
        {
            let lt = self.asymptotic_eval_as_leading_term(&selfp, x, logx, cdir)?;
            if selfp == lt {
                let el = self.exp_(&self.mul_r(vec![ex.clone(), self.log_(&b)?])?)?;
                let res = self.asymptotic_eval_nseries(&el, x, n, logx, cdir)?;
                if res == el {
                    return Ok(selfp);
                }
                return Ok(res);
            }
        }
        let f = self.asymptotic_lterm(&b, x, logx, &self.zero())?;
        // These are Python arithmetic operators, not Add/Mul constructors:
        // a leading coefficient may be an oscillatory AccumBounds.
        let g = self.cancel_(&self.py_sub(&self.mexp(&b), &f)?)?;
        let mut g = self.py_div(&g, &f)?;
        if !crate::assume::is_number(&m) {
            return Err(not_impl(""));
        }
        // The imaginary part changes phase, not the size on a fixed ray.
        let power = self.mul_r(vec![m.clone(), ex.clone()])?;
        let magnitude_power = if numeric_complex {
            self.re_(&power)
        } else {
            power
        };
        let mut maxpow = self.sub_r(n, &magnitude_power)?;
        if has_symbol(&maxpow) {
            maxpow = n.clone();
        }
        if negative(&maxpow) == Some(true) {
            return self.asymptotic_order_x(&self.pow_r(x, &magnitude_power)?, x);
        }
        if zero(&g) == Some(true) {
            let mut r = self.pow_r(&f, &ex)?;
            if r != selfp {
                r = self.add_r(vec![r, self.asymptotic_order_x(&self.pow_r(x, n)?, x)?])?;
            }
            return Ok(r);
        }
        let coeff_exp = |term: &Expr| -> Result<(Expr, Expr)> {
            let mut coeff = self.one();
            let mut exp = self.zero();
            for factor in self.make_mul_args(term) {
                if has(&factor, x) {
                    let (base, e1) = self.as_base_exp(&factor);
                    exp = e1;
                    if base != *x {
                        return match self.asymptotic_leadterm(term, x, None, &self.zero()) {
                            Ok(l) => Ok(l),
                            Err(err) if exc(&err) == Exc::Value => Ok((term.clone(), self.zero())),
                            Err(err) => Err(err),
                        };
                    }
                } else {
                    coeff = self.py_mul(&coeff, &factor)?;
                }
            }
            Ok((coeff, exp))
        };
        let mul = |d1: &OrderedDict, d2: &OrderedDict| -> Result<OrderedDict> {
            let mut res = OrderedDict::default();
            for (e1, c1) in &d1.0 {
                for (e2, c2) in &d2.0 {
                    let exs = self.add_r(vec![e1.clone(), e2.clone()])?;
                    if self.py_lt(&exs, &maxpow)? {
                        let v = self.py_mul(c1, c2)?;
                        res.add(self, &exs, v)?;
                    }
                }
            }
            Ok(res)
        };
        let (c, d) = match self.asymptotic_leadterm(&g, x, logx, &self.zero()) {
            Ok(r) => r,
            Err(err) if matches!(exc(&err), Exc::Value | Exc::NotImpl) => {
                let ratio = self.div_r(&g, &self.pow_r(x, &maxpow)?)?;
                if self.asymptotic_limit(&ratio, x, &self.zero(), "+")? == self.zero() {
                    let fe = self.pow_r(&f, &ex)?;
                    return self.add_r(vec![fe.clone(), self.mul_r(vec![ex.clone(), fe, g])?]);
                }
                return Err(not_impl(""));
            }
            Err(err) => return Err(err),
        };
        let mut d = d;
        if is_float(&c) && d == self.zero() {
            g = self.floats_to_rationals(&g)?;
            d = self.asymptotic_leadterm(&g, x, logx, &self.zero())?.1;
        }
        if positive(&d) != Some(true) {
            g = self.simplify(&g, Default::default())?;
            if zero(&g) == Some(true) {
                return self.pow_r(&f, &ex);
            }
            d = self.asymptotic_leadterm(&g, x, logx, &self.zero())?.1;
            if positive(&d) != Some(true) {
                g = self.expand_r(&self.py_div(&self.py_sub(&b, &f)?, &f)?)?;
                d = self.asymptotic_leadterm(&g, x, logx, &self.zero())?.1;
                if positive(&d) != Some(true) {
                    return Err(not_impl(""));
                }
            }
        }
        let gpoly = self.remove_o(&self.asymptotic_eval_nseries(
            &g,
            x,
            &self.ceiling_(&maxpow)?,
            logx,
            cdir,
        )?);
        let mut gterms = OrderedDict::default();
        for term in self.make_add_args(&gpoly) {
            let (co1, e1) = coeff_exp(&term)?;
            gterms.add(self, &e1, co1)?;
        }
        let mut k = self.one();
        let mut terms = OrderedDict::default();
        terms.add(self, &self.zero(), self.one())?;
        let mut tk = gterms.clone();
        while negative(&self.sub_r(&self.mul_r(vec![k.clone(), d.clone()])?, &maxpow)?)
            == Some(true)
        {
            let coeff = self.div_r(
                &self.func_r(Func::FallingFactorial, vec![ex.clone(), k.clone()])?,
                &self.func_r(Func::Factorial, vec![k.clone()])?,
            )?;
            for (exk, v) in tk.0.clone() {
                terms.add(self, &exk, self.py_mul(&coeff, &v)?)?;
            }
            tk = mul(&tk, &gterms)?;
            k = self.add_r(vec![k, self.one()])?;
        }
        let (inco, inex) = if facts(&ex).integer() != Some(true)
            && zero(&m) == Some(true)
            && negative(&f) == Some(true)
        {
            let ndir = self.asymptotic_dir(&self.sub_r(&b, &f)?, x, cdir)?;
            let im = self.im_(&ndir);
            if negative(&im) == Some(true) {
                let t = self.mul_r(vec![
                    self.pow_r(&f, &ex)?,
                    self.pow_r(&self.int(-1), &self.mul_r(vec![self.int(-2), ex.clone()])?)?,
                ])?;
                coeff_exp(&t)?
            } else if zero(&im) == Some(true) {
                let el = self.exp_(&self.mul_r(vec![ex.clone(), self.log_(&b)?])?)?;
                coeff_exp(&self.asymptotic_lterm(&el, x, logx, cdir)?)?
            } else {
                coeff_exp(&self.pow_r(&f, &ex)?)?
            }
        } else if facts(&ex).integer() != Some(true)
            && super::super::branch_side::is_below(self, &b, &f, x, logx, cdir)?
        {
            let turn = self.pow_r(&self.int(-1), &self.mul_r(vec![self.int(-2), ex.clone()])?)?;
            let (coeff, exp) = coeff_exp(&self.pow_r(&f, &ex)?)?;
            (self.mul_r(vec![coeff, turn])?, exp)
        } else if numeric_complex {
            let (coefficient, order) = self.asymptotic_leadterm(&f, x, logx, cdir)?;
            if positive(&coefficient) != Some(true) {
                coeff_exp(&self.pow_r(&f, &ex)?)?
            } else {
                // On the positive expansion variable, the positive leading
                // coefficient can be split off without crossing a cut.
                (
                    self.pow_r(&coefficient, &ex)?,
                    self.mul_r(vec![order, ex.clone()])?,
                )
            }
        } else {
            coeff_exp(&self.pow_r(&f, &ex)?)?
        };
        let mut res = self.zero();
        for (e1, v) in &terms.0 {
            let exs = self.add_r(vec![e1.clone(), inex.clone()])?;
            // `terms[e1]*inco*x**ex`, left to right: `3*(y + 1)` distributes
            // before x**ex joins.
            let t = self.py_mul(v, &inco)?;
            let t = self.py_mul(&t, &self.pow_r(x, &exs)?)?;
            res = self.py_add(&res, &t)?;
        }
        let exact = facts(&ex).integer() == Some(true)
            && positive(&ex) == Some(true)
            && facts(&self.sub_r(&self.mul_r(vec![ex.clone(), d.clone()])?, n)?).nonpositive()
                == Some(true)
            && res == self.mexp(&selfp);
        if !exact {
            match self
                .asymptotic_order_x(&self.pow_r(x, n)?, x)
                .and_then(|o| evaluation_result(self.py_add(&res, &o)))
            {
                Ok(r) => res = r,
                Err(err)
                    if exc(&err) == Exc::NotImpl
                        && logx.is_none()
                        && !inex.is_zero()
                        && has_symbol(&inex) =>
                {
                    // All terms have the power `x**inex` of the leading one,
                    // and are complete up to `n` more.
                    let o = self.pow_r(x, &self.add_r(vec![n.clone(), inex.clone()])?)?;
                    res = self.py_add(&res, &self.asymptotic_order_x(&o, x)?)?;
                }
                Err(err) if exc(&err) == Exc::NotImpl => {
                    let el = self.exp_(&self.mul_r(vec![ex.clone(), self.log_(&b)?])?)?;
                    return self.asymptotic_eval_nseries(&el, x, n, logx, cdir);
                }
                Err(err) => return Err(err),
            }
        }
        Ok(res)
    }
    fn exp_eval_nseries_pow(
        &self,
        e: &Expr,
        ex: &Expr,
        x: &Expr,
        n: &Expr,
        logx: Logx,
    ) -> Result<Expr> {
        // Argument series use some unchecked builders internally. Preserve
        // their deferred diagnostic before expanding exp(NaN) can erase it.
        let e_series = evaluation_result(self.asymptotic_nser(ex, x, n, logx, &self.zero()))?;
        if is_order(&e_series) {
            return self.add_r(vec![self.one(), e_series]);
        }
        let e0 = self.asymptotic_limit(&self.remove_o(&e_series), x, &self.zero(), "+")?;
        if e0 == self.neg_oo() {
            return super::super::vanishing_exponential::series(self, e, ex, x, n, logx);
        }
        if e0 == self.oo() {
            return Ok(e.clone());
        }
        let t = self.sub_r(&e_series, &e0)?;
        let mut term = self.exp_(&e0)?;
        let mut exp_series = term.clone();
        // `exp(sqrt(x))` needs twice as many terms.
        let terms = match super::super::elementary::slow_exponent(self, &t, x, logx)? {
            Some(cf) => super::super::elementary::terms_up_to(self, n, &cf)?,
            None => n.clone(),
        };
        for i in 1..self.to_int(&terms)? {
            bela_core::interrupt::check()?;
            term = self.mul_r(vec![term, self.div_r(&t, &self.int_(i))?])?;
            term = self.asymptotic_nser(&term, x, n, logx, &self.zero())?;
            exp_series = self.add_r(vec![exp_series, term.clone()])?;
        }
        exp_series = self.add_r(vec![
            exp_series,
            self.asymptotic_order_x(&self.pow_r(&t, &terms)?, x)?,
        ])?;
        Ok(self.powsimp_e(&exp_series))
    }
}
