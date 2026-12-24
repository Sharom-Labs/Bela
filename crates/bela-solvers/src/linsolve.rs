//! Linear systems: `_linear_eq_to_dict` and `_linsolve`
//! (`sympy/polys/matrices/linsolve.py`), behind `linear_coeffs`,
//! `linear_eq_to_matrix` and `linsolve` (`sympy/solvers/solveset.py`).
//!
//! The augmented matrix is reduced over the field `construct_domain`
//! picks for its entries. The reduced row echelon form is unique, and
//! over an exact domain its entries are canonical, so the solution is
//! SymPy's whatever the elimination order.
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use std::collections::BTreeMap;

use bela_polys::domain::{Coef, Dom};

use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Node};
use crate::hash::{ExprMap, ExprSet};
use crate::util::has_where;
use bela_polytools::poly::dom_coef_to_expr;
use bela_polytools::poly::poly_err;

mod sparse;
use sparse::{rref_checked, rref_sparse};

/// The coefficients of one linear equation: `(constant, [(symbol,
/// coefficient)])`, the symbols in first-seen order.
pub type LinDict = (Expr, Vec<(Expr, Expr)>);

fn nonlinear(m: String) -> Error {
    Error::InvalidArgument(m)
}

/// Whether `e` contains `oo`, `-oo`, `zoo` or `nan`.
fn has_nonfinite_atom(e: &Expr) -> bool {
    has_where(e, |n| {
        matches!(
            n.node(),
            Node::Special(
                crate::Special::Infinity
                    | crate::Special::NegativeInfinity
                    | crate::Special::ComplexInfinity
                    | crate::Special::NaN
            )
        )
    })
}

