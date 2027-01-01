//! Eigenvectors as SymPy's `_eigenvects_DOM` computes them
//! (`sympy/polys/matrices/eigen.py`, `dom_eigenvects`): over the field of
//! the entries' domain, the characteristic polynomial is factored; a
//! linear factor gives a rational eigenvalue and the null space of
//! `A - λI`, and an irreducible factor of higher degree gives the null
//! space over the extension field `K[l]/(factor)`, whose elements become
//! expressions in a dummy `l` (the caller substitutes each root).
//!
//! The null spaces are those of the reduced row echelon form, which is
//! unique, so any exact elimination gives SymPy's (canonical) elements.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::PolyDomainsContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use super::dm::berk_coeffs;
use super::{MResult, Matrix, MatrixError};
use crate::expr::Expr;
use bela_polys::domain::{Coef, Dom};
use bela_polys::factorization::dup_factor_list;
use bela_polys::matrices::{DMat, Rep};
use bela_polytools::poly::dom_coef_to_expr;
use bela_polytools::poly::expr_gen;
use bela_polytools::poly::poly_err;
use std::sync::Arc;

/// One factor of the characteristic polynomial and its eigenvectors.
pub enum EigenPart {
    /// A rational eigenvalue (a root of a linear factor).
    Rational {
        value: Expr,
        multiplicity: usize,
        basis: Vec<Vec<Expr>>,
    },
    /// The roots of an irreducible `minpoly` in `symbol`, all with the same
    /// eigenvectors as expressions in `symbol`.
    Algebraic {
        minpoly: Expr,
        symbol: Expr,
        /// The degree of the factor (`minpoly.degree()` of the `Poly`, even
        /// when its expression collapses, as with a `nan` coefficient).
        degree: usize,
        multiplicity: usize,
        basis: Vec<Vec<Expr>>,
    },
}

/// Use DomainMatrix's field-specific RREF policy, including sparse pivot
/// ordering over rational function fields and finite extensions. Eager dense
/// pivot inversion creates enormous intermediate rational functions.
fn nullspace(k: &Dom, a: Vec<Vec<Coef>>, cols: usize) -> MResult<Vec<Vec<Coef>>> {
    let rows = a.len();
    let dm = Rep::Dense(DMat::new(a, rows, cols, k.clone()));
    Ok(dm.nullspace(true).map_err(super::dm::dm_err)?.to_dense().a)
}

/// Whether `e` has a part other than numbers, symbols, and integer powers:
/// such parts can satisfy relations that the domain doesn't know.
fn has_dependent_kinds(e: &Expr) -> bool {
    use crate::Node;
    crate::traverse::post_order(std::slice::from_ref(e))
        .iter()
        .any(|part| match part.node() {
            Node::Add(_) | Node::Mul(_) | Node::Symbol(_) => false,
            Node::Pow([_, x]) => {
                !matches!(x.node(), Node::Number(crate::number::Number::Integer(_)))
            }
            _ => part.as_number().is_none(),
        })
}

/// `e` with a symbol for each function without a value, like
/// `besselj(0, nan)`: such a part is an unknown constant.
fn unknown_constants(c: &crate::Context, e: &Expr) -> crate::Result<Expr> {
    use crate::Node;
    use crate::expr::Special;
    let undefined = |part: &Expr| {
        matches!(
            part.node(),
            Node::Special(Special::NaN | Special::ComplexInfinity)
        )
    };
    let mut map = crate::hash::ExprMap::default();
    for part in crate::traverse::atoms_where(
        e,
        |part| matches!(part.node(), Node::Func(_, args) if args.iter().any(undefined)),
    ) {
        map.insert(part, c.dummy(Some("c"), &[], None)?);
    }
    Ok(c.xreplace_one(e, &map))
}

