//! `intersection_sets(ImageSet, other)`: an image of the integers with
//! the integers or another such image (by `diophantine`),
//! with the reals (the parameters that make it real) and with an
//! interval (by inverting the map at the endpoints).
#[allow(unused_imports)]
use crate::prelude::*;

use super::is_imageset;
use crate::assume::{Fact, facts};
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Node};
use crate::set_node::is_finiteset;
use crate::set_node::set_kind;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait FancysetsImageIntersectionContextInternal {
    /// `intersection_sets(ImageSet, other)`.
    fn imageset_intersect(&self, s: &Expr, other: &Expr) -> Result<Option<Expr>>;
    /// `_solution_union(exprs, sym)`: the union of the linear solutions,
    /// a `ConditionSet` for each one that isn't linear.
    fn solution_union(&self, exprs: &[Expr], sym: &Expr) -> Result<Expr>;
    /// `numer(e)`: the numerator, as `fraction` gives it.
    fn numer(&self, e: &Expr) -> Expr;
}

impl FancysetsImageIntersectionContextInternal for crate::Context {
    fn imageset_intersect(&self, s: &Expr, other: &Expr) -> Result<Option<Expr>> {
        crate::install();
        let lam = &s.args()[0];
        let (sig, f) = self.lambda_parts(lam)?;
        let vars = self.lambda_variables(lam)?;
        if vars.len() > 1 || sig.args() != vars.as_slice() {
            return Ok(None);
        }
        let n = vars[0].clone();
        let mut base_set = s.args()[1].clone();
        let ints = self.set_singleton(Compound::Integers);
        if set_kind(&base_set) == Some(Compound::Integers) {
            let mut gm = None;
            let m = self.dummy(Some("m"), &[], None)?;
            if is_imageset(other) && other.args().len() == 2 && other.args()[1] == ints {
                let (_, g) = self.lambda_parts(&other.args()[0])?;
                let var = self.lambda_variables(&other.args()[0])?[0].clone();
                gm = Some(self.subs(&g, &var, &m)?);
            } else if set_kind(other) == Some(Compound::Integers) {
                gm = Some(m.clone());
            }
            if let Some(gm) = gm {
                let eq = self.sub(&f, &gm)?;
                let syms = [n.clone(), m.clone()];
                let t = self.int_symbol("t")?;
                let solns =
                    match crate::ext::solve::diophantine(self, &eq, Some(&t), Some(&syms), true) {
                        Ok(s) => s,
                        // not polynomial with rational coefficients, or no solver
                        Err(
                            Error::Type(_) | Error::RelationalTruth(_) | Error::NotImplemented(_),
                        ) => return Ok(None),
                        Err(e) => return Err(e),
                    };
                if solns.is_empty() {
                    return Ok(Some(self.empty_set()));
                }
                let parametric = solns
                    .iter()
                    .any(|t| t.iter().any(|s| !self.free_symbols(s).is_empty()));
                if parametric {
                    if solns.len() != 1 {
                        return Ok(None);
                    }
                    let soln = &solns[0][0];
                    let fs = self.free_symbols(soln);
                    if fs.len() != 1 {
                        return Err(Error::InvalidArgument(format!(
                            "not enough values to unpack (expected 1, got {})",
                            fs.len()
                        )));
                    }
                    let t = fs.into_iter().next().expect("one symbol");
                    let e = self.expand_(&self.subs(&f, &n, &self.subs(soln, &t, &n)?)?);
                    let l = self.lambda1(&n, &e)?;
                    return self.imageset(&l, vec![ints]).map(Some);
                }
                let items = solns
                    .iter()
                    .map(|s| self.subs(&f, &n, &s[0]))
                    .collect::<Result<Vec<_>>>()?;
                return self.finite_set(items, true).map(Some);
            }
        }
        if self.is_reals(other) {
            let name = match n.node() {
                Node::Symbol(s) => s.name().to_string(),
                _ => "n".into(),
            };
            let n_ = self.dummy(Some(&name), &[(Fact::Real, true)], None)?;
            let f_ = self.subs(&f, &n, &n_)?;
            let (re, im) = self.as_real_imag_pub(&f_)?;
            let im = self.expand_complex_pub(&im);
            let re = self.subs(&re, &n_, &n)?;
            let im = self.subs(&im, &n_, &n)?;
            let ifree = self.free_symbols(&im);
            let lam = self.lambda1(&n, &re)?;
            match facts(&im).zero() {
                Some(true) => {}
                Some(false) => return Ok(Some(self.empty_set())),
                None => {
                    if ifree.len() != 1 || !ifree.contains(&n) {
                        return Ok(None);
                    }
                    let num = self.numer(&im);
                    let u = self.solution_union(&self.make_mul_args(&num), &n)?;
                    base_set = self.intersect2(&base_set, &u)?;
                }
            }
            let dens = self.denoms_of(&f, &[]);
            let u = self.solution_union(&dens, &n)?;
            base_set = self.set_complement(&base_set, &u, true)?;
            return self.imageset(&lam, vec![base_set]).map(Some);
        }
        if matches!(set_kind(other), Some(Compound::Interval)) {
            let iv = self.iv(other).expect("interval");
            let (inf, sup) = (self.set_inf(other)?, self.set_sup(other)?);
            let real = facts(&f).real() == Some(true);
            let inv = |y: &Expr| {
                if real {
                    crate::ext::solve::invert_real(self, &f, y, &n)
                } else {
                    crate::ext::solve::invert_complex(self, &f, y, &n, &self.complexes())
                }
            };
            let (g1, h1) = inv(&inf)?;
            let (g2, h2) = inv(&sup)?;
            if is_finiteset(&h1) && is_finiteset(&h2) {
                let mut new_inf = None;
                let mut new_sup = None;
                if g1 == n && self.elements(&h1).len() == 1 {
                    new_inf = Some(self.elements(&h1)[0].clone());
                }
                if g2 == n && self.elements(&h2).len() == 1 {
                    new_sup = Some(self.elements(&h2)[0].clone());
                }
                let (Some(mut new_inf), Some(mut new_sup)) = (new_inf, new_sup) else {
                    return Ok(None);
                };
                let (mut lo, mut ro) = (iv.lo, iv.ro);
                let mut range_set = self.empty_set();
                if facts(&new_sup).real() == Some(true) && facts(&new_inf).real() == Some(true) {
                    let gt = self.relational(Compound::StrictGreaterThan, &new_inf, &new_sup)?;
                    if self.rel_truth(&gt)? {
                        std::mem::swap(&mut new_inf, &mut new_sup);
                        std::mem::swap(&mut lo, &mut ro);
                    }
                    let ni = self.interval(&new_inf, &new_sup, lo, ro)?;
                    range_set = self.intersect2(&base_set, &ni)?;
                } else if self.set_is_subset(other, &self.reals())? == Some(true) {
                    let solutions = crate::ext::solve::solveset(self, &f, &n, &self.reals())?;
                    range_set = self.intersect2(&solutions, other)?;
                }
                if set_kind(&range_set) == Some(Compound::EmptySet) {
                    return Ok(Some(self.empty_set()));
                }
                if set_kind(&range_set) == Some(Compound::Range) {
                    let size = self.range_size(&range_set)?;
                    if !matches!(size.node(), Node::Special(crate::expr::Special::Infinity)) {
                        let items = self.set_elements(&range_set)?;
                        range_set = self.finite_set(items, true)?;
                    }
                }
                let l = self.lambda1(&n, &f)?;
                return self.imageset(&l, vec![range_set]).map(Some);
            }
            return Ok(None);
        }
        Ok(None)
    }
    fn solution_union(&self, exprs: &[Expr], sym: &Expr) -> Result<Expr> {
        let mut sols = vec![];
        for i in exprs {
            let syms = std::slice::from_ref(sym);
            let (x, xis) = crate::ext::solve::solve_linear(self, i, &self.zero(), syms, &[])?;
            if x == *sym {
                sols.push(self.finite_set(vec![xis], true)?);
            } else {
                let eq = self.relational(Compound::Equality, i, &self.zero())?;
                sols.push(self.condition_set(sym, &eq, &self.universal_set())?);
            }
        }
        self.set_union(sols, true)
    }
    fn numer(&self, e: &Expr) -> Expr {
        crate::install();
        self.fraction(e, false).0
    }
}
