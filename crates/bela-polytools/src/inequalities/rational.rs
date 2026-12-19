use super::*;
#[allow(unused_imports)]
use crate::prelude::*;
use bela_sets::prelude::InequalitiesRationalContext as _;
use bela_sets::prelude::PropsContext as _;
#[allow(unused_imports)]
use bela_sets::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait InequalitiesRationalContext {
    /// `solve_rational_inequalities(eqs)`.
    fn solve_rational_inequalities(&self, eqs: &[Vec<((Poly, Poly), String)>]) -> Result<Expr>;
    /// `polytools_reduce_rational_inequalities(exprs, gv, relational)`.
    fn polytools_reduce_rational_inequalities(
        &self,
        exprs: &[Vec<RatItem>],
        gv: &Expr,
        relational: bool,
    ) -> Result<Expr>;
}

impl InequalitiesRationalContext for crate::Context {
    fn solve_rational_inequalities(&self, eqs: &[Vec<((Poly, Poly), String)>]) -> Result<Expr> {
        let mut result = self.empty_set();
        let is_empty = |s: &Expr| set_kind(s) == Some(Compound::EmptySet);
        for group in eqs {
            if group.is_empty() {
                continue;
            }
            let mut global = vec![self.interval(&self.neg_oo(), &self.oo(), false, false)?];
            for ((numer, denom), rel) in group {
                let nd = self.poly_mul2(numer, denom)?;
                let numer_intervals = self.solve_poly_inequality(&nd, rel)?;
                let denom_intervals = self.solve_poly_inequality(denom, "==")?;
                let mut intervals = vec![];
                for ni in &numer_intervals {
                    for gi in &global {
                        let iv = self.intersect2(ni, gi)?;
                        if !is_empty(&iv) {
                            intervals.push(iv);
                        }
                    }
                }
                global = intervals;
                let mut intervals = vec![];
                for gi in &global {
                    let mut gi = gi.clone();
                    for di in &denom_intervals {
                        gi = self.set_complement(&gi, di, true)?;
                    }
                    if !is_empty(&gi) {
                        intervals.push(gi);
                    }
                }
                global = intervals;
                if global.is_empty() {
                    break;
                }
            }
            for iv in global {
                result = self.union2(&result, &iv)?;
            }
        }
        Ok(result)
    }
    fn polytools_reduce_rational_inequalities(
        &self,
        exprs: &[Vec<RatItem>],
        gv: &Expr,
        relational: bool,
    ) -> Result<Expr> {
        let mut exact = true;
        let mut solution = self.empty_set();
        for group in exprs {
            if group.is_empty() {
                continue;
            }
            let mut eqs: Vec<((Poly, Poly), String)> = vec![];
            let mut sol = self.reals();
            for item in group {
                let (expr, rel) = match item {
                    RatItem::Pair(e, r) => (e.clone(), r.clone()),
                    RatItem::Expr(e) => match rel_parts(e) {
                        Some((k, l, r)) => (self.py_sub(&l, &r)?, rel_op(k).to_string()),
                        None => (e.clone(), "==".to_string()),
                    },
                };
                let (numer, denom, rel) = if is_true(&expr) {
                    (self.zero(), self.one(), "==".to_string())
                } else if is_false(&expr) {
                    (self.one(), self.one(), "==".to_string())
                } else {
                    let t = self.together_(&expr);
                    let (n, d) = self.as_numer_denom(&t);
                    (n, d, rel)
                };
                let polys = match self.parallel_poly_from_expr(
                    &[numer.clone(), denom.clone()],
                    std::slice::from_ref(gv),
                ) {
                    Ok(Ok(p)) => p,
                    Err(Error::Polynomial(_)) => {
                        return Err(Error::Polynomial(
                            "\nonly polynomials and rational functions are supported in this context."
                                .into(),
                        ));
                    }
                    Err(e) => return Err(e),
                    Ok(Err(_)) => return Err(Error::Unsupported("PolificationFailed".into())),
                };
                let (mut n, mut d) = (polys[0].clone(), polys[1].clone());
                let dom = n.dom.clone();
                if !dom.is_exact() {
                    n = self.poly_to_exact(&n)?;
                    d = self.poly_to_exact(&d)?;
                    exact = false;
                }
                let exact_dom = dom.get_exact();
                if !matches!(exact_dom.name().as_str(), "ZZ" | "QQ") {
                    let e = self.div_(&self.poly_as_expr(&n), &self.poly_as_expr(&d));
                    let r = self.relational_op(&e, &self.zero(), &rel)?;
                    let s =
                        self.solve_univariate_inequality_full(&r, gv, false, &self.reals(), false)?;
                    sol = self.intersect2(&sol, &s)?;
                } else {
                    eqs.push(((n, d), rel));
                }
            }
            if !eqs.is_empty() {
                let s = self.solve_rational_inequalities(&[eqs])?;
                sol = self.intersect2(&sol, &s)?;
                // `exclude` is always empty (SymPy reads an empty list)
                sol = self.set_complement(&sol, &self.empty_set(), true)?;
            }
            solution = self.union2(&solution, &sol)?;
        }
        if !exact && self.set_truthy(&solution) {
            solution = self.evalf_set(&solution)?;
        }
        if relational {
            solution = self.set_as_relational(&solution, gv)?;
        }
        Ok(solution)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait InequalitiesRationalContextInternal {
    /// Python's truth value of a set (`EmptySet` and empty `FiniteSet`s
    /// are false).
    fn set_truthy(&self, s: &Expr) -> bool;
}

impl InequalitiesRationalContextInternal for crate::Context {
    fn set_truthy(&self, s: &Expr) -> bool {
        !(set_kind(s) == Some(Compound::EmptySet) || (is_finiteset(s) && s.args().is_empty()))
    }
}
