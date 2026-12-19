//! `sympy.polys.polyfuncs`: `horner`, `interpolate`, `viete` and
//! `symmetrize`, with `specialpolys`' `interpolating_poly` and
//! `symmetric_poly`. The Python functions and the C API's `bela_call`
//! both run these.
#[allow(unused_imports)]
use crate::prelude::*;

use bela_polys::orderings::MonomialOrder;
use bela_polys::rings::{PolyRing, SPoly, symmetric_poly};

use crate::bridge::{expr_gen, poly_as_expr, sring_parts_opts};
use crate::error::{Error, Result};
use crate::expr::{Context, Expr};
use crate::number::Number;
use crate::options::PolyOpts;
use crate::poly::Poly;
use crate::poly::basic::is_poly_node;

/// `numbered_symbols(prefix, start=1)`'s first `n`.
fn numbered(c: &Context, prefix: &str, n: usize) -> Vec<Expr> {
    (1..=n).map(|i| c.symbol(&format!("{prefix}{i}"))).collect()
}

/// `symmetric_poly(n, *gens)` as an expression: the sum of the products of
/// the `n`-subsets of `gens` (`subsets`' order).
pub fn symmetric_poly_expr(c: &Context, n: usize, gens: &[Expr]) -> Result<Expr> {
    if n > gens.len() || gens.is_empty() {
        let shown: Vec<String> = gens.iter().map(crate::display::to_str).collect();
        return Err(Error::InvalidArgument(format!(
            "Cannot generate symmetric polynomial of order {n} for ({})",
            shown.join(", ")
        )));
    }
    if n == 0 {
        return Ok(c.one());
    }
    let mut terms = vec![];
    let mut idx: Vec<usize> = (0..n).collect();
    loop {
        terms.push(c.mul(idx.iter().map(|&i| gens[i].clone()))?);
        // The next combination, in itertools.combinations order.
        let Some(i) = (0..n).rev().find(|&i| idx[i] != i + gens.len() - n) else {
            break;
        };
        idx[i] += 1;
        for j in i + 1..n {
            idx[j] = idx[j - 1] + 1;
        }
    }
    c.add(terms)
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PolyfuncsContext {
    /// `horner(f, *gens, **args)`: `f` in Horner form. An expression
    /// without generators is returned (expanded, as `poly_from_expr` left
    /// it).
    fn horner(&self, f: &Expr, o: &PolyOpts) -> Result<Expr>;
    /// `interpolate(data, x)`: the polynomial through the points
    /// `(xs[i], ys[i])` (`xs` `None`: at `1, 2, ...`), at `x`.
    fn interpolate(&self, xs: Option<&[Expr]>, ys: &[Expr], x: &Expr) -> Result<Expr>;
    /// `interpolating_poly(n, x, X, Y)` of the first `n` points, `X` and
    /// `Y` each with whether it is named (`'x'` gives `x0, x1, ...`, not
    /// checked against `x`).
    fn interpolating_poly_checked(
        &self,
        n: usize,
        x: &Expr,
        xs: (&[Expr], bool),
        ys: (&[Expr], bool),
    ) -> Result<Expr>;
    /// `interpolating_poly`'s check: a symbolic `x` apart from the points
    /// that are not named (SymPy's `ValueError`).
    fn interpolating_poly_check(
        &self,
        x: &Expr,
        xs: (&[Expr], bool),
        ys: (&[Expr], bool),
    ) -> Result<()>;
    /// Lagrange's polynomial through `(xs[i], ys[i])`: the basis of all of
    /// `xs`, its terms `zip`ped with `ys` (which may be shorter).
    fn lagrange_terms(&self, x: &Expr, xs: &[Expr], ys: &[Expr]) -> Result<Expr>;
    /// `viete(f, roots)` of a univariate poly: `[(s_k(roots), (-1)**k *
    /// a_(n-k)/a_n)]`, the roots `r1, r2, ...` when not given.
    fn viete(&self, p: &Poly, roots: Option<&[Expr]>) -> Result<Vec<(Expr, Expr)>>;
    /// `symmetrize(F, *gens, **args)` of the expressions `fs`: each `(p,
    /// r)` with `p` symmetric (in the elementary symmetric polynomials
    /// `symbols`, `s1, s2, ...` by default; `formal`) and the rest `r`, and
    /// the `(symbol, polynomial)` pairs.
    #[allow(clippy::type_complexity)]
    fn symmetrize(
        &self,
        fs: &[Expr],
        o: &PolyOpts,
        symbols: Option<&[Expr]>,
        formal: bool,
    ) -> Result<(Vec<(Expr, Expr)>, Vec<(Expr, Expr)>)>;
}

impl PolyfuncsContext for crate::Context {
    fn horner(&self, f: &Expr, o: &PolyOpts) -> Result<Expr> {
        let p = if is_poly_node(f) {
            self.poly_of_node(f)?
        } else {
            match self.poly_from_expr_api(f, o)? {
                Some(p) => p,
                None => {
                    return if o.expand {
                        self.expand_raising(f)
                    } else {
                        Ok(f.clone())
                    };
                }
            }
        };
        self.horner_poly(&p, o)
    }
    fn interpolate(&self, xs: Option<&[Expr]>, ys: &[Expr], x: &Expr) -> Result<Expr> {
        let n = ys.len();
        let xs: Vec<Expr> = match xs {
            Some(xs) => {
                if let Some(i) = xs.iter().position(|xi| xi == x) {
                    return Ok(ys[i].clone());
                }
                xs.to_vec()
            }
            None => {
                if let Some(Number::Integer(i)) = x.as_number()
                    && let Some(i) = i.to_i64()
                    && (1..=n as i64).contains(&i)
                {
                    return Ok(ys[(i - 1) as usize].clone());
                }
                (1..=n as i64).map(|i| self.int(i)).collect()
            }
        };
        // `interpolating_poly(n, x, X, Y)` wants a symbolic `x` apart from
        // the data; otherwise a Dummy, substituted afterwards.
        let free = self.free_symbols(x);
        let clash = |es: &[Expr]| {
            es.iter()
                .any(|e| self.free_symbols(e).iter().any(|s| free.contains(s)))
        };
        if free.is_empty() || clash(&xs) || clash(ys) {
            let d = self.dummy(None, &[], None)?;
            let p = self.expand(&self.lagrange_terms(&d, &xs, ys)?)?;
            return self.subs(&p, &d, x);
        }
        self.expand(&self.lagrange_terms(x, &xs, ys)?)
    }
    fn interpolating_poly_checked(
        &self,
        n: usize,
        x: &Expr,
        xs: (&[Expr], bool),
        ys: (&[Expr], bool),
    ) -> Result<Expr> {
        self.interpolating_poly_check(x, xs, ys)?;
        self.lagrange_terms(x, &xs.0[..n], &ys.0[..n])
    }
    fn interpolating_poly_check(
        &self,
        x: &Expr,
        xs: (&[Expr], bool),
        ys: (&[Expr], bool),
    ) -> Result<()> {
        let free = self.free_symbols(x);
        let clash = |es: &[Expr]| {
            es.iter()
                .any(|e| self.free_symbols(e).iter().any(|s| free.contains(s)))
        };
        if free.is_empty() || (!xs.1 && clash(xs.0)) || (!ys.1 && clash(ys.0)) {
            return Err(Error::InvalidArgument(
                "\nExpecting symbol for x that does not appear in X or Y. Use\n`interpolate(list(zip(X, Y)), x)` instead.".into(),
            ));
        }
        Ok(())
    }
    fn lagrange_terms(&self, x: &Expr, xs: &[Expr], ys: &[Expr]) -> Result<Expr> {
        let n = xs.len();
        let numert = self.mul(
            xs.iter()
                .map(|xi| self.sub(x, xi))
                .collect::<Result<Vec<_>>>()?,
        )?;
        let mut terms = vec![];
        for (i, y) in ys.iter().enumerate().take(n) {
            let numer = self.div(&numert, &self.sub(x, &xs[i])?)?;
            let denom = self.mul(
                (0..n)
                    .filter(|&j| j != i)
                    .map(|j| self.sub(&xs[i], &xs[j]))
                    .collect::<Result<Vec<_>>>()?,
            )?;
            let coeff = self.div(&numer, &denom)?;
            terms.push(self.mul([coeff, y.clone()])?);
        }
        self.add(terms)
    }
    fn viete(&self, p: &Poly, roots: Option<&[Expr]>) -> Result<Vec<(Expr, Expr)>> {
        if p.gens.len() > 1 {
            return Err(Error::Polynomial(
                "MultivariatePolynomialError: multivariate polynomials are not allowed".into(),
            ));
        }
        let n = self.poly_degree(p, 0).unwrap_or(-1);
        if n < 1 {
            return Err(Error::InvalidArgument(
                "Cannot derive Viete's formulas for a constant polynomial".into(),
            ));
        }
        let n = n as usize;
        let roots: Vec<Expr> = match roots {
            Some(r) => r.iter().take(n).cloned().collect(),
            None => numbered(self, "r", n),
        };
        if roots.len() != n {
            return Err(Error::InvalidArgument(format!(
                "required {n} roots, got {}",
                roots.len()
            )));
        }
        let coeffs = self.poly_all_coeffs(p)?;
        let lc = coeffs[0].clone();
        let mut out = vec![];
        let mut sign = -1i64;
        for (i, coeff) in coeffs[1..].iter().enumerate() {
            let poly = symmetric_poly_expr(self, i + 1, &roots)?;
            let coeff = self.mul([self.int(sign), self.div(coeff, &lc)?])?;
            out.push((poly, coeff));
            sign = -sign;
        }
        Ok(out)
    }
    #[allow(clippy::type_complexity)]
    fn symmetrize(
        &self,
        fs: &[Expr],
        o: &PolyOpts,
        symbols: Option<&[Expr]>,
        formal: bool,
    ) -> Result<(Vec<(Expr, Expr)>, Vec<(Expr, Expr)>)> {
        let (gens, dom, polys) = sring_parts_opts(self, fs, o)?;
        let ring =
            PolyRing::with_order(gens.iter().map(expr_gen).collect(), dom, MonomialOrder::Lex);
        let symbols: Vec<Expr> = match symbols {
            Some(s) => {
                if s.len() < gens.len() {
                    return Err(Error::InvalidArgument("too few symbols".into()));
                }
                s[..gens.len()].to_vec()
            }
            None => numbered(self, "s", gens.len()),
        };
        let mut results = vec![];
        for terms in polys {
            let (p, r) = SPoly::from_terms(&ring, terms).symmetrize();
            results.push((poly_as_expr(&p, &symbols), poly_as_expr(&r, &gens)));
        }
        let pairs: Vec<(Expr, Expr)> = symbols
            .iter()
            .enumerate()
            .map(|(i, s)| {
                (
                    s.clone(),
                    poly_as_expr(&symmetric_poly(&ring, i + 1), &gens),
                )
            })
            .collect();
        if !formal {
            for (sym, _) in &mut results {
                for (s, g) in &pairs {
                    *sym = self.subs(sym, s, g)?;
                }
            }
        }
        Ok((results, pairs))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait PolyfuncsContextInternal {
    fn horner_poly(&self, p: &Poly, o: &PolyOpts) -> Result<Expr>;
}

impl PolyfuncsContextInternal for crate::Context {
    fn horner_poly(&self, p: &Poly, o: &PolyOpts) -> Result<Expr> {
        let g0 = p.gens[0].clone();
        let mut form = self.zero();
        if p.gens.len() == 1 {
            for coeff in self.poly_all_coeffs(p)? {
                form = self.add([self.mul([form, g0.clone()])?, coeff])?;
            }
            return Ok(form);
        }
        // `Poly(F, gen)` and `horner(coeff, *gens[1:], **args)`.
        let q = self.poly_new_opts(
            &self.poly_as_expr(p),
            &PolyOpts::with_gens(std::slice::from_ref(&g0)),
        )?;
        let mut rest = o.clone();
        rest.gens = o.gens.iter().skip(1).cloned().collect();
        for coeff in self.poly_all_coeffs(&q)? {
            let h = self.horner(&coeff, &rest)?;
            form = self.add([self.mul([form, g0.clone()])?, h])?;
        }
        Ok(form)
    }
}
