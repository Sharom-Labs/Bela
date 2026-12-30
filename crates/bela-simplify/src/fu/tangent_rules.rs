use super::rule_memo::{Rule, RuleMemoContext};
use super::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait FuTangentRulesContextInternal {
    /// `TR12`: tan of sums expanded.
    fn tr12(&self, rv: &Expr, first: bool) -> Result<Expr>;
    /// `TR12i`: tan sums to tan of sums.
    fn tr12i(&self, rv: &Expr) -> Result<Expr>;
    fn tr12i_f(&self, rv: &Expr) -> Result<Expr>;
    /// `TR13`: products of tan or cot to sums.
    fn tr13(&self, rv: &Expr) -> Result<Expr>;
}

impl FuTangentRulesContextInternal for crate::Context {
    fn tr12(&self, rv: &Expr, first: bool) -> Result<Expr> {
        self.bu_rule(Rule("TR12", 0, first), rv, &mut |rv| {
            if !is_f(rv, Func::Tan) {
                return Ok(rv.clone());
            }
            let arg = arg0(rv);
            if !is_add(&arg) {
                return Ok(rv.clone());
            }
            let mut args = sympy_args(&arg);
            if first {
                ordered(&mut args);
            }
            let a = args.pop().unwrap();
            let b = self.add_unevaluated(args)?;
            let tb = if is_add(&b) {
                self.tr12(&self.ff(Func::Tan, &b), false)?
            } else {
                self.ff(Func::Tan, &b)
            };
            let ta = self.ff(Func::Tan, &a);
            let numerator = self.py_add(&ta, &tb)?;
            let denominator = self.py_sub(&self.one(), &self.py_mul(&ta, &tb)?)?;
            self.py_div(&numerator, &denominator)
        })
    }
    fn tr12i(&self, rv: &Expr) -> Result<Expr> {
        self.bu(rv, &mut |rv| self.tr12i_f(rv))
    }
    fn tr12i_f(&self, rv: &Expr) -> Result<Expr> {
        if !(is_add(rv) || is_mul(rv) || is_pow(rv)) {
            return Ok(rv.clone());
        }
        let (n, d) = self.as_numer_denom(rv);
        if d.args().is_empty() || n.args().is_empty() {
            return Ok(rv.clone());
        }
        let mut dok: Fac = Fac::default();
        let okd = |di: &Expr| -> Result<Option<(Expr, Expr)>> {
            if let Some((g, f, s)) = self.as_f_sign_1(di)? {
                if s == self.fi(-1)
                    && is_mul(&f)
                    && sympy_args(&f).len() == 2
                    && sympy_args(&f).iter().all(|x| is_f(x, Func::Tan))
                {
                    return Ok(Some((g, f)));
                }
            }
            Ok(None)
        };
        let sum_args = |t: &Expr| self.add_(sympy_args(t).iter().map(arg0).collect());
        let mut d_args = self.make_mul_args(&d);
        let mut i = 0;
        while i < d_args.len() {
            let di = d_args[i].clone();
            if let Some((g, t)) = okd(&di)? {
                dok.set(sum_args(&t), self.one());
                d_args[i] = g;
                i += 1;
                continue;
            }
            if is_add(&di) {
                let di = self.fu_factor(&di)?;
                if is_mul(&di) {
                    d_args.extend(sympy_args(&di));
                    d_args[i] = self.one();
                }
            } else if let Node::Pow([b, x]) = di.node() {
                if facts(x).integer() == Some(true) || facts(b).positive() == Some(true) {
                    if let Some((g, t)) = okd(b)? {
                        dok.set(sum_args(&t), x.clone());
                        d_args[i] = self.pow_(&g, x);
                    } else {
                        let di = self.fu_factor(&di)?;
                        if is_mul(&di) {
                            d_args.extend(sympy_args(&di));
                            d_args[i] = self.one();
                        }
                    }
                }
            }
            i += 1;
        }
        if dok.is_empty() {
            return Ok(rv.clone());
        }
        let okn = |ni: &Expr| -> Option<(Expr, Expr)> {
            if is_add(ni) && sympy_args(ni).len() == 2 {
                let a = sympy_args(ni);
                if is_f(&a[0], Func::Tan) && is_f(&a[1], Func::Tan) {
                    return Some((a[0].clone(), a[1].clone()));
                }
            }
            None
        };
        let mut n_args = self.make_mul_args(&self.factor_terms(&n, false, false, true));
        let mut hit = false;
        let mut i = 0;
        while i < n_args.len() {
            let ni = n_args[i].clone();
            let m = match okn(&ni) {
                Some(m) => {
                    n_args[i] = self.one();
                    m
                }
                None => match okn(&self.neg_(&ni)) {
                    Some(m) => {
                        n_args[i] = self.fi(-1);
                        m
                    }
                    None => {
                        if is_add(&ni) {
                            let ni = self.fu_factor(&ni)?;
                            if is_mul(&ni) {
                                n_args.extend(sympy_args(&ni));
                                n_args[i] = self.one();
                            }
                            i += 1;
                            continue;
                        } else if let Node::Pow([b, x]) = ni.node() {
                            if facts(x).integer() == Some(true) || facts(b).positive() == Some(true)
                            {
                                match okn(b) {
                                    Some(m) => {
                                        n_args[i] = self.one();
                                        m
                                    }
                                    None => {
                                        let ni = self.fu_factor(&ni)?;
                                        if is_mul(&ni) {
                                            n_args.extend(sympy_args(&ni));
                                            n_args[i] = self.one();
                                        }
                                        i += 1;
                                        continue;
                                    }
                                }
                            } else {
                                i += 1;
                                continue;
                            }
                        } else {
                            i += 1;
                            continue;
                        }
                    }
                },
            };
            hit = true;
            let s = self.fa(&arg0(&m.0), &arg0(&m.1));
            let Some(ed) = dok.get(&s).cloned() else {
                // An unmatched tangent pair is not a rewrite. Discard any
                // partial work on this fraction rather than exposing the
                // missing denominator lookup as a KeyError.
                return Ok(rv.clone());
            };
            if let Some(newed) = self.extract_additively(&ed, &self.one()) {
                if !newed.is_zero() {
                    dok.set(s.clone(), newed);
                } else {
                    dok.pop(&s);
                }
            }
            n_args[i] = self.fm(&n_args[i], &self.neg_(&self.ff(Func::Tan, &s)));
            i += 1;
        }
        if !hit {
            return Ok(rv.clone());
        }
        let mut rv = self.div_(&self.mul_(n_args), &self.mul_(d_args));
        let tail: Vec<Expr> = dok
            .0
            .iter()
            .map(|(k, e)| {
                let t = self.add_(
                    self.make_add_args(k)
                        .iter()
                        .map(|a| self.ff(Func::Tan, a))
                        .collect(),
                );
                self.pow_(&self.sub_(&t, &self.one()), e)
            })
            .collect();
        rv = self.div_(&rv, &self.mul_(tail));
        Ok(rv)
    }
    fn tr13(&self, rv: &Expr) -> Result<Expr> {
        self.bu(rv, &mut |rv| {
            if !is_mul(rv) {
                return Ok(rv.clone());
            }
            let mut t = vec![];
            let mut c = vec![];
            let mut args = vec![];
            for a in self.make_mul_args(rv) {
                match func_of(&a) {
                    Some(Func::Tan) => t.push(arg0(&a)),
                    Some(Func::Cot) => c.push(arg0(&a)),
                    _ => args.push(a),
                }
            }
            if t.len() < 2 && c.len() < 2 {
                return Ok(rv.clone());
            }
            let tan = |x: &Expr| self.ff(Func::Tan, x);
            let cot = |x: &Expr| self.ff(Func::Cot, x);
            while t.len() > 1 {
                let t1 = t.pop().unwrap();
                let t2 = t.pop().unwrap();
                let s = self.fa(&t1, &t2);
                let x = self.fa(
                    &self.div_(&tan(&t1), &tan(&s)),
                    &self.div_(&tan(&t2), &tan(&s)),
                );
                args.push(self.sub_(&self.one(), &x));
            }
            if let Some(x) = t.pop() {
                args.push(tan(&x));
            }
            while c.len() > 1 {
                let t1 = c.pop().unwrap();
                let t2 = c.pop().unwrap();
                let s = self.fa(&t1, &t2);
                let x = self.fa(&self.one(), &self.fm(&cot(&t1), &cot(&s)));
                args.push(self.fa(&x, &self.fm(&cot(&t2), &cot(&s))));
            }
            if let Some(x) = c.pop() {
                args.push(cot(&x));
            }
            Ok(self.mul_(args))
        })
    }
}

// Trace-only counterparts; ordinary implementations above are unchanged.
include!(concat!(env!("OUT_DIR"), "/trace_7.rs"));
