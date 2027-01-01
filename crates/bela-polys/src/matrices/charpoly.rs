//! `DomainMatrix.charpoly` and its parts: the characteristic polynomials
//! of the blocks of the strongly connected components, computed over the
//! ring with the denominators cleared.

use std::cmp::Ordering;

use super::{DMError, DMResult, Rep};
use crate::densearith::dup_mul;
use crate::densebasic::dup_convert;
use crate::densetools::dup_transform;
use crate::domain::{Coef, Dom};
use crate::floats as fl;

pub type Factors = Vec<(Vec<Coef>, usize)>;

impl Rep {
    /// The submatrix of the rows and columns `idx`.
    pub fn extract(&self, rows: &[usize], cols: &[usize]) -> Rep {
        match self {
            Rep::Dense(d) => Rep::Dense(d.extract(rows, cols)),
            Rep::Sparse(s) => Rep::Sparse(s.extract(rows, cols)),
        }
    }

    pub fn nnz(&self) -> usize {
        match self {
            Rep::Dense(d) => d.nnz(),
            Rep::Sparse(s) => s.nnz(),
        }
    }

    /// `M.rep.charpoly()` (Berkowitz in the matrix's format).
    pub fn charpoly_berk(&self) -> DMResult<Vec<Coef>> {
        match self {
            Rep::Dense(d) => d.charpoly(),
            Rep::Sparse(s) => {
                if s.rows != s.cols {
                    return Err(DMError::NonSquare("not square".into()));
                }
                Ok(s.charpoly())
            }
        }
    }

    /// `charpoly_base`: the characteristic polynomial of one block.
    pub fn charpoly_base(&self) -> DMResult<Vec<Coef>> {
        let k = self.dom().clone();
        let n = self.shape().0;
        let density = self.nnz() as f64 / (n * n) as f64;
        let m = if density < 0.5 {
            Rep::Sparse(self.to_sparse())
        } else {
            Rep::Dense(self.to_dense())
        };
        if k.is_field() && k.has_assoc_ring() {
            let (d, mr) = m.clear_denoms(true)?;
            let kr = mr.dom().clone();
            let cp = mr.charpoly_berk()?;
            let cp = dup_convert(&cp, &kr, &k);
            let p = vec![k.one(), k.zero()];
            let dk = k.convert_from(&d, &kr)?;
            let q = vec![k.exquo(&k.one(), &dk)?];
            return Ok(dup_transform(&cp, &p, &q, &k));
        }
        m.charpoly_berk()
    }

    /// The strongly connected components of a square matrix's graph.
    pub fn scc(&self) -> DMResult<Vec<Vec<usize>>> {
        let (m, n) = self.shape();
        if m != n {
            return Err(DMError::NonSquare("Matrix must be square for scc".into()));
        }
        Ok(self.to_sparse().scc())
    }

    /// `charpoly_factor_blocks`.
    pub fn charpoly_factor_blocks(&self) -> DMResult<Factors> {
        let (m, n) = self.shape();
        if m != n {
            return Err(DMError::NonSquare("not square".into()));
        }
        let mut fs = vec![];
        for idx in self.scc()? {
            fs.push((self.extract(&idx, &idx).charpoly_base()?, 1));
        }
        collect_factors(fs, self.dom())
    }

    /// `DomainMatrix.charpoly()`.
    pub fn charpoly(&self) -> DMResult<Vec<Coef>> {
        let k = self.dom().clone();
        let mut cp = vec![k.one()];
        for (f, mult) in self.charpoly_factor_blocks()? {
            for _ in 0..mult {
                cp = dup_mul(&cp, &f, &k);
            }
        }
        Ok(cp)
    }
}

fn cmp_elems(a: &[Coef], b: &[Coef], k: &Dom) -> Ordering {
    for (x, y) in a.iter().zip(b) {
        if k.lt(x, y) {
            return Ordering::Less;
        }
        if k.lt(y, x) {
            return Ordering::Greater;
        }
    }
    a.len().cmp(&b.len())
}

/// A polynomial ring over `CC` (its `sort_key`s hold complex scalars).
fn over_cc(k: &Dom) -> bool {
    match k {
        Dom::CC(_) => true,
        Dom::Poly(r) => over_cc(&r.dom),
        _ => false,
    }
}

/// `a < b` for unequal elements of `k` where `Dom::lt` has no answer:
/// complex scalars, also as the coefficients of polynomials, which compare by
/// `(len(f), f.terms())`. Symbolic EXRAW relations can reject bool().
fn raw_lt(k: &Dom, a: &Coef, b: &Coef) -> DMResult<bool> {
    match (k, a, b) {
        (Dom::EXRAW(domain), Coef::Ex(a), Coef::Ex(b)) => Ok(domain.0.raw_lt(a, b)?),
        (Dom::Poly(r), Coef::Poly(a), Coef::Poly(b)) if over_cc(&r.dom) => {
            if a.terms.len() != b.terms.len() {
                return Ok(a.terms.len() < b.terms.len());
            }
            for ((m1, c1), (m2, c2)) in a.terms.iter().rev().zip(b.terms.iter().rev()) {
                if m1 != m2 {
                    return Ok(m1 < m2);
                }
                if c1 != c2 {
                    return raw_lt(&r.dom, c1, c2);
                }
            }
            Ok(false)
        }
        // As the Gaussian numbers: by the imaginary part, then the real one.
        (Dom::CC(_), Coef::Cplx(a, _), Coef::Cplx(b, _)) => Ok(fl::r_cmp(&a.1, &b.1)
            .then_with(|| fl::r_cmp(&a.0, &b.0))
            .is_lt()),
        _ => Ok(k.lt(a, b)),
    }
}

/// `_collect_factors`: equal factors merged, sorted as `_sort_factors`.
pub fn collect_factors(fs: Factors, k: &Dom) -> DMResult<Factors> {
    let mut out: Factors = vec![];
    for (f, e) in fs {
        match out.iter_mut().find(|(g, _)| *g == f) {
            Some((_, m)) => *m += e,
            None => out.push((f, e)),
        }
    }
    // EXRAW expressions have structural sort keys, not a numerical order.
    // In particular, characteristic polynomials over complex expressions
    // must not attempt an ordered comparison of their coefficients (#28805).
    if matches!(k, Dom::CC(_)) || over_cc(k) {
        // Python's list comparison skips equal elements, then compares the
        // raw scalars. Symbolic EXRAW relations can reject bool(), and
        // don't use EX's structural keys.
        // Keep the fallible sort local to these exceptional domains.
        for i in 1..out.len() {
            let mut j = i;
            while j > 0 {
                let (f, n) = &out[j];
                let (g, m) = &out[j - 1];
                let mut cmp = f.len().cmp(&g.len()).then(n.cmp(m));
                if cmp == Ordering::Equal {
                    for (a, b) in f.iter().zip(g) {
                        if a != b {
                            cmp = if raw_lt(k, a, b)? {
                                Ordering::Less
                            } else {
                                Ordering::Greater
                            };
                            break;
                        }
                    }
                }
                if cmp != Ordering::Less {
                    break;
                }
                out.swap(j, j - 1);
                j -= 1;
            }
        }
    } else {
        out.sort_by(|(f, n), (g, m)| {
            f.len()
                .cmp(&g.len())
                .then(n.cmp(m))
                .then_with(|| cmp_elems(f, g, k))
        });
    }
    Ok(out)
}
