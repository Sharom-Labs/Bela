//! `_solve_as_rational` and `_solve_as_poly`: equations polynomial in the
//! symbol or in one generator of it.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::PolyApiContext as _;
use bela_polytools::prelude::PolyApiRepresentationContext as _;
use bela_polytools::prelude::PolyExContext as _;
use bela_polytools::prelude::PolyFactorizationContext as _;
use bela_polytools::prelude::PolyRationalContext as _;
use bela_polytools::prelude::RootofRootsContext as _;
use bela_polytools::prelude::RootsContext as _;
use bela_polytools::prelude::RootsResultsContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;
use bela_sets::prelude::ConditionContext as _;
#[allow(unused_imports)]
use bela_sets::prelude::*;

use crate::assume::{Fact, facts};
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Func, Node, Special};
use crate::set_node::is_finiteset;
use crate::util::{has, has_where, is_symbol};
use bela_polytools::poly::Poly;
use bela_polytools::roots::RootsOpts;

/// The highest degree in a generator whose real roots are isolated: the work
/// grows with the cube of the degree, and takes about half a second here.
const MAX_REAL_DEGREE: i64 = 500;
/// The same for all complex roots, which take about two seconds here.
const MAX_COMPLEX_DEGREE: i64 = 50;

fn is_not_finite(e: &Expr) -> bool {
    matches!(
        e.node(),
        Node::Special(
            Special::ComplexInfinity | Special::Infinity | Special::NegativeInfinity | Special::NaN
        )
    )
}

