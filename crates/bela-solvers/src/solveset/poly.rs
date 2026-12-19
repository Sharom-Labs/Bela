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

use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Func, Node};
use crate::set_node::is_finiteset;
use crate::util::{has, has_where, is_symbol};
use bela_polytools::roots::RootsOpts;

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
                Err(Error::Polynomial(m)) if m.starts_with("CoercionFailed") => {
                    Ok(self.empty_set())
                }
                Err(e) => Err(e),
            };
        }
        let valid = self.solveset_inner(&g, symbol, domain, false)?;
        let invalid = self.solveset_inner(&h, symbol, domain, false)?;
        self.set_complement(&valid, &invalid, true)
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
                let sols = self.finite_set(merged.into_iter().map(|(r, _)| r).collect(), true)?;
                let nsols = self.elements(&sols).len() as i64;
                let mut result = if nsols < deg { Some(unsolved()?) } else { None };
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
                    && !self.is_rootof(s)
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
            result = self.intersect2(&result, domain)?;
        }
        Ok(result)
    }
}
