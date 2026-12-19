use super::illegal::undefined;
use super::*;
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_polytools::prelude::*;
use bela_special::prelude::GammaContext as _;
#[allow(unused_imports)]
use bela_special::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SummationsSymbolicContext {
    /// `eval_sum_symbolic(f, (i, a, b))`.
    fn eval_sum_symbolic(&self, f: &Expr, i: &Expr, a: &Expr, b: &Expr) -> Result<Option<Expr>>;
}

impl SummationsSymbolicContext for crate::Context {
    fn eval_sum_symbolic(&self, f: &Expr, i: &Expr, a: &Expr, b: &Expr) -> Result<Option<Expr>> {
        let f_orig = f.clone();
        let one = self.one();
        let count = || self.add_(vec![self.sub_(b, a), one.clone()]);
        if !has(f, i) {
            return Ok(Some(self.mul_(vec![f.clone(), count()])));
        }
        // Linearity
        if let Node::Mul(_) = f.node() {
            let (without_i, with_i) = self.as_independent_sym(f, i);
            if !without_i.is_one() {
                if let Some(s) = self.eval_sum_symbolic(&with_i, i, a, b)? {
                    if truthy(&s) {
                        let r = self.mul_(vec![without_i, s]);
                        if !undefined(&r) {
                            return Ok(Some(r));
                        }
                    }
                }
            } else {
                let (l, r) = self.as_two_terms(f);
                if !has(&l, i) {
                    if let Some(sr) = self.eval_sum_symbolic(&r, i, a, b)? {
                        if truthy(&sr) {
                            return Ok(Some(self.mul_(vec![l.clone(), sr])));
                        }
                    }
                }
                if !has(&r, i) {
                    if let Some(sl) = self.eval_sum_symbolic(&l, i, a, b)? {
                        if truthy(&sl) {
                            return Ok(Some(self.mul_(vec![sl, r])));
                        }
                    }
                }
            }
        }
        let f = self.apart_or_keep(f, i)?;
        if let Node::Add(_) = f.node() {
            let (l, r) = self.as_two_terms(&f);
            if let Some(lr) = self.telescopic(&l, &r, i, a, b)? {
                if truthy(&lr) {
                    return Ok(Some(lr));
                }
            }
            let (without_i, with_i) = self.as_independent_sym(&f, i);
            if !without_i.is_zero() {
                if let Some(s) = self.eval_sum_symbolic(&with_i, i, a, b)? {
                    if truthy(&s) {
                        let r = self.add_(vec![self.mul_(vec![without_i, count()]), s]);
                        if !undefined(&r) {
                            return Ok(Some(r));
                        }
                    }
                }
            } else {
                let lsum = self.eval_sum_symbolic(&l, i, a, b)?;
                let rsum = self.eval_sum_symbolic(&r, i, a, b)?;
                if let (Some(ls), Some(rs)) = (lsum, rsum) {
                    let r = self.add_(vec![ls, rs]);
                    if !undefined(&r) {
                        return Ok(Some(r));
                    }
                }
            }
        }
        // Polynomial terms with Faulhaber's formula
        let nw = self.wild("n", &[], vec![], vec![])?;
        if let Some(m) = self.pattern_match(&f, &self.pow_(i, &nw), false)? {
            if let Some((_, n)) = m.0.iter().find(|(k, _)| *k == nw) {
                if let Some(Number::Integer(nv)) = n.as_number() {
                    let inf = |e: &Expr| is_special(e, Special::Infinity);
                    let ninf = |e: &Expr| is_special(e, Special::NegativeInfinity);
                    if !nv.is_negative() {
                        if (inf(b) && !ninf(a)) || (ninf(a) && !inf(b)) {
                            return Ok(Some(self.special(Special::Infinity)));
                        }
                        let k = usize::try_from(nv.to_i64().unwrap_or(-1) + 1)
                            .map_err(|_| unsupported("a power of very high degree"))?;
                        let b1 = self.add_(vec![b.clone(), one.clone()]);
                        let (bp, ap) = if inf(a) || ninf(a) || inf(b) || ninf(b) {
                            // bernoulli(k, +-oo) evaluates to +-oo or nan
                            let ke = self.int(k as i64);
                            (
                                self.func_(Func::Bernoulli, vec![ke.clone(), b1]),
                                self.func_(Func::Bernoulli, vec![ke, a.clone()]),
                            )
                        } else {
                            (self.bernoulli_at(k, &b1), self.bernoulli_at(k, a))
                        };
                        let r = self.div_(&self.sub_(&bp, &ap), &self.int(k as i64));
                        return Ok(Some(self.expand_(&r)));
                    } else if let Some(Number::Integer(ai)) = a.as_number() {
                        if !ai.is_negative() && !ai.is_zero() {
                            let am1 = self.sub_(a, &one);
                            let nn = self.number(Number::Integer(nv.neg()));
                            let h = |x: &Expr| {
                                if *nv == crate::number::Integer::from(-1i64) {
                                    self.func_(Func::Harmonic, vec![x.clone()])
                                } else {
                                    self.func_(Func::Harmonic, vec![x.clone(), nn.clone()])
                                }
                            };
                            return Ok(Some(self.sub_(&h(b), &h(&am1))));
                        }
                    }
                }
            }
        }
        let has_inf = |e: &Expr| {
            has(e, &self.special(Special::Infinity))
                || has(e, &self.special(Special::NegativeInfinity))
        };
        if !(has_inf(a) || has_inf(b)) {
            // Geometric terms
            let c1 = self.wild("c1", &[], vec![i.clone()], vec![])?;
            let c2 = self.wild("c2", &[], vec![i.clone()], vec![])?;
            let c3 = self.wild("c3", &[], vec![i.clone()], vec![])?;
            let wexp = self.wild("wexp", &[], vec![], vec![])?;
            let ps = self.powsimp(&f, false, crate::build::power_options::Combine::All, false);
            if let Some(m) = self.pattern_match(&ps, &self.pow_(&c1, &wexp), false)? {
                let get = |m: &crate::Repl, w: &Expr| {
                    m.0.iter().find(|(k, _)| k == w).map(|(_, v)| v.clone())
                };
                if let (Some(c1v), Some(we)) = (get(&m, &c1), get(&m, &wexp)) {
                    let lin = self.add_(vec![self.mul_(vec![c2.clone(), i.clone()]), c3.clone()]);
                    if let Some(m2) = self.pattern_match(&self.expand_(&we), &lin, false)? {
                        let c2v = get(&m2, &c2).unwrap_or(c2.clone());
                        let c3v = get(&m2, &c3).unwrap_or(c3.clone());
                        let p = self.pow_(&c1v, &c3v);
                        let q = self.pow_(&c1v, &c2v);
                        let b1 = self.add_(vec![b.clone(), one.clone()]);
                        let num = self.sub_(&self.pow_(&q, a), &self.pow_(&q, &b1));
                        let r = self.div_(&self.mul_(vec![p.clone(), num]), &self.sub_(&one, &q));
                        let l = self.mul_(vec![p, count()]);
                        let eq = self.relational(Compound::Equality, &q, &one)?;
                        let t = self.boolean(true);
                        return Ok(Some(self.piecewise_new(vec![(l, eq), (r, t)], true)?));
                    }
                }
            }
            let r = self.gosper_sum(&f, i, a, b)?;
            if let Some(r) = r {
                let exceptions = self.gosper_exceptions(&f, i, a, b, &r)?;
                if matches!(r.node(), Node::Mul(_) | Node::Add(_)) {
                    let mut non_limit = self.free_symbols(&r);
                    for x in [a, b] {
                        for s in self.free_symbols(x) {
                            non_limit.remove(&s);
                        }
                    }
                    let (_, den) = self.fraction(&self.together_(&r), false);
                    let mut den_sym: Vec<Expr> = self
                        .free_symbols(&den)
                        .into_iter()
                        .filter(|s| non_limit.contains(s))
                        .collect();
                    crate::order::ordered(&mut den_sym);
                    let mut args = exceptions;
                    if let Some(v) = den_sym.first() {
                        let sols = self.solve_univariate(&den, v)?;
                        let m = match sols.first() {
                            Some(s0) => self.relational(Compound::Equality, v, s0)?,
                            None => self.boolean(false),
                        };
                        if !matches!(m.node(), Node::Special(Special::False)) {
                            let (lhs, rhs) = (m.args()[0].clone(), m.args()[1].clone());
                            let g = self.subs_(&f_orig, &lhs, &rhs)?;
                            let s = self.sum1(&g, i, a, b)?;
                            let s = if crate::build::concrete::is_limits(&s) {
                                self.limits_doit(&s, true)?
                            } else {
                                self.doit(&s)?
                            };
                            args.push((s, m));
                        }
                    }
                    args.push((r, self.boolean(true)));
                    return Ok(Some(self.piecewise_new(args, true)?));
                }
                if !is_nan(&r) {
                    if !exceptions.is_empty() {
                        let mut args = exceptions;
                        args.push((r, self.boolean(true)));
                        return Ok(Some(self.piecewise_new(args, true)?));
                    }
                    return Ok(Some(r));
                }
            }
        }
        if let Some(h) = self.eval_sum_hyper(&f_orig, i, a, b)? {
            return Ok(Some(h));
        }
        if let Some(r) = self.eval_sum_residue(&f_orig, i, a, b)? {
            return Ok(Some(r));
        }
        let factored = self.factor(&f_orig, &[])?;
        if factored != f_orig {
            return self.eval_sum_symbolic(&factored, i, a, b);
        }
        Ok(None)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SummationsSymbolicContextInternal {
    /// `bernoulli(n, x)` for a nonnegative integer `n`: the number at
    /// `x = 1`, else the polynomial.
    fn bernoulli_at(&self, n: usize, x: &Expr) -> Expr;
}

impl SummationsSymbolicContextInternal for crate::Context {
    fn bernoulli_at(&self, n: usize, x: &Expr) -> Expr {
        if n == 0 {
            return self.one();
        }
        if x.is_one() {
            let b = crate::build::exact_coefficients::bernoulli_numbers(n)
                .pop()
                .expect("nonempty");
            return self.number_rat(b);
        }
        self.bernoulli_poly_expr(n, x)
    }
}
