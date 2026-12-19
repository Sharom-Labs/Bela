use super::*;
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SummationsTelescopingContext {
    /// `telescopic_direct(L, R, n, (i, a, b))`.
    fn telescopic_direct(
        &self,
        l: &Expr,
        r: &Expr,
        n: i64,
        i: &Expr,
        a: &Expr,
        b: &Expr,
    ) -> Result<Expr>;
}

impl SummationsTelescopingContext for crate::Context {
    fn telescopic_direct(
        &self,
        l: &Expr,
        r: &Expr,
        n: i64,
        i: &Expr,
        a: &Expr,
        b: &Expr,
    ) -> Result<Expr> {
        let mut terms = Vec::new();
        for m in 0..n {
            let lm = self.subs_(l, i, &self.add_(vec![a.clone(), self.int(m)]))?;
            let rm = self.subs_(r, i, &self.sub_(b, &self.int(m)))?;
            terms.push(self.add_(vec![lm, rm]));
        }
        Ok(self.add_(terms))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SummationsTelescopingContextInternal {
    /// The solutions of `solve(e, v)` for a product of polynomial factors
    /// of degree at most two in `v`, sorted as SymPy sorts them.
    fn solve_univariate(&self, e: &Expr, v: &Expr) -> Result<Vec<Expr>>;
    /// `telescopic(L, R, (i, a, b))`.
    fn telescopic(&self, l: &Expr, r: &Expr, i: &Expr, a: &Expr, b: &Expr) -> Result<Option<Expr>>;
    /// The integers `m` for which `L(i + m) + R` may vanish identically:
    /// the integer roots of the leading coefficient (in `i`) of its
    /// numerator, a polynomial in `i` and `m`.
    fn telescope_candidates(&self, l: &Expr, r: &Expr, i: &Expr) -> Result<Vec<i64>>;
}

impl SummationsTelescopingContextInternal for crate::Context {
    fn solve_univariate(&self, e: &Expr, v: &Expr) -> Result<Vec<Expr>> {
        let mut sols: Vec<Expr> = Vec::new();
        let factors = match e.node() {
            Node::Mul(_) => sympy_args(e),
            _ => vec![e.clone()],
        };
        let keep = |r: &Expr| match v.node() {
            // check_assumptions(r, **v.assumptions0) is not False
            Node::Symbol(sym) => sym
                .assumptions()
                .iter()
                .all(|(f, val)| crate::assume::ask(r, *f) != Some(!val)),
            _ => true,
        };
        for fac in factors {
            let base = match fac.node() {
                Node::Pow([b, x]) if matches!(x.as_number(), Some(Number::Integer(k)) if !k.is_negative() && !k.is_zero()) => {
                    b.clone()
                }
                // `b**x = 0` (`x` free of `v`) inverts to `b = 0**(1/x)`
                Node::Pow([b, x])
                    if !self.free_symbols(x).contains(v)
                        && !matches!(x.as_number(), Some(Number::Integer(_))) =>
                {
                    let r = self.pow_(&self.zero(), &self.pow_(x, &self.int(-1)));
                    self.sub_(b, &r)
                }
                _ => fac.clone(),
            };
            if !self.free_symbols(&base).contains(v) {
                continue;
            }
            if self.is_expr_kind(
                &base,
                std::slice::from_ref(v),
                crate::build::predicates::ExprKind::Polynomial,
            ) != Some(true)
            {
                return Err(unsupported("solving a non-polynomial denominator"));
            }
            let p = self.poly_new(&base, std::slice::from_ref(v), None)?;
            if self.poly_degree(&p, 0).unwrap_or(0) > 2 {
                return Err(unsupported("solving a denominator of degree > 2"));
            }
            let raw = self.roots_poly(&p, bela_polytools::roots::RootsOpts::default(), true)?;
            for (r, _) in self.roots_merge(raw) {
                if keep(&r) && !sols.contains(&r) {
                    sols.push(r);
                }
            }
        }
        let mut keys = crate::order::SortKeys;
        sols.sort_by_cached_key(|s| keys.key(s));
        Ok(sols)
    }
    fn telescopic(&self, l: &Expr, r: &Expr, i: &Expr, a: &Expr, b: &Expr) -> Result<Option<Expr>> {
        if matches!(l.node(), Node::Add(_)) || matches!(r.node(), Node::Add(_)) {
            return Ok(None);
        }
        let identity = |s: &Expr| -> Result<bool> {
            let sh = self.subs_(l, i, &self.add_(vec![i.clone(), s.clone()]))?;
            let e = self.expand_(&self.add_(vec![sh, r.clone()]));
            Ok(facts(&e).zero() == Some(true))
        };
        let k = self.wild("k", &[], vec![], vec![])?;
        let pat = self.subs_(l, i, &self.add_(vec![i.clone(), k.clone()]))?;
        let mut s: Option<Expr> = None;
        if let Some(sol) = self.pattern_match(&self.neg_(r), &pat, false)? {
            if let Some((_, v)) = sol.0.iter().find(|(w, _)| *w == k) {
                if matches!(v.as_number(), Some(Number::Integer(_))) {
                    let sh = self.subs_(l, i, &self.add_(vec![i.clone(), v.clone()]))?;
                    if self.add_(vec![sh, r.clone()]).is_zero() {
                        s = Some(v.clone());
                    }
                }
            }
        }
        if s.is_none() {
            // `solve(L.subs(i, i + m) + R, m)`, keeping its integer
            // solutions that make the terms cancel.
            let ip = [i.clone()];
            let rational = |e: &Expr| {
                self.is_expr_kind(e, &ip, crate::build::predicates::ExprKind::RationalFunction)
                    == Some(true)
            };
            // (Only a symbol is a polynomial generator; `solve` of another
            // variable finds no integer shift here.)
            let symbol = matches!(i.node(), Node::Symbol(_));
            let cands: Vec<i64> = if symbol && rational(l) && rational(r) {
                self.telescope_candidates(l, r, i)?
            } else {
                let mut found = Vec::new();
                for c in -20i64..=20 {
                    if c != 0 && identity(&self.int(c))? {
                        found.push(c);
                    }
                }
                if !found.is_empty() {
                    return Err(unsupported("telescoping of non-rational terms"));
                }
                found
            };
            let mut good = Vec::new();
            for c in cands {
                if identity(&self.int(c))? {
                    good.push(c);
                }
            }
            if good.len() != 1 {
                return Ok(None);
            }
            s = Some(self.int(good[0]));
        }
        let s = s.expect("set above");
        let sv = match s.as_number() {
            Some(Number::Integer(v)) => v.to_i64().ok_or_else(|| unsupported("a huge shift"))?,
            _ => unreachable!(),
        };
        if sv < 0 {
            Ok(Some(self.telescopic_direct(r, l, -sv, i, a, b)?))
        } else if sv > 0 {
            Ok(Some(self.telescopic_direct(l, r, sv, i, a, b)?))
        } else {
            Ok(None)
        }
    }
    fn telescope_candidates(&self, l: &Expr, r: &Expr, i: &Expr) -> Result<Vec<i64>> {
        let m = self.dummy(Some("m"), &[], None)?;
        let sh = self.subs_(l, i, &self.add_(vec![i.clone(), m.clone()]))?;
        let e = self.together_(&self.add_(vec![sh, r.clone()]));
        let (num, _) = self.as_numer_denom(&e);
        if !self.free_symbols(&num).contains(&m) {
            return Ok(vec![]);
        }
        let p = match self.poly_from_expr(&num, &[i.clone(), m.clone()])? {
            Ok(p) => p,
            Err(_) => return Err(unsupported("telescoping candidates")),
        };
        // Group the terms by their power of i; take the highest.
        let terms = self.poly_terms(&p);
        let top = terms.iter().map(|(mo, _)| mo[0]).max().unwrap_or(0);
        let mut lc_terms = Vec::new();
        for (mo, c) in &terms {
            if mo[0] == top {
                lc_terms.push(self.mul_(vec![c.clone(), self.pow_(&m, &self.int(mo[1] as i64))]));
            }
        }
        let lc = self.add_(lc_terms);
        if !self.free_symbols(&lc).contains(&m) {
            return Ok(vec![]);
        }
        let q = self.poly_new(&lc, std::slice::from_ref(&m), None)?;
        let (_, fl) = self.poly_factor_list(&q)?;
        let mut out = Vec::new();
        for (fac, _) in fl {
            if self.poly_degree(&fac, 0) == Some(1) {
                let cs = self.poly_all_coeffs(&fac)?;
                let root = self.neg_(&self.div_(&cs[1], &cs[0]));
                if let Some(Number::Integer(v)) = root.as_number() {
                    if let Some(v) = v.to_i64() {
                        out.push(v);
                    }
                }
            }
        }
        out.sort_unstable();
        out.dedup();
        Ok(out)
    }
}
