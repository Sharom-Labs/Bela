//! The paths of SymPy's matrices that convert to a `DomainMatrix` over the
//! domain `construct_domain` picks (`RepMatrix.to_DM`): the default `inv`
//! (`_inv_DM`) and `charpoly`.
//!
//! Over an exact domain the results are canonical elements (rational
//! functions in lowest terms, ...), so any exact elimination gives SymPy's
//! values; only their conversion back to expressions must match.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::DomainsContext as _;
use bela_polytools::prelude::PolyApiDomainConversionContext as _;
use bela_polytools::prelude::PolyDomainsContext as _;

use super::{MResult, Matrix, MatrixError, falsy};
use crate::expr::Expr;
use crate::hash::ExprMap;
use crate::{Node, Number};
use bela_polys::domain::{Coef, Dom};
use bela_polys::matrices::{DMError, Rep, SMat, SRow};
use bela_polytools::poly::coef_to_expr;
use bela_polytools::poly::gen_expr;
use bela_polytools::poly::poly_err;

pub mod power;
pub mod symbolic;

/// A domain as `(ground name, "[]" | "()" | "", generators)`.
pub type DomainName = (String, &'static str, Vec<Expr>);

/// A dense matrix of domain elements.
pub(crate) struct DM {
    pub rows: usize,
    pub cols: usize,
    pub data: Vec<Coef>,
    pub dom: Dom,
}

impl DM {
    fn get(&self, i: usize, j: usize) -> &Coef {
        &self.data[i * self.cols + j]
    }

    /// The matrix as `bela_polys`' `DomainMatrix` representation, in the
    /// sparse format that `M.to_DM()` gives.
    fn to_rep(&self) -> Rep {
        let mut a = std::collections::BTreeMap::new();
        for i in 0..self.rows {
            let row: SRow = (0..self.cols)
                .filter(|&j| !self.get(i, j).is_zero())
                .map(|j| (j, self.get(i, j).clone()))
                .collect();
            if !row.is_empty() {
                a.insert(i, row);
            }
        }
        Rep::Sparse(SMat::new(a, self.rows, self.cols, self.dom.clone()))
    }
}

/// Exact 3×3 inverse numerators and their common denominator. Using cyclic
/// row/column indices incorporates the cofactor sign without an extra pass.
fn adjugate_3(a: &Rep) -> MResult<(Rep, Coef)> {
    let a = a.to_dense();
    let k = &a.dom;
    let adj: Vec<Vec<_>> = (0..3)
        .map(|i| {
            (0..3)
                .map(|j| {
                    let (r, s) = ((j + 1) % 3, (j + 2) % 3);
                    let (c, d) = ((i + 1) % 3, (i + 2) % 3);
                    k.sub(
                        &k.mul(&a.a[r][c], &a.a[s][d]),
                        &k.mul(&a.a[r][d], &a.a[s][c]),
                    )
                })
                .collect()
        })
        .collect();
    let det = (0..3).fold(k.zero(), |acc, j| {
        k.add(&acc, &k.mul(&a.a[0][j], &adj[j][0]))
    });
    if det.is_zero() {
        return Err(dm_err(DMError::NonInvertible(
            "Matrix is not invertible".into(),
        )));
    }
    Ok((
        Rep::Dense(bela_polys::matrices::DMat::new(adj, 3, 3, k.clone())),
        det,
    ))
}

/// A `DomainMatrix` error of the inexact paths.
pub(super) fn dm_err(e: DMError) -> MatrixError {
    match e {
        DMError::NonInvertible(_) => {
            MatrixError::NonInvertible("Matrix det == 0; not invertible.".into())
        }
        DMError::Poly(e) => poly_err(e).into(),
        DMError::PyType(message) => crate::Error::Type(message).into(),
        e => MatrixError::NotImplemented(format!("DomainMatrix: {e}")),
    }
}

/// A coefficient power that cannot be materialized by the polynomial
/// backend. Domain inference can still read its arbitrary-precision exponent.
fn has_wide_power(e: &Expr) -> bool {
    if e.args().is_empty() {
        return false;
    }
    let mut pending = vec![e];
    while let Some(e) = pending.pop() {
        if let Node::Pow([_, exponent]) = e.node()
            && let Node::Number(Number::Integer(n)) = exponent.node()
            && !bela_polytools::poly::monom_exponent_fits(n)
        {
            return true;
        }
        pending.extend(e.args());
    }
    false
}

/// The inverse over `RR` as SymPy computes it: `ddm_irref` of `[A | I]`
/// with partial pivoting (`solve_den_rref` with method `GJ`), or `None`
/// when the solution isn't unique.
fn dm_inverse_rr(dm: &DM) -> bela_polys::domain::PResult<Option<DM>> {
    let k = &dm.dom;
    let n = dm.rows;
    let w = 2 * n;
    let mut a: Vec<Vec<Coef>> = (0..n)
        .map(|i| {
            let mut row: Vec<Coef> = (0..n).map(|j| dm.get(i, j).clone()).collect();
            row.extend((0..n).map(|j| if i == j { k.one() } else { k.zero() }));
            row
        })
        .collect();
    let m = n;
    let mut i = 0;
    let mut pivots = vec![];
    if m > 0 {
        for j in 0..w {
            let mut ip = i;
            let mut best = k.abs(&a[i][j]);
            for (r, row) in a.iter().enumerate().skip(i + 1) {
                let v = k.abs(&row[j]);
                if k.lt(&best, &v) {
                    best = v;
                    ip = r;
                }
            }
            a.swap(i, ip);
            if a[i][j].is_zero() {
                match (i + 1..m).find(|&r| !a[r][j].is_zero()) {
                    Some(r) => a.swap(i, r),
                    None => continue,
                }
            }
            let inv = k.exquo(&k.one(), &a[i][j])?;
            for e in &mut a[i][j..w] {
                *e = k.mul(e, &inv);
            }
            let ai = a[i].clone();
            for (r, ak) in a.iter_mut().enumerate() {
                if r == i || ak[j].is_zero() {
                    continue;
                }
                let akj = ak[j].clone();
                ak[j] = k.sub(&ak[j], &akj);
                for l in j + 1..w {
                    ak[l] = k.sub(&ak[l], &k.mul(&akj, &ai[l]));
                }
            }
            pivots.push(j);
            i += 1;
            if i >= m {
                break;
            }
        }
    }
    if pivots.len() != n || pivots.last().is_some_and(|&p| p >= n) {
        return Ok(None);
    }
    let data = a.into_iter().flat_map(|r| r[n..].to_vec()).collect();
    Ok(Some(DM {
        rows: n,
        cols: n,
        data,
        dom: k.clone(),
    }))
}

/// The Berkowitz algorithm over a ring: the coefficients of `det(t*I - M)`,
/// highest degree first.
fn berk(m: &DM) -> Vec<Coef> {
    let k = &m.dom;
    let n = m.rows;
    if n == 0 {
        return vec![k.one()];
    }
    if n == 1 {
        return vec![k.one(), k.neg(m.get(0, 0))];
    }
    let a = m.get(0, 0);
    let r: Vec<Coef> = (1..n).map(|j| m.get(0, j).clone()).collect();
    let c: Vec<Coef> = (1..n).map(|i| m.get(i, 0).clone()).collect();
    let sub = DM {
        rows: n - 1,
        cols: n - 1,
        data: (1..n)
            .flat_map(|i| (1..n).map(move |j| (i, j)))
            .map(|(i, j)| m.get(i, j).clone())
            .collect(),
        dom: k.clone(),
    };
    // Sums of products accumulate in place (`Dom::dot`): adding term by
    // term rebuilt each partial sum, quadratic in the entries' size.
    let matvec = |v: &[Coef]| -> Vec<Coef> {
        (0..n - 1)
            .map(|i| k.dot((0..n - 1).map(|j| (sub.get(i, j), &v[j]))))
            .collect()
    };
    let dot = |x: &[Coef], y: &[Coef]| -> Coef { k.dot(x.iter().zip(y)) };
    let mut diags = vec![c];
    for i in 0..n - 2 {
        let next = matvec(&diags[i]);
        diags.push(next);
    }
    let mut d = vec![k.one(), k.neg(a)];
    for v in &diags {
        d.push(k.neg(&dot(&r, v)));
    }
    let v = berk(&sub);
    // The (n+1) x n lower triangular Toeplitz matrix of `d` times `v`.
    (0..=n)
        .map(|i| k.dot((0..n).filter(|&j| j <= i).map(|j| (&d[i - j], &v[j]))))
        .collect()
}

/// The characteristic polynomial of a square matrix over `k`, highest
/// degree first.
pub(crate) fn berk_coeffs(a: &[Vec<Coef>], k: &Dom) -> Vec<Coef> {
    let n = a.len();
    berk(&DM {
        rows: n,
        cols: n,
        data: a.iter().flatten().cloned().collect(),
        dom: k.clone(),
    })
}

#[cfg(test)]
#[path = "dm/fuzz_nonfinite_inverse_tests.rs"]
mod fuzz_nonfinite_inverse_tests;

#[cfg(test)]
#[path = "dm/fuzz_nonfinite_spectral_tests.rs"]
mod fuzz_nonfinite_spectral_tests;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait DmContext {
    /// `M.inv()` with the default method: `DM` when the entries have a
    /// domain other than `EX`, otherwise Gaussian elimination.
    fn matrix_inv(&self, m: &Matrix) -> MResult<Matrix>;
    /// `M.inv(method='DM')`: as the default, but `EX` is an error.
    fn matrix_inv_method_dm(&self, m: &Matrix) -> MResult<Matrix>;
    /// `M.inverse_ADJ()`: the adjugate over the determinant.
    fn matrix_inverse_adj(&self, m: &Matrix) -> MResult<Matrix>;
    /// `M.charpoly(x)` as a polynomial in `x` over the entries' domain.
    fn matrix_charpoly_poly(&self, m: &Matrix, x: &Expr) -> MResult<bela_polytools::poly::Poly>;
    /// The characteristic polynomial's coefficients (highest degree first)
    /// as expressions, and their domain, as `M.charpoly()` computes them
    /// with `DomainMatrix.charpoly`. The domain is given as its ground
    /// domain's name, `"[]"` or `"()"` for a polynomial ring or fraction
    /// field (else `""`), and the generators.
    fn matrix_charpoly(&self, m: &Matrix) -> MResult<(Vec<Expr>, DomainName)>;
}

impl DmContext for crate::Context {
    fn matrix_inv(&self, m: &Matrix) -> MResult<Matrix> {
        if !m.is_square() {
            return Err(MatrixError::NonSquare(
                "A Matrix must be square to invert.".into(),
            ));
        }
        match self.matrix_to_dm(m)? {
            None => match self.matrix_inv_formal_nonfinite(m)? {
                Some(inverse) => Ok(inverse),
                None => self.matrix_inverse_ge(m),
            },
            Some(dm) => self.matrix_inv_dm(&dm),
        }
    }
    fn matrix_inv_method_dm(&self, m: &Matrix) -> MResult<Matrix> {
        if !m.is_square() {
            return Err(MatrixError::NonSquare(
                "A Matrix must be square to invert.".into(),
            ));
        }
        match self.matrix_to_dm(m)? {
            None => Err(MatrixError::NotImplemented("inv over EX".into())),
            Some(dm) => self.matrix_inv_dm(&dm),
        }
    }
    fn matrix_inverse_adj(&self, m: &Matrix) -> MResult<Matrix> {
        if !m.is_square() {
            return Err(MatrixError::NonSquare(
                "A Matrix must be square to invert.".into(),
            ));
        }
        let d = self.verify_invertible(m)?;
        let adj = self.matrix_adjugate(m, super::DetMethod::Berkowitz)?;
        Ok(self.matrix_scalar_mul(&adj, &self.op_div(&self.one(), &d), false))
    }
    fn matrix_charpoly_poly(&self, m: &Matrix, x: &Expr) -> MResult<bela_polytools::poly::Poly> {
        if !m.is_square() {
            return Err(MatrixError::NonSquare(String::new()));
        }
        let Some(dm) = self.matrix_to_charpoly_dm(m)? else {
            // PurePoly(berk_vector, x): the domain constructed from the
            // coefficients, which are kept as they are (not expanded).
            let cs = self.charpoly_exraw(m)?;
            let (dom, coefs) = self.construct_domain(&cs)?;
            let coefs = bela_polys::densebasic::dup_strip(coefs);
            return Ok(bela_polytools::poly::Poly {
                rep: bela_polys::densebasic::Dmp::L(coefs),
                gens: vec![x.clone()],
                dom,
            });
        };
        let cp = if dm.dom.is_exact() {
            berk(&dm)
        } else {
            dm.to_rep().charpoly().map_err(dm_err)?
        };
        Ok(bela_polytools::poly::Poly {
            rep: bela_polys::densebasic::Dmp::L(cp),
            gens: vec![x.clone()],
            dom: dm.dom.clone(),
        })
    }
    fn matrix_charpoly(&self, m: &Matrix) -> MResult<(Vec<Expr>, DomainName)> {
        if !m.is_square() {
            return Err(MatrixError::NonSquare(String::new()));
        }
        let Some(dm) = self.matrix_to_charpoly_dm(m)? else {
            // The domain is then inferred from the coefficients.
            return Ok((self.charpoly_exraw(m)?, (String::new(), "", vec![])));
        };
        // Over an inexact domain the result depends on the order of
        // SymPy's block decomposition and sparse/dense Berkowitz steps,
        // which `DomainMatrix.charpoly` follows.
        let cp = if dm.dom.is_exact() {
            berk(&dm)
        } else {
            dm.to_rep().charpoly().map_err(dm_err)?
        };
        let coeffs = cp.iter().map(|c| coef_to_expr(self, c)).collect();
        let name = match &dm.dom {
            Dom::Poly(r) => (r.dom.name(), "[]", r.symbols.iter().map(gen_expr).collect()),
            Dom::Frac(r) => (r.dom.name(), "()", r.symbols.iter().map(gen_expr).collect()),
            d => (d.name(), "", vec![]),
        };
        Ok((coeffs, name))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait DmContextInternal {
    /// `M.to_DM()`: the matrix over the domain of its entries, or `None`
    /// when that is `EX` (SymPy's `EXRAW`).
    fn matrix_to_dm(&self, m: &Matrix) -> MResult<Option<DM>>;
    /// Convert for charpoly without materializing irrelevant wide powers.
    /// Off-SCC couplings never enter the characteristic polynomial, but still
    /// determine its original coefficient domain. Keep their nonzero graph
    /// edges (with unit weights) so inexact charpoly retains the same SCC
    /// traversal, block ordering, and sparse/dense arithmetic as DomainMatrix.
    fn matrix_to_charpoly_dm(&self, m: &Matrix) -> MResult<Option<DM>>;
    /// The inverse over the field of fractions of `dm`'s domain, or `None`
    /// when it is singular.
    fn dm_inverse(&self, dm: &DM) -> MResult<Option<DM>>;
    fn dm_to_matrix(&self, dm: &DM) -> Matrix;
    /// Temporarily lift literal nonfinite entries for the existing formal
    /// coefficient compatibility algorithms. Public domain inference is not
    /// changed; each caller must still require an eligible actual domain.
    fn matrix_formal_nonfinite_entries(
        &self,
        m: &Matrix,
    ) -> MResult<Option<(Matrix, ExprMap<Expr>)>>;
    /// Keep default inversion's formal-entry representation before
    /// specialization, not scalar operations such as 0*oo during elimination.
    fn matrix_inv_formal_nonfinite(&self, m: &Matrix) -> MResult<Option<Matrix>>;
    /// `_inv_DM(dM)`.
    fn matrix_inv_dm(&self, dm: &DM) -> MResult<Matrix>;
    /// `_inv_DM` over an inexact domain other than `RR` (`CC`, `RR[x]`,
    /// `RR(x)`, ...): the inverse and denominator (over the exact domain,
    /// `QQ[x]`, ..., but for `CC`), then divided over the field.
    fn matrix_inv_dm_inexact(&self, dm: &DM) -> MResult<Matrix>;
    /// `to_Matrix()` of a `DomainMatrix` representation.
    fn rep_to_matrix(&self, r: &Rep) -> Matrix;
    /// `_det_DOM(M)`: the determinant over the field of the domain that
    /// `construct_domain(field=True, extension=True)` gives the entries.
    /// bela has no algebraic number fields, so entries that would need
    /// one (or `EX`, or floats, whose results depend on the elimination
    /// order) aren't supported.
    fn matrix_det_domain(&self, m: &Matrix) -> MResult<Expr>;
    /// The coefficients of `M.charpoly()` over `EXRAW`: `DomainMatrix`'s
    /// charpoly with raw expression arithmetic, each coefficient then
    /// simplified (`_charpoly`'s `simplify`).
    fn charpoly_exraw(&self, m: &Matrix) -> MResult<Vec<Expr>>;
}

impl DmContextInternal for crate::Context {
    fn matrix_to_dm(&self, m: &Matrix) -> MResult<Option<DM>> {
        let nz: Vec<(usize, Expr)> = m
            .data
            .iter()
            .enumerate()
            .filter(|(_, e)| !e.is_zero())
            .map(|(i, e)| (i, e.clone()))
            .collect();
        let exprs: Vec<Expr> = nz.iter().map(|(_, e)| e.clone()).collect();
        let (dom, coefs) = if exprs.is_empty() {
            (Dom::ZZ, vec![])
        } else {
            self.construct_domain(&exprs)?
        };
        if dom.is_ex() {
            return Ok(None);
        }
        let mut data = vec![dom.zero(); m.data.len()];
        for ((i, _), c) in nz.into_iter().zip(coefs) {
            data[i] = c;
        }
        Ok(Some(DM {
            rows: m.rows,
            cols: m.cols,
            data,
            dom,
        }))
    }
    fn matrix_to_charpoly_dm(&self, m: &Matrix) -> MResult<Option<DM>> {
        if !m.data.iter().any(has_wide_power) {
            return self.matrix_to_dm(m);
        }
        let wide: Vec<bool> = m.data.iter().map(has_wide_power).collect();
        let mut component = vec![0; m.rows];
        for (id, indices) in self.matrix_scc(m)?.iter().enumerate() {
            for &index in indices {
                component[index] = id;
            }
        }
        // A needed coefficient still has to obey the backend's storage limits.
        if wide
            .iter()
            .enumerate()
            .any(|(i, &w)| w && component[i / m.cols] == component[i % m.cols])
        {
            return self.matrix_to_dm(m);
        }
        let entries: Vec<Expr> = m.data.iter().filter(|e| !e.is_zero()).cloned().collect();
        let dom = self.construct_domain_only(&entries)?;
        if dom.is_ex() {
            return Ok(None);
        }
        let data = m
            .data
            .iter()
            .zip(wide)
            .map(|(e, wide)| {
                if wide {
                    Ok(dom.one())
                } else {
                    self.sympy_to_coef(e, &dom)
                }
            })
            .collect::<crate::Result<Vec<_>>>()?;
        Ok(Some(DM {
            rows: m.rows,
            cols: m.cols,
            data,
            dom,
        }))
    }
    fn dm_inverse(&self, dm: &DM) -> MResult<Option<DM>> {
        let n = dm.rows;
        let f = dm.dom.get_field();
        let conv = |c: &Coef| f.convert_from(c, &dm.dom).map_err(poly_err);
        let w = 2 * n;
        let mut a: Vec<Coef> = Vec::with_capacity(n * w);
        for i in 0..n {
            for j in 0..n {
                a.push(conv(dm.get(i, j))?);
            }
            for j in 0..n {
                a.push(if i == j { f.one() } else { f.zero() });
            }
        }
        for col in 0..n {
            let Some(p) = (col..n).find(|&r| !a[r * w + col].is_zero()) else {
                return Ok(None);
            };
            if p != col {
                for k in 0..w {
                    a.swap(p * w + k, col * w + k);
                }
            }
            let piv = a[col * w + col].clone();
            for k in 0..w {
                let v = f.exquo(&a[col * w + k], &piv).map_err(poly_err)?;
                a[col * w + k] = v;
            }
            for r in 0..n {
                if r == col || a[r * w + col].is_zero() {
                    continue;
                }
                let factor = a[r * w + col].clone();
                for k in 0..w {
                    let v = f.sub(&a[r * w + k], &f.mul(&factor, &a[col * w + k]));
                    a[r * w + k] = v;
                }
            }
        }
        let data = (0..n)
            .flat_map(|i| a[i * w + n..(i + 1) * w].to_vec())
            .collect();
        Ok(Some(DM {
            rows: n,
            cols: n,
            data,
            dom: f,
        }))
    }
    fn dm_to_matrix(&self, dm: &DM) -> Matrix {
        // `to_Matrix` goes through the sparse format, which drops zeros.
        let data = dm
            .data
            .iter()
            .map(|c| {
                if c.is_zero() {
                    self.zero()
                } else {
                    coef_to_expr(self, c)
                }
            })
            .collect();
        Matrix::new(dm.rows, dm.cols, data)
    }
    fn matrix_formal_nonfinite_entries(
        &self,
        m: &Matrix,
    ) -> MResult<Option<(Matrix, ExprMap<Expr>)>> {
        use crate::expr::Special;

        let mut forward: ExprMap<Expr> = ExprMap::default();
        let mut backward: ExprMap<Expr> = ExprMap::default();
        for atom in crate::traverse::post_order(&m.data) {
            if !matches!(
                atom.node(),
                Node::Special(
                    Special::Infinity
                        | Special::NegativeInfinity
                        | Special::ComplexInfinity
                        | Special::NaN
                )
            ) || forward.contains_key(&atom)
            {
                continue;
            }
            let negative = atom == self.neg_(&self.oo());
            let positive = if negative { self.oo() } else { atom.clone() };
            let dummy = if let Some(dummy) = forward.get(&positive) {
                dummy.clone()
            } else {
                let dummy = self.dummy(Some("coefficient"), &[], None)?;
                forward.insert(positive.clone(), dummy.clone());
                backward.insert(dummy.clone(), positive);
                dummy
            };
            forward.insert(atom, if negative { self.neg_(&dummy) } else { dummy });
        }
        if backward.is_empty() {
            return Ok(None);
        }
        let lifted = Matrix::new(
            m.rows,
            m.cols,
            m.data
                .iter()
                .map(|e| self.xreplace_one(e, &forward))
                .collect(),
        );
        Ok(Some((lifted, backward)))
    }
    fn matrix_inv_formal_nonfinite(&self, m: &Matrix) -> MResult<Option<Matrix>> {
        let Some((lifted, backward)) = self.matrix_formal_nonfinite_entries(m)? else {
            return Ok(None);
        };
        // Opaque EX entries still do not supply a formal coefficient field.
        let Some(domain_matrix) = self.matrix_to_dm(&lifted)? else {
            return Ok(None);
        };
        let inverse = self.matrix_inv_dm(&domain_matrix)?;
        Ok(Some(Matrix::new(
            m.rows,
            m.cols,
            inverse
                .data
                .iter()
                .map(|e| self.xreplace_one(e, &backward))
                .collect(),
        )))
    }
    fn matrix_inv_dm(&self, dm: &DM) -> MResult<Matrix> {
        if bela_polytools::poly::hidden_zeros::may_hide_zeros(&dm.dom)
            && !self.has_regular_values(&self.dm_to_matrix(dm))?
        {
            let last = berk(dm).pop().unwrap_or_else(|| dm.dom.one());
            if self.vanishes_for_certain(&coef_to_expr(self, &last))? {
                return Err(MatrixError::NonInvertible(
                    "Matrix det == 0; not invertible.".into(),
                ));
            }
        }
        let inv = if matches!(dm.dom, Dom::RR(_)) {
            dm_inverse_rr(dm).map_err(poly_err)?
        } else if dm.dom.is_exact() && !matches!(dm.dom, Dom::Poly(_)) {
            self.dm_inverse(dm)?
        } else {
            // SymPy's own route (`inv_den`: fraction-free elimination in the
            // ring, one division at the end). For polynomial entries,
            // eliminating over the fraction field instead cancels a gcd
            // at every step (10x slower for a 10x10 symbolic tridiagonal).
            return self.matrix_inv_dm_inexact(dm);
        };
        match inv {
            None => Err(MatrixError::NonInvertible(
                "Matrix det == 0; not invertible.".into(),
            )),
            Some(inv) => Ok(self.dm_to_matrix(&inv)),
        }
    }
    fn matrix_inv_dm_inexact(&self, dm: &DM) -> MResult<Matrix> {
        let dom = dm.dom.clone();
        // `_use_exact_domain`: `CC` is inverted with partial pivoting as
        // it is, `RR[x]` and the like over `QQ[x]`.
        let use_exact = !matches!(dom, Dom::CC(_));
        let exact = if use_exact {
            dom.get_exact()
        } else {
            dom.clone()
        };
        let a = dm.to_rep().convert_to(&exact).map_err(dm_err)?;
        let n = dm.rows;
        let eye = Rep::Sparse(SMat::eye(n, n, &exact));
        let (dmi, den) =
            if n == 3 && matches!(&dom, Dom::Poly(r) if matches!(r.dom, Dom::ZZ | Dom::QQ)) {
                // For a 3×3 exact polynomial matrix the adjugate consists of
                // nine 2×2 minors. The fraction-free augmented solve computes
                // the same ratios, but multiplies degree-four intermediates and
                // then divides out a pivot. Never form those products here.
                adjugate_3(&a)?
            } else {
                a.solve_den(&eye, None).map_err(dm_err)?
            };
        if matches!(&dom, Dom::Poly(r) if matches!(r.dom, Dom::ZZ | Dom::QQ)) {
            let den_expr = coef_to_expr(self, &den);
            let mut data = Vec::with_capacity(n * n);
            for (i, row) in dmi.to_dense().a.iter().enumerate() {
                for (j, num) in row.iter().enumerate() {
                    // Off-diagonal cofactors of a symmetric matrix share the
                    // same reduced fraction, including its printed form.
                    let value = if i > j && num == &dmi.getitem(j, i) {
                        let previous: &Expr = &data[j * n + i];
                        previous.clone()
                    } else {
                        let fraction = bela_polys::domain::wide::fraction_from_polynomials(
                            num.clone(),
                            den.clone(),
                        )
                        .map_err(poly_err)?;
                        match (&fraction, &den) {
                            (Coef::Frac(f), Coef::Poly(d)) if &f.denom == d.as_ref() => {
                                let num = coef_to_expr(
                                    self,
                                    &Coef::Poly(std::sync::Arc::new(f.numer.clone())),
                                );
                                self.op_div(&num, &den_expr)
                            }
                            _ => coef_to_expr(self, &fraction),
                        }
                    };
                    data.push(value);
                }
            }
            return Ok(Matrix::new(n, n, data));
        }
        let (dmi, den) = if use_exact {
            (
                dmi.convert_to(&dom).map_err(dm_err)?,
                dom.convert_from(&den, &exact).map_err(poly_err)?,
            )
        } else {
            (dmi, den)
        };
        let dmi = if dom.is_field() {
            dmi
        } else {
            dmi.convert_to(&dom.get_field()).map_err(dm_err)?
        };
        let mi = dmi.div_scalar(&den, &dom).map_err(dm_err)?;
        Ok(self.rep_to_matrix(&mi))
    }
    fn rep_to_matrix(&self, r: &Rep) -> Matrix {
        let d = r.to_dense();
        let data =
            d.a.iter()
                .flatten()
                .map(|c| {
                    if c.is_zero() {
                        self.zero()
                    } else {
                        coef_to_expr(self, c)
                    }
                })
                .collect();
        Matrix::new(d.rows, d.cols, data)
    }
    fn matrix_det_domain(&self, m: &Matrix) -> MResult<Expr> {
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
            self.construct_domain_opt(&exprs, true, None)?
        };
        let algebraic = |d: &Dom| d.is_gaussian() || d.is_ex() || !d.is_exact();
        let ground_algebraic = match &dom {
            Dom::Poly(r) | Dom::Frac(r) => algebraic(&r.dom),
            _ => false,
        };
        // Elimination would take a zero that isn't written as one for a pivot.
        if algebraic(&dom)
            || ground_algebraic
            || bela_polytools::poly::hidden_zeros::may_hide_zeros(&dom)
        {
            return self.matrix_det_method(m, super::DetMethod::Berkowitz);
        }
        let f = dom.get_field();
        let n = m.rows;
        let mut a = vec![f.zero(); n * n];
        for ((i, _), c) in nz.into_iter().zip(coefs) {
            a[i] = f.convert_from(&c, &dom).map_err(poly_err)?;
        }
        let mut det = f.one();
        for col in 0..n {
            let Some(p) = (col..n).find(|&r| !a[r * n + col].is_zero()) else {
                return Ok(self.zero());
            };
            if p != col {
                for k in 0..n {
                    a.swap(p * n + k, col * n + k);
                }
                det = f.neg(&det);
            }
            let piv = a[col * n + col].clone();
            det = f.mul(&det, &piv);
            for r in col + 1..n {
                if a[r * n + col].is_zero() {
                    continue;
                }
                let factor = f.exquo(&a[r * n + col], &piv).map_err(poly_err)?;
                for k in col..n {
                    let v = f.sub(&a[r * n + k], &f.mul(&factor, &a[col * n + k]));
                    a[r * n + k] = v;
                }
            }
        }
        Ok(if det.is_zero() {
            self.zero()
        } else {
            coef_to_expr(self, &det)
        })
    }
    fn charpoly_exraw(&self, m: &Matrix) -> MResult<Vec<Expr>> {
        if let Some((lifted, backward)) = self.matrix_formal_nonfinite_entries(m)?
            && let Some(dm) = self.matrix_to_charpoly_dm(&lifted)?
        {
            let coefficients = if dm.dom.is_exact() {
                berk(&dm)
            } else {
                dm.to_rep().charpoly().map_err(dm_err)?
            };
            return Ok(coefficients
                .iter()
                .map(|coefficient| self.xreplace_one(&coef_to_expr(self, coefficient), &backward))
                .collect());
        }
        let dom = self.domain_exraw();
        let data = m
            .data
            .iter()
            .map(|e| {
                if falsy(e) {
                    Ok(dom.zero())
                } else {
                    bela_polytools::poly::expr_to_coef(e, &dom)
                }
            })
            .collect::<crate::Result<Vec<_>>>()?;
        let dm = DM {
            rows: m.rows,
            cols: m.cols,
            data,
            dom,
        };
        let cp = dm.to_rep().charpoly().map_err(dm_err)?;
        cp.iter()
            .map(|c| {
                let e = coef_to_expr(self, c);
                Ok(self.simplify(&e, Default::default())?)
            })
            .collect()
    }
}