#[cfg(test)]
#[path = "eigen/tests.rs"]
mod tests;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait EigenContext {
    /// The name of the domain `construct_domain(field=field)` gives the
    /// nonzero entries.
    fn matrix_domain_name(&self, m: &Matrix, field: bool) -> crate::Result<String>;
    /// Whether eigenvector shape validation belongs to the expression fallback.
    /// Preserve the domain-route exception before any spectral arithmetic. The
    /// nonfinite constructor correction must not change this validation error:
    /// a formal lift recovers the old coefficient-domain route, not eigenvalues.
    fn matrix_eigenvects_uses_expr_domain(&self, m: &Matrix) -> MResult<bool>;
    /// `_eigenvects_DOM(M)` before the roots of the irreducible factors
    /// are substituted; `None` when the entries' domain (with algebraic
    /// extensions) is `EX`.
    fn matrix_eigenvects_dom(&self, m: &Matrix) -> MResult<Option<Vec<EigenPart>>>;
}

impl EigenContext for crate::Context {
    fn matrix_domain_name(&self, m: &Matrix, field: bool) -> crate::Result<String> {
        let exprs: Vec<Expr> = m.data.iter().filter(|e| !e.is_zero()).cloned().collect();
        if exprs.is_empty() {
            return Ok(if field { "QQ" } else { "ZZ" }.into());
        }
        Ok(self.construct_domain_opt(&exprs, field, None)?.0.name())
    }
    fn matrix_eigenvects_uses_expr_domain(&self, m: &Matrix) -> MResult<bool> {
        let lifted = self.matrix_formal_nonfinite_entries(m)?;
        let entries = lifted.as_ref().map_or(&m.data, |(matrix, _)| &matrix.data);
        let entries: Vec<_> = entries.iter().filter(|e| !e.is_zero()).cloned().collect();
        if entries.is_empty() {
            return Ok(false);
        }
        Ok(self
            .construct_domain_ext(&entries, true, None, true)?
            .0
            .is_ex())
    }
    fn matrix_eigenvects_dom(&self, m: &Matrix) -> MResult<Option<Vec<EigenPart>>> {
        if !m.is_square() {
            return Err(MatrixError::NonSquare(String::new()));
        }
        // NaN is invalid spectral data, not an indeterminate and not a
        // pivot. In particular EX fallback must not manufacture a nullspace
        // of A - NaN*I. Keep the stable polynomial error instead of returning
        // an apparent eigenbasis whose residual is itself NaN.
        // A function of NaN is a formal quantity, like `gamma(zoo)`.
        if m.data
            .iter()
            .any(|e| matches!(e.node(), crate::Node::Special(crate::Special::NaN)))
        {
            return Err(
                crate::Error::Polynomial("Cannot construct CRootOf object for nan".into()).into(),
            );
        }
        let n = m.rows;
        let nz: Vec<(usize, Expr)> = m
            .data
            .iter()
            .enumerate()
            .filter(|(_, e)| !e.is_zero())
            .map(|(i, e)| (i, e.clone()))
            .collect();
        let exprs: Vec<Expr> = nz.iter().map(|(_, e)| e.clone()).collect();
        let (dom, coefs) = if exprs.is_empty() {
            (Dom::QQ, vec![])
        } else {
            self.construct_domain_ext(&exprs, true, None, true)?
        };
        if dom.is_ex() {
            if let Some((lifted, backward)) = self.matrix_formal_nonfinite_entries(m)?
                && let Some(mut parts) = self.matrix_eigenvects_dom(&lifted)?
            {
                for part in &mut parts {
                    let basis = match part {
                        EigenPart::Rational { value, basis, .. } => {
                            *value = self.xreplace_one(value, &backward);
                            basis
                        }
                        EigenPart::Algebraic { minpoly, basis, .. } => {
                            *minpoly = self.xreplace_one(minpoly, &backward);
                            basis
                        }
                    };
                    for entry in basis.iter_mut().flatten() {
                        *entry = self.xreplace_one(entry, &backward);
                    }
                }
                return Ok(Some(parts));
            }
            return Ok(None);
        }
        let ground_ok = |d: &Dom| !(d.is_ex() || !d.is_exact());
        let ok = ground_ok(&dom)
            && match &dom {
                Dom::Poly(r) | Dom::Frac(r) => ground_ok(&r.dom),
                _ => true,
            };
        if !ok {
            return Err(MatrixError::NotImplemented(format!(
                "eigenvects over {} (SymPy uses an algebraic field or EX)",
                dom.name()
            )));
        }
        let k = dom.get_field();
        let mut a = vec![vec![k.zero(); n]; n];
        for ((i, _), c) in nz.into_iter().zip(coefs) {
            a[i / n][i % n] = k.convert_from(&c, &dom).map_err(poly_err)?;
        }
        let cp = berk_coeffs(&a, &k);
        let (_, factors) = dup_factor_list(&cp, &k).map_err(poly_err)?;
        // The domain takes log(2), log(3), and log(6) for independent
        // generators. Two of its eigenvalues can be the same number then, and
        // a pivot can be zero: only the general elimination tests for that.
        if matches!(dom, Dom::Poly(_) | Dom::Frac(_)) && exprs.iter().any(has_dependent_kinds) {
            for entry in exprs.iter().filter(|e| has_dependent_kinds(e)) {
                if self.vanishes(entry)? == Some(true) {
                    return Ok(None);
                }
            }
            let mut values = vec![];
            for (base, _) in factors.iter().filter(|(base, _)| base.len() == 2) {
                let ev = k.exquo(&k.neg(&base[1]), &base[0]).map_err(poly_err)?;
                values.push(if ev.is_zero() {
                    self.zero()
                } else {
                    dom_coef_to_expr(self, &ev, &k)
                });
            }
            for (i, x) in values.iter().enumerate() {
                for y in &values[..i] {
                    let difference = unknown_constants(self, &self.sub_(x, y))?;
                    if self.vanishes(&difference)? != Some(false) {
                        return Ok(None);
                    }
                }
            }
        }
        let to_expr = |c: &Coef| {
            if c.is_zero() {
                self.zero()
            } else {
                dom_coef_to_expr(self, c, &k)
            }
        };
        let mut out = vec![];
        let mut dummy: Option<Expr> = None;
        for (base, exp) in factors {
            if base.len() == 2 {
                let ev = k.exquo(&k.neg(&base[1]), &base[0]).map_err(poly_err)?;
                let mut b = a.clone();
                for (i, row) in b.iter_mut().enumerate() {
                    row[i] = k.sub(&row[i], &ev);
                }
                let basis = nullspace(&k, b, n)?;
                out.push(EigenPart::Rational {
                    value: to_expr(&ev),
                    multiplicity: exp,
                    basis: basis
                        .iter()
                        .map(|v| v.iter().map(to_expr).collect())
                        .collect(),
                });
            } else {
                let l = dummy
                    .get_or_insert_with(|| self.dummy(Some("lambda"), &[], None).expect("a dummy"))
                    .clone();
                let poly_expr = |p: &[Coef]| {
                    let d = p.len().saturating_sub(1);
                    let terms = p
                        .iter()
                        .enumerate()
                        .filter(|(_, c)| !c.is_zero())
                        .map(|(i, c)| {
                            self.mul_(vec![to_expr(c), self.pow_(&l, &self.int((d - i) as i64))])
                        })
                        .collect();
                    self.add_(terms)
                };
                let minpoly = poly_expr(&base);
                let extension = Dom::FinExt(Arc::new(bela_polys::finext::FinExtDom {
                    dom: k.clone(),
                    modulus: base.clone(),
                    symbol: expr_gen(&l),
                    mod_str: minpoly.to_string(),
                }));
                let mut b: Vec<Vec<Coef>> = a
                    .iter()
                    .map(|row| {
                        row.iter()
                            .map(|c| {
                                bela_polys::finext::ext(if c.is_zero() {
                                    vec![]
                                } else {
                                    vec![c.clone()]
                                })
                            })
                            .collect()
                    })
                    .collect();
                let lam = bela_polys::finext::ext(vec![k.one(), k.zero()]);
                for (i, row) in b.iter_mut().enumerate() {
                    row[i] = extension.sub(&row[i], &lam);
                }
                let basis = nullspace(&extension, b, n)?;
                out.push(EigenPart::Algebraic {
                    minpoly,
                    symbol: l.clone(),
                    degree: base.len() - 1,
                    multiplicity: exp,
                    basis: basis
                        .iter()
                        .map(|v| {
                            v.iter()
                                .map(|p| match p {
                                    Coef::FinExt(rep) => poly_expr(rep),
                                    _ => unreachable!("finite extension basis"),
                                })
                                .collect()
                        })
                        .collect(),
                });
            }
        }
        Ok(Some(out))
    }
}