/// Gauss-Jordan elimination to the reduced row echelon form, the pivots
/// normalized to one; the pivot columns. Floats pivot on the largest
/// entry, as `ddm_irref` does with partial pivoting.
fn rref(rows: &mut [Vec<Coef>], dom: &Dom, float: bool) -> Result<Vec<usize>> {
    let nrows = rows.len();
    let ncols = rows.first().map_or(0, Vec::len);
    let mut pivots = vec![];
    let mut r = 0;
    for col in 0..ncols {
        if r == nrows {
            break;
        }
        let candidates = (r..nrows).filter(|&i| !rows[i][col].is_zero());
        let p = if float {
            candidates.max_by(|&a, &b| {
                let (x, y) = (dom.abs(&rows[a][col]), dom.abs(&rows[b][col]));
                if dom.lt(&x, &y) {
                    std::cmp::Ordering::Less
                } else if dom.lt(&y, &x) {
                    std::cmp::Ordering::Greater
                } else {
                    // the first of equal ones
                    b.cmp(&a)
                }
            })
        } else {
            candidates.into_iter().next()
        };
        let Some(p) = p else {
            continue;
        };
        rows.swap(r, p);
        let piv = rows[r][col].clone();
        let inv = dom.exquo(&dom.one(), &piv).map_err(poly_err)?;
        for v in rows[r].iter_mut() {
            *v = dom.mul(v, &inv);
        }
        let prow = rows[r].clone();
        for (i, row) in rows.iter_mut().enumerate() {
            if i == r || row[col].is_zero() {
                continue;
            }
            let f = row[col].clone();
            for (v, p) in row.iter_mut().zip(&prow) {
                *v = dom.sub(v, &dom.mul(&f, p));
            }
        }
        pivots.push(col);
        r += 1;
    }
    Ok(pivots)
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait LinsolveContext {
    /// `_lin_eq2dict(a, symset)`.
    fn lin_eq_to_dict1(&self, a: &Expr, syms: &[Expr], symset: &ExprSet) -> Result<LinDict>;
    /// `_linear_eq_to_dict(eqs, syms)`: each equation's coefficients and
    /// constant term. A nonlinear term is a `ValueError` whose message
    /// starts with `nonlinear` (SymPy's `PolyNonlinearError`).
    fn linear_eq_to_dict(&self, eqs: &[Expr], syms: &[Expr]) -> Result<Vec<LinDict>>;
    /// `_linsolve(eqs, syms)`: the value of each symbol (the free ones as
    /// themselves), or `None` when the system is inconsistent.
    fn linsolve_eqs(&self, eqs: &[Expr], syms: &[Expr]) -> Result<Option<Vec<Expr>>>;
}

impl LinsolveContext for crate::Context {
    fn lin_eq_to_dict1(&self, a: &Expr, syms: &[Expr], symset: &ExprSet) -> Result<LinDict> {
        if symset.contains(a) {
            return Ok((self.zero(), vec![(a.clone(), self.one())]));
        }
        match a.node() {
            Node::Add(_) => {
                let mut terms: Vec<(Expr, Vec<Expr>)> = vec![];
                let mut coeffs = vec![];
                for ai in crate::order::sympy_args(a) {
                    let (ci, ti) = self.lin_eq_to_dict1(&ai, syms, symset)?;
                    coeffs.push(ci);
                    for (m, c) in ti {
                        match terms.iter_mut().find(|(k, _)| *k == m) {
                            Some((_, v)) => v.push(c),
                            None => terms.push((m, vec![c])),
                        }
                    }
                }
                let coeff = self.add(coeffs)?;
                let terms = terms
                    .into_iter()
                    .map(|(k, v)| Ok((k, self.add(v)?)))
                    .collect::<Result<Vec<_>>>()?;
                Ok((coeff, terms))
            }
            Node::Mul(_) => {
                let mut terms: Option<Vec<(Expr, Expr)>> = None;
                let mut terms_coeff = self.one();
                let mut coeff_list = vec![];
                for ai in crate::order::sympy_args(a) {
                    let (ci, ti) = self.lin_eq_to_dict1(&ai, syms, symset)?;
                    if ti.is_empty() {
                        coeff_list.push(ci);
                    } else if terms.is_none() {
                        terms = Some(ti);
                        terms_coeff = ci;
                    } else {
                        return Err(nonlinear(crate::error_text::filldedent(&format!(
                            "nonlinear cross-term: {}",
                            crate::display::to_str(a)
                        ))));
                    }
                }
                let coeff = self.raw_mul(coeff_list);
                match terms {
                    None => Ok((coeff, vec![])),
                    Some(t) => {
                        let t = t
                            .into_iter()
                            .map(|(s, c)| Ok((s, self.mul([coeff.clone(), c])?)))
                            .collect::<Result<Vec<_>>>()?;
                        // Pinned master: no constant term stays zero (1.14's
                        // `zoo*x` had the constant `zoo*0 = nan`).
                        if terms_coeff.is_zero() {
                            return Ok((self.zero(), t));
                        }
                        Ok((self.mul([coeff, terms_coeff])?, t))
                    }
                }
            }
            _ => {
                if !self.has_xfree(a, syms, symset) {
                    Ok((a.clone(), vec![]))
                } else {
                    Err(nonlinear(format!(
                        "nonlinear term: {}",
                        crate::display::to_str(a)
                    )))
                }
            }
        }
    }
    fn linear_eq_to_dict(&self, eqs: &[Expr], syms: &[Expr]) -> Result<Vec<LinDict>> {
        let symset: ExprSet = syms.iter().cloned().collect();
        let mut out = vec![];
        for e in eqs {
            if let Node::Compound(Compound::Equality, a) = e.node() {
                let (coeff, mut terms) = self.lin_eq_to_dict1(&a[0], syms, &symset)?;
                let (cr, tr) = self.lin_eq_to_dict1(&a[1], syms, &symset)?;
                let coeff = self.sub(&coeff, &cr)?;
                for (k, v) in tr {
                    match terms.iter_mut().find(|(t, _)| *t == k) {
                        Some((_, c)) => *c = self.sub(c, &v)?,
                        None => terms.push((k, self.neg(&v)?)),
                    }
                }
                terms.retain(|(_, v)| !v.is_zero());
                out.push((coeff, terms));
            } else {
                out.push(self.lin_eq_to_dict1(e, syms, &symset)?);
            }
        }
        Ok(out)
    }
    fn linsolve_eqs(&self, eqs: &[Expr], syms: &[Expr]) -> Result<Option<Vec<Expr>>> {
        self.check_all(eqs)?;
        self.check_all(syms)?;
        let nsyms = syms.len();
        let dicts = self.linear_eq_to_dict(eqs, syms)?;
        // sympy_dict_to_dm: the elements over one field.
        let mut elems = vec![];
        let mut elem_indices = ExprMap::default();
        for (c, d) in &dicts {
            for e in std::iter::once(c).chain(d.iter().map(|(_, v)| v)) {
                elem_indices.entry(e.clone()).or_insert_with(|| {
                    elems.push(e.clone());
                    elems.len() - 1
                });
            }
        }
        let (dom, coefs) = self.construct_domain_ext(&elems, true, None, true)?;
        let nonfinite = matches!(dom, Dom::EX(_)) && elems.iter().any(has_nonfinite_atom);
        let elem = |e: &Expr| coefs[elem_indices[e]].clone();
        let mut indices = ExprMap::default();
        for (j, s) in syms.iter().enumerate() {
            indices.entry(s.clone()).or_insert(j);
        }
        let mut rows = vec![];
        for (c, d) in &dicts {
            let mut row = BTreeMap::new();
            for (s, v) in d {
                let value = elem(v);
                if !value.is_zero() {
                    row.insert(indices[s], value);
                }
            }
            if !c.is_zero() {
                // It can still be zero as an element of the domain.
                let constant = elem(c);
                if !constant.is_zero() {
                    row.insert(nsyms, dom.neg(&constant));
                }
            }
            if !row.is_empty() {
                rows.push(row);
            }
        }
        let pivots = if matches!(dom, Dom::RR(_) | Dom::CC(_)) {
            // Keep floating-point elimination/partial-pivoting order exactly
            // as before. Zero-skipping is valid for exact fields, not floats
            // (e.g. infinity times zero), and can change rounding.
            let mut dense: Vec<Vec<Coef>> = rows
                .iter()
                .map(|row| {
                    let mut values = vec![dom.zero(); nsyms + 1];
                    for (&j, value) in row {
                        values[j] = value.clone();
                    }
                    values
                })
                .collect();
            let pivots = rref(&mut dense, &dom, true)?;
            rows = dense
                .into_iter()
                .map(|row| {
                    row.into_iter()
                        .enumerate()
                        .filter(|(_, value)| !value.is_zero())
                        .collect()
                })
                .collect();
            pivots
        } else if nonfinite {
            // Nonfinite EX entries break field arithmetic (`zoo - zoo` is
            // `nan`, a pivot times its inverse need not be one), so the
            // result depends on SymPy's own elimination order.
            sparse::sdm_irref(&mut rows, nsyms + 1, &dom)?
        } else if bela_polytools::poly::hidden_zeros::may_hide_zeros(&dom) {
            rref_checked(&mut rows, nsyms + 1, &dom, &|e| {
                self.vanishes_for_certain(&dom_coef_to_expr(self, e, &dom))
            })?
        } else {
            rref_sparse(&mut rows, nsyms + 1, &dom)?
        };
        if pivots.last() == Some(&nsyms) {
            return Ok(None);
        }
        let to = |c: &Coef| dom_coef_to_expr(self, c, &dom);
        let mut sol: Vec<Vec<Expr>> = vec![vec![]; nsyms];
        for (i, &j) in pivots.iter().enumerate() {
            if let Some(ain) = rows[i].get(&nsyms) {
                // `sdm_particular_from_rref`: `Ain / Aij`, the pivot one
                // unless nonfinite arithmetic broke the normalization.
                if nonfinite {
                    sol[j].push(to(&dom.exquo(ain, &rows[i][&j]).map_err(poly_err)?));
                } else {
                    sol[j].push(to(ain));
                }
            }
        }
        for (npi, sym) in syms.iter().enumerate() {
            if pivots.contains(&npi) {
                continue;
            }
            sol[npi].push(sym.clone());
            for (i, &p) in pivots.iter().enumerate() {
                if let Some(a) = rows[i].get(&npi) {
                    let v = to(&dom.neg(a));
                    sol[p].push(self.mul([sym.clone(), v])?);
                }
            }
        }
        sol.into_iter()
            .map(|terms| self.add(terms))
            .collect::<Result<Vec<_>>>()
            .map(Some)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait LinsolveContextInternal {
    /// `a.has_xfree(set(syms))`.
    fn has_xfree(&self, a: &Expr, syms: &[Expr], symset: &ExprSet) -> bool;
}

impl LinsolveContextInternal for crate::Context {
    fn has_xfree(&self, a: &Expr, syms: &[Expr], symset: &ExprSet) -> bool {
        self.free_symbols(a).iter().any(|s| symset.contains(s))
            || syms
                .iter()
                .filter(|s| !matches!(s.node(), Node::Symbol(_)))
                .any(|s| has_where(a, |n| n == s))
    }
}