fn opts() -> RootsOpts {
    RootsOpts {
        auto: true,
        cubics: true,
        trig: false,
        quartics: true,
        quintics: true,
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SolvesetPolyContextInternal {
    /// `_mexpand(e, recursive=True)`.
    fn mexpand_rec(&self, e: &Expr) -> Expr;
    /// `_solve_as_rational(f, symbol, domain)`.
    fn solve_as_rational(&self, f: &Expr, symbol: &Expr, domain: &Expr) -> Result<Expr>;
    /// `_solve_as_poly(f, symbol, domain)`.
    fn solve_as_poly(&self, f: &Expr, symbol: &Expr, domain: &Expr) -> Result<Expr>;
    /// The roots of `poly`, of degree `degree` in the generator `gen0`, that
    /// `gen0` can take for `symbol` in `domain`, where radicals don't give all
    /// of them; `None` if they can't be told.
    fn remaining_roots(
        &self,
        poly: &Poly,
        degree: i64,
        gen0: &Expr,
        symbol: &Expr,
        domain: &Expr,
    ) -> Result<Option<Vec<Expr>>>;
}

impl SolvesetPolyContextInternal for crate::Context {
    fn mexpand_rec(&self, e: &Expr) -> Expr {
        let mut e = e.clone();
        loop {
            let next = self.mexpand_(&e);
            if next == e {
                return e;
            }
            e = next;
        }
    }
    fn solve_as_rational(&self, f: &Expr, symbol: &Expr, domain: &Expr) -> Result<Expr> {
        let e = self.mexpand_rec(f);
        let t = self.together_deep(&e, true);
        let (g, h) = self.fraction(&t, false);
        if !has(&h, symbol) {
            return match self.solve_as_poly(&g, symbol, domain) {
                Ok(r) => Ok(r),
                Err(Error::NotImplemented(_)) => {
                    let eq = self.relational(Compound::Equality, &t, &self.zero())?;
                    self.condition_set(symbol, &eq, domain)
                }
                // A sum with an infinite term is never 0. Another coefficient
                // without a domain says nothing about the solutions.
                Err(Error::Polynomial(m)) if m.starts_with("CoercionFailed") => {
                    if has_where(&g, is_not_finite) {
                        return Ok(self.empty_set());
                    }
                    let eq = self.relational(Compound::Equality, &t, &self.zero())?;
                    self.condition_set(symbol, &eq, domain)
                }
                Err(e) => Err(e),
            };
        }
        let valid = self.solveset_inner(&g, symbol, domain, false)?;
        let invalid = self.solveset_inner(&h, symbol, domain, false)?;
        self.set_complement(&valid, &invalid, true)
    }
    fn remaining_roots(
        &self,
        poly: &Poly,
        degree: i64,
        gen0: &Expr,
        symbol: &Expr,
        domain: &Expr,
    ) -> Result<Option<Vec<Expr>>> {
        // A generator such as `exp(x)` is real at every real point; one such
        // as `sqrt(x)` is not.
        let only_real = self.is_real_domain(domain)? && {
            let at = self.dummy(Some("x"), &[(Fact::Real, true)], None)?;
            facts(&self.subs(gen0, symbol, &at)?).real() == Some(true)
        };
        let limit = if only_real {
            MAX_REAL_DEGREE
        } else {
            MAX_COMPLEX_DEGREE
        };
        if degree > limit {
            return Ok(None);
        }
        let roots = if only_real {
            self.rootof_real_roots(poly, true)
        } else {
            self.rootof_all_roots(poly, true)
        };
        match roots {
            Ok(roots) if only_real || degree <= roots.len() as i64 => Ok(Some(roots)),
            Ok(_) | Err(Error::NotImplemented(_) | Error::Polynomial(_)) => Ok(None),
            Err(e) => Err(e),
        }
    }
    fn solve_as_poly(&self, f: &Expr, symbol: &Expr, domain: &Expr) -> Result<Expr> {
        let unsolved = || -> Result<Expr> {
            let eq = self.relational(Compound::Equality, f, &self.zero())?;
            self.condition_set(symbol, &eq, domain)
        };
        let result = if self.is_polynomial_in(f, symbol) {
            // SymPy requests roots(..., domain='EX') here. Inferring a
            // domain instead lets non-coefficients through and produces NaN
            // roots, rather than the CoercionFailed caught by _as_rational.
            let poly = self.poly_new_dom(f, std::slice::from_ref(symbol), &self.ex_domain())?;
            let raw = self.roots_poly(&poly, opts(), true)?;
            let degree = raw.degree;
            let merged = self.roots_merge(raw);
            let total: usize = merged.iter().map(|(_, m)| *m).sum();
            if degree <= total as i64 {
                self.finite_set(merged.into_iter().map(|(r, _)| r).collect(), true)?
            } else {
                let poly = self.poly_new(f, std::slice::from_ref(symbol), None)?;
                let all = self.rootof_all_roots(&poly, true)?;
                if degree <= all.len() as i64 {
                    self.finite_set(all, true)?
                } else {
                    unsolved()?
                }
            }
        } else {
            let p = self.poly_new(f, &[], None);
            let p = match p {
                Ok(p) => p,
                Err(Error::Polynomial(_)) => return unsolved(),
                Err(e) => return Err(e),
            };
            let gens: Vec<Expr> = p.gens.iter().filter(|g| has(g, symbol)).cloned().collect();
            if gens.len() != 1 {
                unsolved()?
            } else {
                let gen0 = gens[0].clone();
                let pe = self.poly_as_expr(&p);
                let pg = self.poly_new(&pe, std::slice::from_ref(&gen0), None)?;
                let deg = self.poly_degree(&pg, 0).unwrap_or(-1);
                let raw = self.roots_poly(&pg, opts(), true)?;
                let merged = self.roots_merge(raw);
                let total: usize = merged.iter().map(|(_, m)| *m).sum();
                let found: Vec<Expr> = if deg <= total as i64 {
                    merged.into_iter().map(|(r, _)| r).collect()
                } else {
                    // Without all the roots there is no complete answer.
                    match self.remaining_roots(&pg, deg, &gen0, symbol, domain)? {
                        Some(all) => all,
                        None => return unsolved(),
                    }
                };
                let sols = self.finite_set(found, true)?;
                let mut result = None;
                if gen0 != *symbol {
                    let y = self.dummy(Some("y"), &[], None)?;
                    let dom = if self.is_real_domain(domain)? {
                        self.reals()
                    } else {
                        self.complexes()
                    };
                    let (lhs, rhs_s) = self.invert_dom(&gen0, &y, symbol, &dom)?;
                    if lhs == *symbol {
                        let mut parts = vec![];
                        for s in self.elements(&sols).to_vec() {
                            parts.push(self.subs(&rhs_s, &y, &s)?);
                        }
                        let mut r = self.set_union(parts, true)?;
                        let rational_base = matches!(gen0.node(), Node::Pow([b, _])
                            if matches!(b.as_number(), Some(crate::number::Number::Integer(_) | crate::number::Number::Rational(_))));
                        if is_finiteset(&r) && rational_base {
                            let mut v = vec![];
                            for i in self.elements(&r).to_vec() {
                                v.push(self.expand_log_full(&i, true, false, false)?);
                            }
                            r = self.finite_set(v, true)?;
                        }
                        result = Some(r);
                    } else {
                        result = Some(unsolved()?);
                    }
                }
                match result {
                    Some(r) => r,
                    None => sols,
                }
            }
        };
        let mut result = result;
        if is_finiteset(&result) {
            let plain = self.elements(&result).iter().all(|s| {
                !has_where(s, |n| is_symbol(n) || matches!(n.node(), Node::Apply(..)))
                    && !has_where(s, |n| self.is_rootof(n))
            });
            if plain {
                let s = self.dummy(Some("s"), &[], None)?;
                let re = self.func(Func::Re, std::slice::from_ref(&s))?;
                let im = self.func(Func::Im, std::slice::from_ref(&s))?;
                let body = self.add([re, self.mul([self.imaginary_unit(), im])?])?;
                result = self.img(&s, &body, &result)?;
            }
        }
        if is_finiteset(&result) && !self.is_complexes(domain) {
            let within = self.intersect2(&result, domain)?;
            if !is_finiteset(&within)
                && crate::set_node::set_kind(&within) != Some(Compound::EmptySet)
                && let Some(real) = isolated_real_roots(self, f, symbol, &result)?
                && self.set_is_subset(domain, &self.reals())? == Some(true)
            {
                return self.intersect2(&real, domain);
            }
            result = within;
        }
        Ok(result)
    }
}

/// The real ones among `roots`, all the roots of the rational polynomial
/// `f`, as real expressions; `None` if they can't be told apart.
///
/// Three real roots of a cubic have radicals with imaginary parts that cancel
/// (casus irreducibilis), which no rewriting shows. But the number of real
/// roots is known, and each is the only root in its isolating interval: a
/// value there belongs to a real root.
fn isolated_real_roots(
    c: &crate::Context,
    f: &Expr,
    symbol: &Expr,
    roots: &Expr,
) -> Result<Option<Expr>> {
    use bela_polys::domain::Dom;
    let Ok(poly) = c.poly_new(f, std::slice::from_ref(symbol), None) else {
        return Ok(None);
    };
    if !matches!(poly.dom, Dom::ZZ | Dom::QQ) {
        return Ok(None);
    }
    let value = |e: &Expr| crate::numeric::complex_value_evalf(c, e);
    let roots = c.elements(roots).to_vec();
    let Some(values) = roots.iter().map(value).collect::<Option<Vec<_>>>() else {
        return Ok(None);
    };
    let mut isolated: Vec<Expr> = vec![];
    for root in c.rootof_real_roots(&poly, false)? {
        if !isolated.contains(&root) {
            isolated.push(root);
        }
    }
    let mut gap = f64::INFINITY;
    for (i, a) in values.iter().enumerate() {
        for b in &values[..i] {
            gap = gap.min((a - b).norm() / (1.0 + a.norm().max(b.norm())));
        }
    }
    // The values have fifteen digits; closer roots could be confused.
    if gap.is_nan() || gap < 1e-6 {
        return Ok(None);
    }
    let mut real = vec![];
    for root in &isolated {
        let Some(at) = value(root) else {
            return Ok(None);
        };
        let mut near = values
            .iter()
            .enumerate()
            .filter(|(_, v)| (*v - at).norm() <= 1e-9 * (1.0 + at.norm()));
        let (Some((i, _)), None) = (near.next(), near.next()) else {
            return Ok(None);
        };
        real.push(c.as_real_imag_pub(&roots[i])?.0);
    }
    c.finite_set(real, true).map(Some)
}
