//! Gosper's algorithm (`sympy/concrete/gosper.py`) with `hypersimp` and
//! `hypersimilar` from `sympy/simplify/simplify.py`.
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use bela_polys::densebasic as db;
use bela_polys::domain::Coef;

use crate::error::{Error, Result};
use crate::expr::{Expr, Func, Node};
use crate::number::Number;
use crate::rewrite::Target;
use crate::traverse::post_order;

use crate::build::predicates::ExprKind;
use crate::build::summation_support::{is_nan, unsupported};
use crate::poly::{Poly, dom_coef_to_expr, poly_err};

/// Gaussian elimination over a field, in the order of the unknowns: the
/// pivot unknowns of the reduced system, with the free unknowns zero, or
/// `None` if the system is inconsistent. Each row is the coefficients
/// followed by the right-hand side.
fn solve_linear(
    rows: &[Vec<Coef>],
    nvars: usize,
    k: &bela_polys::domain::Dom,
) -> Result<Option<Vec<Coef>>> {
    let mut m: Vec<Vec<Coef>> = rows.to_vec();
    let mut pivots: Vec<(usize, usize)> = Vec::new();
    let mut r = 0;
    for col in 0..nvars {
        let Some(p) = (r..m.len()).find(|&i| !m[i][col].is_zero()) else {
            continue;
        };
        m.swap(r, p);
        let inv = k.exquo(&k.one(), &m[r][col]).map_err(poly_err)?;
        for x in m[r].iter_mut() {
            *x = k.mul(x, &inv);
        }
        for i in 0..m.len() {
            if i != r && !m[i][col].is_zero() {
                let fac = m[i][col].clone();
                let pivot_row = m[r].clone();
                for (x, p) in m[i].iter_mut().zip(&pivot_row) {
                    let t = k.mul(&fac, p);
                    *x = k.sub(x, &t);
                }
            }
        }
        pivots.push((r, col));
        r += 1;
        if r == m.len() {
            break;
        }
    }
    // Inconsistent: a zero row with a nonzero right-hand side.
    for row in &m[r..] {
        if !row[nvars].is_zero() && row[..nvars].iter().all(Coef::is_zero) {
            return Ok(None);
        }
    }
    let mut sol = vec![k.zero(); nvars];
    for (row, col) in pivots {
        sol[col] = m[row][nvars].clone();
    }
    Ok(Some(sol))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait GosperContext {
    /// `poly_hypersimp(f, k)`: the simplified consecutive term ratio
    /// `f(k + 1)/f(k)` if it is a rational function of `k`, else `None`.
    fn poly_hypersimp(&self, f: &Expr, k: &Expr) -> Result<Option<Expr>>;
    /// `poly_hypersimilar(f, g, k)`: whether `f/g` is a rational function of
    /// `k`.
    fn poly_hypersimilar(&self, f: &Expr, g: &Expr, k: &Expr) -> Result<bool>;
    /// `gosper_normal(f, g, n)`: `(Z*A, B, C)` with `f/g = Z*A(n)*C(n+1) /
    /// (B(n)*C(n))`.
    fn gosper_normal(&self, f: &Expr, g: &Expr, n: &Expr) -> Result<(Poly, Poly, Poly)>;
    /// Gosper normalization of an already unified polynomial pair, retaining
    /// the caller's coefficient domain.
    fn gosper_normal_polys(&self, p: Poly, q: Poly, n: &Expr) -> Result<(Poly, Poly, Poly)>;
    /// `gosper_term(f, n)`: a hypergeometric `g` with `g(n+1) - g(n) =
    /// f(n)`... as `B(n)*x(n)/C(n)`, the factor of `f` (`None` if `f` is
    /// not Gosper-summable).
    fn gosper_term(&self, f: &Expr, n: &Expr) -> Result<Option<Expr>>;
    /// Gosper's antidifference multiplier from a supplied exact rational shift
    /// ratio, with bounds on input degree, dispersion and solution degree.
    fn gosper_bounded_ratio(&self, ratio: &Expr, n: &Expr) -> Result<Option<Expr>>;
    /// `gosper_sum(f, (k, a, b))`.
    fn gosper_sum(&self, f: &Expr, k: &Expr, a: &Expr, b: &Expr) -> Result<Option<Expr>>;
    /// `gosper_sum(f, k)`: the indefinite sum `f*g`.
    fn gosper_sum_indefinite(&self, f: &Expr, k: &Expr) -> Result<Option<Expr>>;
}

impl GosperContext for crate::Context {
    fn poly_hypersimp(&self, f: &Expr, k: &Expr) -> Result<Option<Expr>> {
        self.check_all([f, k])?;
        let k1 = self.add_(vec![k.clone(), self.one()]);
        let mut g = self.div_(&self.subs_(f, k, &k1)?, f);
        g = self.rewrite(&g, Target::Gamma { piecewise: true })?;
        if post_order(std::slice::from_ref(&g))
            .iter()
            .any(|n| matches!(n.node(), Node::Func(Func::Piecewise, _)))
        {
            g = self.piecewise_fold(&g, Some(true))?;
            match g.node() {
                Node::Func(Func::Piecewise, a) => g = a[a.len() - 1].args()[0].clone(),
                _ => return Err(unsupported("hypersimp of a folded non-Piecewise")),
            }
        }
        g = self.expand_func(&g, true)?;
        g = self.powsimp(&g, true, crate::build::power_options::Combine::Exp, false);
        if self.is_expr_kind(&g, std::slice::from_ref(k), ExprKind::RationalFunction) == Some(true)
        {
            let opts = crate::build::simplify_settings::SimplifyOpts {
                ratio: None,
                ..Default::default()
            };
            return Ok(Some(self.simplify(&g, opts)?));
        }
        Ok(None)
    }
    fn poly_hypersimilar(&self, f: &Expr, g: &Expr, k: &Expr) -> Result<bool> {
        self.check_all([f, g, k])?;
        let h = self.rewrite(&self.div_(f, g), Target::Gamma { piecewise: true })?;
        let h = self.expand_func(&h, true)?;
        Ok(
            self.is_expr_kind(&h, std::slice::from_ref(k), ExprKind::RationalFunction)
                == Some(true),
        )
    }
    fn gosper_normal(&self, f: &Expr, g: &Expr, n: &Expr) -> Result<(Poly, Poly, Poly)> {
        self.check_all([f, g, n])?;
        let (p, q) = self.field_polys(f, g, n)?;
        self.gosper_normal_polys(p, q, n)
    }
    fn gosper_normal_polys(&self, p: Poly, q: Poly, n: &Expr) -> Result<(Poly, Poly, Poly)> {
        self.normalize_ratio(p, q, n, false)
    }
    fn gosper_term(&self, f: &Expr, n: &Expr) -> Result<Option<Expr>> {
        self.check_all([f, n])?;
        let Some(r) = self.poly_hypersimp(f, n)? else {
            return Ok(None);
        };
        let (p, q) = self.as_numer_denom(&r);
        let (a, b, c) = self.gosper_normal(&p, &q, n)?;
        self.gosper_from_normal(a, b, c, n, false)
    }
    fn gosper_bounded_ratio(&self, ratio: &Expr, n: &Expr) -> Result<Option<Expr>> {
        self.check_all([ratio, n])?;
        let (p, q) = self.as_numer_denom(ratio);
        let (p, q) = self.field_polys(&p, &q, n)?;
        if p.dom != bela_polys::domain::Dom::QQ
            || q.dom != p.dom
            || [&p, &q].iter().any(|p| {
                self.poly_degree(p, 0)
                    .is_none_or(|d| !(0..=12).contains(&d))
            })
        {
            return Err(unsupported(
                "ratio outside the exact univariate degree budget",
            ));
        }
        let (a, b, c) = self.normalize_ratio(p, q, n, true)?;
        self.gosper_from_normal(a, b, c, n, true)
    }
    fn gosper_sum(&self, f: &Expr, k: &Expr, a: &Expr, b: &Expr) -> Result<Option<Expr>> {
        self.check_all([f, k, a, b])?;
        let Some(g) = self.gosper_term(f, k)? else {
            return Ok(None);
        };
        let g1 = self.add_(vec![g.clone(), self.one()]);
        let hi = self.subs_(&self.mul_(vec![f.clone(), g1.clone()]), k, b)?;
        let lo = self.subs_(&self.mul_(vec![f.clone(), g.clone()]), k, a)?;
        let mut result = self.sub_(&hi, &lo);
        if is_nan(&result) {
            let hi = self.mul_(vec![f.clone(), g1]);
            let lo = self.mul_(vec![f.clone(), g]);
            let lims = self
                .limit(&hi, k, b, "+")
                .and_then(|h| Ok(self.sub_(&h, &self.limit(&lo, k, a, "+")?)));
            result = match lims {
                Ok(r) => r,
                Err(Error::NotImplemented(_)) => return Ok(None),
                Err(e) => return Err(e),
            };
        }
        Ok(Some(self.factor(&result, &[])?))
    }
    fn gosper_sum_indefinite(&self, f: &Expr, k: &Expr) -> Result<Option<Expr>> {
        self.check_all([f, k])?;
        let Some(g) = self.gosper_term(f, k)? else {
            return Ok(None);
        };
        Ok(Some(self.factor(&self.mul_(vec![f.clone(), g]), &[])?))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait GosperContextInternal {
    fn normalize_ratio(
        &self,
        p: Poly,
        q: Poly,
        n: &Expr,
        bounded: bool,
    ) -> Result<(Poly, Poly, Poly)>;
    fn gosper_from_normal(
        &self,
        a: Poly,
        b: Poly,
        c: Poly,
        n: &Expr,
        bounded: bool,
    ) -> Result<Option<Expr>>;

    /// `f` and `g` as polynomials in `n`, as `parallel_poly_from_expr((f,
    /// g), n, field=True, extension=True)` builds them.
    fn field_polys(&self, f: &Expr, g: &Expr, n: &Expr) -> Result<(Poly, Poly)>;
    /// The integer roots of `r`, a polynomial in `h` over a field: the
    /// integer `ground_roots` (the roots of its linear factors). The
    /// coefficients are cleared of denominators and split by the other
    /// generators, whose polynomials in `h` must all vanish.
    fn integer_roots(&self, r: &Poly, h: &Expr) -> Result<Vec<i64>>;
    /// The integer roots of the linear factors of the univariate `g`.
    fn linear_factor_integer_roots(&self, g: &Poly) -> Result<Vec<i64>>;
    /// `Poly(e, *gens, domain=like.dom)`.
    fn poly_with_dom(&self, e: &Expr, gens: &[Expr], like: &Poly) -> Result<Poly>;
}

impl GosperContextInternal for crate::Context {
    fn normalize_ratio(
        &self,
        p: Poly,
        q: Poly,
        n: &Expr,
        bounded: bool,
    ) -> Result<(Poly, Poly, Poly)> {
        self.check_owned(n)?;
        let (a, mut am) = (self.poly_lc(&p), self.poly_monic(&p)?);
        let (b, mut bm) = (self.poly_lc(&q), self.poly_monic(&q)?);
        let z = self.div_(&a, &b);
        let mut c = self.poly_ground_op(&self.poly_sub(&am, &am)?, "add", &self.one())?;
        // R = A.resultant(B.compose(n + h)): its nonnegative integer roots.
        let h = self.dummy(Some("h"), &[], None)?;
        let nh = [n.clone(), h.clone()];
        let d = self.poly_with_dom(&self.add_(vec![n.clone(), h.clone()]), &nh, &am)?;
        // The square-free parts have the same common roots, and their resultant
        // doesn't grow with the multiplicities.
        let (a1, b1) = match (self.poly_sqf_part(&am), self.poly_sqf_part(&bm)) {
            (Ok(a1), Ok(b1)) if am.dom.is_exact() && bm.dom.is_exact() => (a1, b1),
            _ => (am.clone(), bm.clone()),
        };
        let b2 = self.poly_compose(&b1, &d)?;
        let mut roots: Vec<i64> = Vec::new();
        if let Ok(r) = self.poly_resultant(&a1, &b2)? {
            let r = self.poly_with_gens(&r, vec![h.clone()]);
            for v in self.integer_roots(&r, &h)? {
                if v >= 0 {
                    roots.push(v);
                }
            }
        }
        roots.sort_unstable();
        roots.dedup();
        if bounded && roots.iter().any(|&i| i > 24) {
            return Err(unsupported("dispersion exceeds the bounded Gosper budget"));
        }
        for i in roots {
            let d = self.poly_gcd2(&am, &self.poly_shift(&bm, &self.int(i))?)?;
            am = self.poly_quo(&am, &d)?;
            bm = self.poly_quo(&bm, &self.poly_shift(&d, &self.int(-i))?)?;
            for j in 1..=i {
                c = self.poly_mul2(&c, &self.poly_shift(&d, &self.int(-j))?)?;
                if bounded && self.poly_degree(&c, 0).is_some_and(|d| d > 24) {
                    return Err(unsupported("normal form exceeds the bounded Gosper budget"));
                }
            }
        }
        let am = self.poly_ground_op(&am, "mul", &z)?;
        Ok((am, bm, c))
    }
    fn gosper_from_normal(
        &self,
        a: Poly,
        b: Poly,
        c: Poly,
        n: &Expr,
        bounded: bool,
    ) -> Result<Option<Expr>> {
        let b = self.poly_shift(&b, &self.int(-1))?;
        let deg = |x: &Poly| self.poly_degree(x, 0).unwrap_or(i64::MIN);
        let (nn, m, k) = (deg(&a), deg(&b), deg(&c));
        let mut ds: Vec<Expr> = if nn != m || self.poly_lc(&a) != self.poly_lc(&b) {
            vec![self.int(k - nn.max(m))]
        } else if nn == 0 {
            vec![self.int(k - nn + 1), self.zero()]
        } else {
            let nth = |x: &Poly| self.poly_nth(x, &[(nn - 1) as usize]);
            vec![
                self.int(k - nn + 1),
                self.div_(&self.sub_(&nth(&b), &nth(&a)), &self.poly_lc(&a)),
            ]
        };
        ds.retain(|d| matches!(d.as_number(), Some(Number::Integer(v)) if !v.is_negative()));
        let Some(d) = ds
            .iter()
            .filter_map(|d| match d.as_number() {
                Some(Number::Integer(v)) => v.to_i64(),
                _ => None,
            })
            .max()
        else {
            return Ok(None);
        };
        let d = usize::try_from(d).map_err(|_| unsupported("a huge degree"))?;
        if bounded && d > 24 {
            return Err(unsupported("solution exceeds the bounded Gosper degree"));
        }
        // Solve A*x(n+1) - B*x(n) = C for x = c_0*n**d + ... + c_d.
        let dom = a.dom.clone();
        let (a, b) = self.poly_unify(&a, &b)?;
        let (a, c) = self.poly_unify(&a, &c)?;
        let (b, c) = self.poly_unify(&b, &c)?;
        let dom = if a.dom == dom { dom } else { a.dom.clone() };
        let coeffs_of = |p: &Poly| -> Vec<(usize, Coef)> {
            db::dmp_to_dict(&p.rep, 0)
                .into_iter()
                .map(|(m, c)| (m[0], c))
                .collect()
        };
        let mut cols: Vec<Vec<(usize, Coef)>> = Vec::new();
        // `Poly(coeffs, n)` builds the monomials from the coefficient list,
        // so they stay monomials when `n` is not a symbol (`n**e` would
        // evaluate for a number).
        let g = if n.is_number() {
            self.dummy(None, &[], None)?
        } else {
            n.clone()
        };
        for j in 0..=d {
            let e = (d - j) as i64;
            let mut xn =
                self.poly_with_dom(&self.pow_(&g, &self.int(e)), std::slice::from_ref(&g), &a)?;
            xn.gens = vec![n.clone()];
            let xn1 = self.poly_shift(&xn, &self.one())?;
            let col = self.poly_sub(&self.poly_mul2(&a, &xn1)?, &self.poly_mul2(&b, &xn)?)?;
            cols.push(coeffs_of(&col));
        }
        let rhs = coeffs_of(&c);
        let maxdeg = cols
            .iter()
            .chain(std::iter::once(&rhs))
            .flat_map(|c| c.iter().map(|(k, _)| *k))
            .max()
            .unwrap_or(0);
        let get = |v: &[(usize, Coef)], k: usize| -> Coef {
            v.iter()
                .find(|(m, _)| *m == k)
                .map(|(_, c)| c.clone())
                .unwrap_or_else(|| dom.zero())
        };
        // Rows: one equation per power of n (highest first).
        let mut rows: Vec<Vec<Coef>> = Vec::new();
        for kk in (0..=maxdeg).rev() {
            let mut row: Vec<Coef> = cols.iter().map(|col| get(col, kk)).collect();
            row.push(get(&rhs, kk));
            if row[..=d].iter().all(Coef::is_zero) {
                // `solve` drops an equation free of the unknowns unless it
                // is a nonzero number, which makes the system inconsistent.
                let c = dom_coef_to_expr(self, &row[d + 1], &dom);
                if !row[d + 1].is_zero() && crate::assume::is_number(&c) {
                    return Ok(None);
                }
                continue;
            }
            rows.push(row);
        }
        let Some(sol) = solve_linear(&rows, d + 1, &dom)? else {
            return Ok(None);
        };
        let mut terms = Vec::new();
        for (j, v) in sol.iter().enumerate() {
            if !v.is_zero() {
                let e = (d - j) as i64;
                terms.push(self.mul_(vec![
                    dom_coef_to_expr(self, v, &dom),
                    self.pow_(n, &self.int(e)),
                ]));
            }
        }
        let x = self.add_(terms);
        if x.is_zero() {
            return Ok(None);
        }
        let bx = self.mul_(vec![self.poly_as_expr(&b), x]);
        Ok(Some(self.div_(&bx, &self.poly_as_expr(&c))))
    }
    fn field_polys(&self, f: &Expr, g: &Expr, n: &Expr) -> Result<(Poly, Poly)> {
        let opts = crate::options::PolyOpts {
            field: true,
            extension: true,
            ..crate::options::PolyOpts::with_gens(std::slice::from_ref(n))
        };
        match self.parallel_poly_from_expr_opts(&[f.clone(), g.clone()], &opts)? {
            Ok(mut ps) if ps.len() == 2 => {
                let q = ps.pop().expect("two polys");
                Ok((ps.pop().expect("two polys"), q))
            }
            _ => Err(unsupported("gosper_normal of a non-polynomial")),
        }
    }
    fn integer_roots(&self, r: &Poly, h: &Expr) -> Result<Vec<i64>> {
        if !r.dom.is_exact() {
            // `ground_roots` over an inexact domain gives Floats, which are
            // not `is_Integer`, except the zero root `terms_gcd` splits off
            // (SymPy's `Zero`).
            let hi = r.gens.iter().position(|g| g == h);
            let terms = self.poly_terms(r);
            let constant = terms
                .iter()
                .any(|(m, c)| !c.is_zero() && hi.is_none_or(|i| m[i] == 0));
            return Ok(if constant || terms.is_empty() {
                vec![]
            } else {
                vec![0]
            });
        }
        if matches!(r.dom, bela_polys::domain::Dom::Alg(_)) && r.gens.len() == 1 {
            // over an algebraic field: the roots of its linear factors there
            return self.linear_factor_integer_roots(r);
        }
        let e = self.together_(&self.poly_as_expr(r));
        let (num, _) = self.as_numer_denom(&e);
        let p = match self.poly_from_expr(&num, &[])? {
            Ok(p) => p,
            Err(_) => return Ok(vec![]),
        };
        let Some(hi) = p.gens.iter().position(|g| g == h) else {
            return Ok(vec![]);
        };
        if matches!(p.dom, bela_polys::domain::Dom::Alg(_)) && p.gens.len() == 1 {
            return self.linear_factor_integer_roots(&p);
        }
        if !matches!(
            p.dom,
            bela_polys::domain::Dom::ZZ | bela_polys::domain::Dom::QQ
        ) {
            return Err(unsupported("gosper_normal over a composite domain"));
        }
        // Group the terms by the exponents of the other generators.
        let mut groups: Vec<(Vec<usize>, Vec<Expr>)> = Vec::new();
        for (m, c) in self.poly_terms(&p) {
            let key: Vec<usize> = m
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != hi)
                .map(|(_, v)| *v)
                .collect();
            let t = self.mul_(vec![c, self.pow_(h, &self.int(m[hi] as i64))]);
            match groups.iter_mut().find(|(k, _)| *k == key) {
                Some(g) => g.1.push(t),
                None => groups.push((key, vec![t])),
            }
        }
        let mut g: Option<Poly> = None;
        for (_, ts) in groups {
            let q = self.poly_new(&self.add_(ts), std::slice::from_ref(h), None)?;
            g = Some(match g {
                None => q,
                Some(g0) => self.poly_gcd2(&g0, &q)?,
            });
        }
        let Some(g) = g else { return Ok(vec![]) };
        self.linear_factor_integer_roots(&g)
    }
    fn linear_factor_integer_roots(&self, g: &Poly) -> Result<Vec<i64>> {
        let mut out = Vec::new();
        if self.poly_degree(g, 0).unwrap_or(0) < 1 {
            return Ok(out);
        }
        let (_, fl) = self.poly_factor_list(g)?;
        for (fac, _) in fl {
            if self.poly_degree(&fac, 0) == Some(1) {
                let cs = self.poly_all_coeffs(&fac)?;
                let root = self.neg_(&self.div_(&cs[1], &cs[0]));
                if let Some(Number::Integer(v)) = root.as_number() {
                    out.push(v.to_i64().ok_or_else(|| unsupported("a huge dispersion"))?);
                }
            }
        }
        Ok(out)
    }
    fn poly_with_dom(&self, e: &Expr, gens: &[Expr], like: &Poly) -> Result<Poly> {
        let p = match self.poly_from_expr(e, gens)? {
            Ok(p) => p,
            Err(_) => return Err(unsupported("gosper_normal of a non-polynomial")),
        };
        self.poly_set_domain(&p, &like.dom)
    }
}
