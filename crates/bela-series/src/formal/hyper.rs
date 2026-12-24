//! The hypergeometric algorithm of formal power series: the simple
//! differential equation of a function (`simpleDE`), its recurrence
//! equations (`exp_re`, `hyper_re`) and their solution (`solve_de`,
//! `hyper_algorithm`).
#[allow(unused_imports)]
use crate::prelude::*;

use super::agreement::FormalAgreementContextInternal as _;
use super::{FpsSolution, apply1, derivative_count, first_applied, has, has_head, special_illegal};
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Func, Node};
use crate::function::FunctionHead;

/// The state of `simpleDE(f, x, g, order)`, SymPy's generator: the next
/// order to try and whether a DE was found.
pub struct SimpleDe {
    f: Expr,
    x: Expr,
    g: FunctionHead,
    order: usize,
    a: Vec<Expr>,
    k: usize,
    found: bool,
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait FormalHyperContext {
    /// `simpleDE(f, x, g, order)`: the differential equations of `f`
    /// with constant (rational in `x`) coefficients, one per `next`.
    fn fps_simple_de(&self, f: &Expr, x: &Expr, g: &FunctionHead, order: usize) -> SimpleDe;
    /// The DE of `f` by `simpleDE`'s `_makeDE`, then reduced.
    fn fps_simple_de_next(&self, st: &mut SimpleDe) -> Result<Option<(Expr, usize)>>;
    /// `exp_re(DE, r, k)`: the recurrence of the coefficients of a DE with
    /// constant coefficients, `r` the sequence.
    fn fps_exp_re(&self, de: &Expr, r: &FunctionHead, k: &Expr) -> Result<Expr>;
    /// `hyper_re(DE, r, k)`: the recurrence of the coefficients of a DE
    /// with polynomial coefficients.
    fn fps_hyper_re(&self, de: &Expr, r: &FunctionHead, k: &Expr) -> Result<Expr>;
    /// `solve_de(f, x, DE, order, g, k)`.
    fn fps_solve_de(
        &self,
        f: &Expr,
        x: &Expr,
        de: &Expr,
        order: usize,
        g: &FunctionHead,
        k: &Expr,
    ) -> Result<Option<FpsSolution>>;
    /// `hyper_algorithm(f, x, k, order)`.
    fn fps_hyper_algorithm(
        &self,
        f: &Expr,
        x: &Expr,
        k: &Expr,
        order: usize,
    ) -> Result<Option<FpsSolution>>;
}

impl FormalHyperContext for crate::Context {
    fn fps_simple_de(&self, f: &Expr, x: &Expr, g: &FunctionHead, order: usize) -> SimpleDe {
        let a = (0..order).map(|i| self.symbol(&format!("a{i}"))).collect();
        SimpleDe {
            f: f.clone(),
            x: x.clone(),
            g: g.clone(),
            order,
            a,
            k: 1,
            found: false,
        }
    }
    fn fps_simple_de_next(&self, st: &mut SimpleDe) -> Result<Option<(Expr, usize)>> {
        while st.k <= st.order {
            let k = st.k;
            st.k += 1;
            let (f, x, g) = (&st.f, &st.x, &st.g);
            let mut eq = vec![self.fps_diff(f, x, k)?];
            let mut de = vec![self.gdiff(g, x, k)?];
            let mut eq_rest = vec![];
            let mut de_rest = vec![];
            for i in 0..k {
                eq_rest.push(self.mul_(vec![st.a[i].clone(), self.fps_diff(f, x, i)?]));
                de_rest.push(self.mul_(vec![st.a[i].clone(), self.gdiff(g, x, i)?]));
            }
            eq.push(self.add_(eq_rest));
            de.push(self.add_(de_rest));
            let eq = self.expand(&self.add_(eq))?;
            let mut de = self.add_(de);
            let terms = crate::order::ordered_terms(&eq);
            let ind = self.fps_rational_independent(&terms, x)?;
            if st.found || ind.len() == k {
                let sol = self.linsolve_dict(&ind, &st.a[..k])?;
                if !sol.is_empty() {
                    st.found = true;
                    de = self.subs_dict(&de, &sol)?;
                }
                let de = self.as_numer_denom(&de).0;
                let de = self.derivative_factor(&self.factor(&de, &[])?)?;
                let dg = self.gdiff(g, x, 1)?;
                let de = match self.collect(&de, std::slice::from_ref(&dg), true, None)? {
                    Ok(e) => e,
                    Err(_) => de,
                };
                return Ok(Some((de, k)));
            }
        }
        Ok(None)
    }
    fn fps_exp_re(&self, de: &Expr, r: &FunctionHead, k: &Expr) -> Result<Expr> {
        let g =
            first_applied(de).ok_or_else(|| crate::Error::Key("pop from an empty set".into()))?;
        let mut re = self.zero();
        let mut mini: Option<usize> = None;
        for t in self.make_add_args(de) {
            let (coeff, d) = self.as_independent(&t, std::slice::from_ref(&g), None);
            let j = derivative_count(&d);
            if mini.is_none_or(|m| j < m) {
                mini = Some(j);
            }
            let rk = apply1(self, r, &self.add_(vec![k.clone(), self.int(j as i64)]));
            re = self.add_(vec![re, self.mul_(vec![coeff, rk])]);
        }
        if let Some(m) = mini.filter(|m| *m > 0) {
            re = self.subs(&re, k, &self.sub_(k, &self.int(m as i64)))?;
        }
        Ok(re)
    }
    fn fps_hyper_re(&self, de: &Expr, r: &FunctionHead, k: &Expr) -> Result<Expr> {
        let g =
            first_applied(de).ok_or_else(|| crate::Error::Key("pop from an empty set".into()))?;
        let x = crate::traverse::post_order(std::slice::from_ref(&g))
            .into_iter()
            .find(|n| matches!(n.node(), Node::Symbol(_)))
            .ok_or_else(|| crate::Error::Key("pop from an empty set".into()))?;
        let mut re = self.zero();
        let mut mini: Option<Expr> = None;
        for t in self.make_add_args(&self.expand(de)?) {
            let (coeff, d) = self.as_independent(&t, std::slice::from_ref(&g), None);
            let (c, v) = self.as_independent(&coeff, std::slice::from_ref(&x), None);
            let l = self.as_coeff_exponent(&v, &x)?.1;
            let j = derivative_count(&d) as i64;
            let rf = self.func_(
                Func::RisingFactorial,
                vec![
                    self.add_(vec![k.clone(), self.one(), self.neg_(&l)]),
                    self.int(j),
                ],
            );
            let rk = apply1(
                self,
                r,
                &self.add_(vec![k.clone(), self.int(j), self.neg_(&l)]),
            );
            re = self.add_(vec![re, self.mul_(vec![c, rf, rk])]);
            let jl = self.sub_(&self.int(j), &l);
            let smaller = match &mini {
                None => true,
                Some(m) => self.rel_truth(&self.relational(Compound::StrictLessThan, &jl, m)?)?,
            };
            if smaller {
                mini = Some(jl);
            }
        }
        let mini = mini.unwrap_or_else(|| self.zero());
        re = self.subs(&re, k, &self.sub_(k, &mini))?;
        let m = self.wild("m", &[], vec![], vec![])?;
        let pat = apply1(self, r, &self.add_(vec![k.clone(), m]));
        Ok(match self.collect(&re, &[pat], true, Some(false))? {
            Ok(e) => e,
            Err(_) => re,
        })
    }
    fn fps_solve_de(
        &self,
        f: &Expr,
        x: &Expr,
        de: &Expr,
        order: usize,
        g: &FunctionHead,
        k: &Expr,
    ) -> Result<Option<FpsSolution>> {
        let mut syms: Vec<Expr> = self
            .free_symbols(de)
            .into_iter()
            .filter(|s| s != x)
            .collect();
        crate::order::ordered(&mut syms);
        let re = if syms.is_empty() {
            self.fps_hyper_re(de, g, k)?
        } else {
            self.fps_transform_de_re(de, g, k, order, &syms)?
        };
        let only_k = self.free_symbols(&re).iter().all(|s| s == k);
        if only_k {
            if let Some(sol) = self.fps_solve_hyper_re(f, x, &re, g, k)? {
                return Ok(Some(sol));
            }
        }
        let mut de = de.clone();
        if !syms.is_empty() {
            de = self.fps_transform_explike_de(&de, g, x, order, &syms)?;
        }
        if self.free_symbols(&de).iter().all(|s| s == x) {
            if let Some(sol) = self.fps_solve_explike_de(f, x, &de, g, k)? {
                return Ok(Some(sol));
            }
        }
        Ok(None)
    }
    fn fps_hyper_algorithm(
        &self,
        f: &Expr,
        x: &Expr,
        k: &Expr,
        order: usize,
    ) -> Result<Option<FpsSolution>> {
        let g = FunctionHead::undefined("g", &[])?;
        let mut des = vec![];
        let mut st = self.fps_simple_de(f, x, &g, order);
        while let Some((de, i)) = self.fps_simple_de_next(&mut st)? {
            if let Some(sol) = self.fps_solve_de(f, x, &de, i, &g, k)?
                && self.fps_agrees(f, x, k, &sol)?
            {
                return Ok(Some(sol));
            }
            if self.free_symbols(&de).iter().all(|s| s == x) {
                des.push(de);
            }
        }
        for de in des {
            if let Some(sol) = self.fps_solve_simple(f, x, &de, &g, k)?
                && self.fps_agrees(f, x, k, &sol)?
            {
                return Ok(Some(sol));
            }
        }
        Ok(None)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait FormalHyperContextInternal {
    /// `Derivative(g(x), (x, i))` (`g(x)` for `i = 0`).
    fn gdiff(&self, g: &FunctionHead, x: &Expr, i: usize) -> Result<Expr>;
    /// `f.diff(x, i)`.
    fn fps_diff(&self, f: &Expr, x: &Expr, i: usize) -> Result<Expr>;
    /// `e.as_coeff_mul(Derivative)[1][0]`: the first factor with a
    /// derivative.
    fn derivative_factor(&self, e: &Expr) -> Result<Expr>;
    /// `dict(zip(syms, (i for s in linsolve(eqs, syms) for i in s)))`.
    fn linsolve_dict(&self, eqs: &[Expr], syms: &[Expr]) -> Result<Vec<(Expr, Expr)>>;
    /// `_solve_hyper_RE(f, x, RE, g, k)`: a two-term recurrence solved as
    /// a hypergeometric one.
    fn fps_solve_hyper_re(
        &self,
        f: &Expr,
        x: &Expr,
        re: &Expr,
        g: &FunctionHead,
        k: &Expr,
    ) -> Result<Option<FpsSolution>>;
    /// `_solve_explike_DE(f, x, DE, g, k)`: a DE with constant
    /// coefficients, by `rsolve`.
    fn fps_solve_explike_de(
        &self,
        f: &Expr,
        x: &Expr,
        de: &Expr,
        g: &FunctionHead,
        k: &Expr,
    ) -> Result<Option<FpsSolution>>;
    /// `_solve_simple(f, x, DE, g, k)`: the hypergeometric recurrence by
    /// plain `rsolve`.
    fn fps_solve_simple(
        &self,
        f: &Expr,
        x: &Expr,
        de: &Expr,
        g: &FunctionHead,
        k: &Expr,
    ) -> Result<Option<FpsSolution>>;
    /// How many initial values the recurrence `re` for `g` takes: its order,
    /// and at least one for each term.
    fn fps_initial_values(&self, re: &Expr, g: &FunctionHead) -> usize;
    /// Whether the solution `s` of a recurrence has no undetermined constant:
    /// no symbol but `k` and those of `f`.
    fn only_new_symbol(&self, s: &Expr, f: &Expr, k: &Expr) -> bool;
    /// `t.as_independent(g)` for a function class `g`: the factors (or
    /// terms) without an application of `g`, and the rest.
    fn as_independent_head(&self, t: &Expr, g: &FunctionHead) -> (Expr, Expr);
    /// `_transform_explike_DE(DE, g, x, order, syms)`.
    fn fps_transform_explike_de(
        &self,
        de: &Expr,
        g: &FunctionHead,
        x: &Expr,
        order: usize,
        syms: &[Expr],
    ) -> Result<Expr>;
    /// `_transform_DE_RE(DE, g, k, order, syms)`.
    fn fps_transform_de_re(
        &self,
        de: &Expr,
        g: &FunctionHead,
        k: &Expr,
        order: usize,
        syms: &[Expr],
    ) -> Result<Expr>;
    /// `e.as_coeff_mul(g)[1][0]` for a function class `g`.
    fn first_factor_with_head(&self, e: &Expr, g: &FunctionHead) -> Result<Expr>;
}

impl FormalHyperContextInternal for crate::Context {
    fn gdiff(&self, g: &FunctionHead, x: &Expr, i: usize) -> Result<Expr> {
        let gx = apply1(self, g, x);
        if i == 0 {
            return Ok(gx);
        }
        self.derivative(&gx, &[(x.clone(), self.int(i as i64))], true)
    }
    fn fps_diff(&self, f: &Expr, x: &Expr, i: usize) -> Result<Expr> {
        if i == 0 {
            return Ok(f.clone());
        }
        self.derivative(f, &[(x.clone(), self.int(i as i64))], true)
    }
    fn derivative_factor(&self, e: &Expr) -> Result<Expr> {
        let has_d = |t: &Expr| {
            crate::traverse::post_order(std::slice::from_ref(t))
                .iter()
                .any(|n| matches!(n.node(), Node::Compound(Compound::Derivative, _)))
        };
        let factors = match e.node() {
            Node::Mul(_) => crate::order::sympy_args(e),
            _ => vec![e.clone()],
        };
        factors
            .into_iter()
            .find(has_d)
            .ok_or_else(|| crate::Error::Index("tuple index out of range".into()))
    }
    fn linsolve_dict(&self, eqs: &[Expr], syms: &[Expr]) -> Result<Vec<(Expr, Expr)>> {
        let sol = crate::ext::solve::linsolve_eqs(self, eqs, syms)?;
        Ok(match sol {
            Some(vals) => syms.iter().cloned().zip(vals).collect(),
            None => vec![],
        })
    }
    fn fps_solve_hyper_re(
        &self,
        f: &Expr,
        x: &Expr,
        re: &Expr,
        g: &FunctionHead,
        k: &Expr,
    ) -> Result<Option<FpsSolution>> {
        let terms = self.make_add_args(re);
        if terms.len() != 2 {
            return Ok(None);
        }
        let mut gs: Vec<Expr> = vec![];
        for n in crate::traverse::post_order(std::slice::from_ref(re)) {
            if matches!(n.node(), Node::Apply(h, _) if h == g) && !gs.contains(&n) {
                gs.push(n);
            }
        }
        if gs.len() != 2 {
            return Ok(None);
        }
        let mut p = self.expr_coeff(re, &gs[0]);
        let mut q = self.expr_coeff(re, &gs[1]);
        let mut m = self.sub_(&gs[1].args()[0], &gs[0].args()[0]);
        if self.rel_truth(&self.relational(Compound::StrictLessThan, &m, &self.zero())?)? {
            std::mem::swap(&mut p, &mut q);
            m = self.neg_(&m);
        }
        let Some(m) = m
            .as_number()
            .and_then(|n| n.as_integer())
            .and_then(|i| i.to_i64())
        else {
            return Ok(None);
        };
        self.fps_rsolve_hypergeometric(f, x, &p, &q, k, m)
    }
    fn fps_solve_explike_de(
        &self,
        f: &Expr,
        x: &Expr,
        de: &Expr,
        g: &FunctionHead,
        k: &Expr,
    ) -> Result<Option<FpsSolution>> {
        for t in self.make_add_args(de) {
            let (coeff, _) = self.as_independent_head(&t, g);
            if !self.free_symbols(&coeff).is_empty() {
                return Ok(None);
            }
        }
        let re = self.fps_exp_re(de, g, k)?;
        let mut init = vec![];
        let original = f;
        let mut f = f.clone();
        for i in 0..self.fps_initial_values(&re, g) {
            if i > 0 {
                f = self.diff1(&f, x)?;
            }
            let gi = apply1(self, g, &self.int(i as i64));
            let v = self.limit(&f, x, &self.zero(), "+")?;
            if special_illegal(&v) {
                return Ok(None);
            }
            init.push((gi, v));
        }
        if !matches!(k.node(), Node::Symbol(_)) {
            // `rsolve(RE, g(k), init)` reaches `roots(p, k)`.
            return Err(Error::Polynomial("generator must be a Symbol".into()));
        }
        let gk = apply1(self, g, k);
        let sol = crate::ext::solve::rsolve(self, &re, &gk, &init)?;
        Ok(match sol {
            Some(s) if crate::truthy(&s) && self.only_new_symbol(&s, original, k) => {
                let fact = self.func_(Func::Factorial, vec![k.clone()]);
                Some((self.div_(&s, &fact), self.zero(), self.zero()))
            }
            _ => None,
        })
    }
    fn fps_solve_simple(
        &self,
        f: &Expr,
        x: &Expr,
        de: &Expr,
        g: &FunctionHead,
        k: &Expr,
    ) -> Result<Option<FpsSolution>> {
        let re = self.fps_hyper_re(de, g, k)?;
        let mut init = vec![];
        let original = f;
        let mut f = f.clone();
        for i in 0..self.fps_initial_values(&re, g) {
            if i > 0 {
                f = self.diff1(&f, x)?;
            }
            let gi = apply1(self, g, &self.int(i as i64));
            let fact = self.func_(Func::Factorial, vec![self.int(i as i64)]);
            let v = self.div_(&self.limit(&f, x, &self.zero(), "+")?, &fact);
            if special_illegal(&v) {
                return Ok(None);
            }
            init.push((gi, v));
        }
        let gk = apply1(self, g, k);
        let sol = crate::ext::solve::rsolve(self, &re, &gk, &init)?;
        Ok(match sol {
            Some(s) if crate::truthy(&s) && self.only_new_symbol(&s, original, k) => {
                Some((s, self.zero(), self.zero()))
            }
            _ => None,
        })
    }
    fn fps_initial_values(&self, re: &Expr, g: &FunctionHead) -> usize {
        let mut shifts: Vec<i64> = vec![];
        for n in crate::traverse::post_order(std::slice::from_ref(re)) {
            if let Node::Apply(h, a) = n.node()
                && h == g
                && let Some(shift) = self
                    .as_coeff_add_number(&a[0])
                    .0
                    .as_number()
                    .and_then(|v| v.as_integer())
                    .and_then(|i| i.to_i64())
            {
                shifts.push(shift);
            }
        }
        let order = match (shifts.iter().min(), shifts.iter().max()) {
            (Some(low), Some(high)) => (high - low) as usize,
            _ => 0,
        };
        order.max(self.make_add_args(re).len())
    }
    fn only_new_symbol(&self, s: &Expr, f: &Expr, k: &Expr) -> bool {
        let known = self.free_symbols(f);
        self.free_symbols(s)
            .iter()
            .all(|n| n == k || known.contains(n))
    }
    fn as_independent_head(&self, t: &Expr, g: &FunctionHead) -> (Expr, Expr) {
        let want_add = matches!(t.node(), Node::Add(_));
        let args = match t.node() {
            Node::Add(_) | Node::Mul(_) => crate::order::sympy_args(t),
            _ => {
                return if has_head(t, g) {
                    (if want_add { self.zero() } else { self.one() }, t.clone())
                } else {
                    (t.clone(), if want_add { self.zero() } else { self.one() })
                };
            }
        };
        let (dep, ind): (Vec<Expr>, Vec<Expr>) = args.into_iter().partition(|a| has_head(a, g));
        if want_add {
            (self.add_(ind), self.add_(dep))
        } else {
            (self.mul_(ind), self.mul_(dep))
        }
    }
    fn fps_transform_explike_de(
        &self,
        de: &Expr,
        g: &FunctionHead,
        x: &Expr,
        order: usize,
        syms: &[Expr],
    ) -> Result<Expr> {
        let mut de = de.clone();
        let mut eq = vec![];
        let highest = self.expr_coeff(&de, &self.gdiff(g, x, order)?);
        for i in 0..order {
            let c = self.expr_coeff(&de, &self.gdiff(g, x, i)?);
            let c = self.expand(&self.div_(&c, &highest))?;
            let c = match self.collect(&c, std::slice::from_ref(x), true, None)? {
                Ok(e) => e,
                Err(_) => c,
            };
            eq.extend(self.make_add_args(&c));
        }
        let mut temp = vec![];
        let mut broke = false;
        for e in &eq {
            if has(e, x) {
                broke = true;
                break;
            } else if crate::traverse::post_order(std::slice::from_ref(e))
                .iter()
                .any(|n| matches!(n.node(), Node::Symbol(_)))
            {
                temp.push(e.clone());
            }
        }
        if !broke {
            eq = temp;
        }
        if !eq.is_empty() {
            let sol = self.linsolve_dict(&eq, syms)?;
            if !sol.is_empty() {
                de = self.subs_dict(&de, &sol)?;
                de = self.derivative_factor(&self.factor(&de, &[])?)?;
                let dg = self.gdiff(g, x, 1)?;
                de = match self.collect(&de, std::slice::from_ref(&dg), true, None)? {
                    Ok(e) => e,
                    Err(_) => de,
                };
            }
        }
        Ok(de)
    }
    fn fps_transform_de_re(
        &self,
        de: &Expr,
        g: &FunctionHead,
        k: &Expr,
        order: usize,
        syms: &[Expr],
    ) -> Result<Expr> {
        let mut re = self.fps_hyper_re(de, g, k)?;
        let eq: Vec<Expr> = (1..order)
            .map(|i| {
                let gi = apply1(self, g, &self.add_(vec![k.clone(), self.int(i as i64)]));
                self.expr_coeff(&re, &gi)
            })
            .collect();
        let sol = self.linsolve_dict(&eq, syms)?;
        if !sol.is_empty() {
            let m = self.wild("m", &[], vec![], vec![])?;
            re = self.subs_dict(&re, &sol)?;
            let num = self.as_numer_denom(&self.factor(&re, &[])?).0;
            let pat = apply1(self, g, &self.add_(vec![k.clone(), m]));
            re = match self.collect(&num, &[pat], true, Some(false))? {
                Ok(e) => e,
                Err(_) => num,
            };
            re = self.first_factor_with_head(&re, g)?;
            for i in 0..order {
                let gi = apply1(self, g, &self.add_(vec![k.clone(), self.int(i as i64)]));
                if crate::truthy(&self.expr_coeff(&re, &gi)) && i > 0 {
                    re = self.subs(&re, k, &self.sub_(k, &self.int(i as i64)))?;
                    break;
                }
            }
        }
        Ok(re)
    }
    fn first_factor_with_head(&self, e: &Expr, g: &FunctionHead) -> Result<Expr> {
        let factors = match e.node() {
            Node::Mul(_) => crate::order::sympy_args(e),
            _ => vec![e.clone()],
        };
        factors
            .into_iter()
            .find(|f| has_head(f, g))
            .ok_or_else(|| crate::Error::Index("tuple index out of range".into()))
    }
}
