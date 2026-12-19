//! `DomainMatrix`'s own logic over its `rep`
//! (`sympy/polys/matrices/domainmatrix.py`): unifying domains and formats,
//! the arithmetic operators, and the methods built on the formats'
//! algorithms (`nullspace`, `solve_den`, `adj_det`, ...).

use super::{DMError, DMResult, DMat, Rep, SMat};
use crate::densearith::{dup_mul_ground, dup_quo_ground};
use crate::densetools::{dup_content, dup_primitive};
use crate::domain::{Coef, Dom};

fn fmt_name(r: &Rep) -> &'static str {
    if r.is_dense() { "dense" } else { "sparse" }
}

impl Rep {
    pub fn zeros_like(&self, rows: usize, cols: usize, k: &Dom) -> Rep {
        Rep::Sparse(SMat::zeros(rows, cols, k))
    }

    pub fn to_fmt(&self, dense: bool) -> Rep {
        match (self, dense) {
            (Rep::Dense(_), true) | (Rep::Sparse(_), false) => self.clone(),
            (_, true) => Rep::Dense(self.to_dense()),
            (_, false) => Rep::Sparse(self.to_sparse()),
        }
    }

    /// `DomainMatrix._unify_domain(*matrices)`.
    pub fn unify_domains(ms: &[Rep]) -> DMResult<Vec<Rep>> {
        let first = ms[0].dom().clone();
        if ms.iter().all(|m| *m.dom() == first) {
            return Ok(ms.to_vec());
        }
        let mut k = first;
        for m in &ms[1..] {
            k = k.unify(m.dom(), None)?;
        }
        ms.iter().map(|m| m.convert_to(&k)).collect()
    }

    /// `DomainMatrix.unify(*others, fmt=...)` (`fmt`: `Some(true)` dense).
    pub fn unify_all(ms: &[Rep], fmt: Option<bool>) -> DMResult<Vec<Rep>> {
        let ms = Rep::unify_domains(ms)?;
        match fmt {
            Some(dense) if !ms.iter().all(|m| m.is_dense() == ms[0].is_dense()) => {
                Ok(ms.iter().map(|m| m.to_fmt(dense)).collect())
            }
            _ => Ok(ms),
        }
    }

    /// `A._check(op, B, ashape, bshape)`.
    pub fn check(
        &self,
        op: &str,
        b: &Rep,
        ashape: (usize, usize),
        bshape: (usize, usize),
    ) -> DMResult<()> {
        if self.dom() != b.dom() {
            return Err(DMError::Domain(format!(
                "Domain mismatch: {} {op} {}",
                self.dom().name(),
                b.dom().name()
            )));
        }
        if ashape != bshape {
            return Err(DMError::Shape(format!(
                "Shape mismatch: {:?} {op} {:?}",
                self.shape(),
                b.shape()
            )));
        }
        if self.is_dense() != b.is_dense() {
            return Err(DMError::Format(format!(
                "Format mismatch: {} {op} {}",
                fmt_name(self),
                fmt_name(b)
            )));
        }
        Ok(())
    }

    pub fn add(&self, b: &Rep) -> DMResult<Rep> {
        self.check("+", b, self.shape(), b.shape())?;
        Ok(match (self, b) {
            (Rep::Dense(x), Rep::Dense(y)) => Rep::Dense(x.add(y)?),
            (Rep::Sparse(x), Rep::Sparse(y)) => Rep::Sparse(x.add(y)),
            _ => unreachable!("checked"),
        })
    }

    pub fn sub(&self, b: &Rep) -> DMResult<Rep> {
        self.check("-", b, self.shape(), b.shape())?;
        Ok(match (self, b) {
            (Rep::Dense(x), Rep::Dense(y)) => Rep::Dense(x.sub(y)?),
            (Rep::Sparse(x), Rep::Sparse(y)) => Rep::Sparse(x.sub(y)),
            _ => unreachable!("checked"),
        })
    }

    pub fn neg(&self) -> Rep {
        match self {
            Rep::Dense(x) => Rep::Dense(x.neg()),
            Rep::Sparse(x) => Rep::Sparse(x.neg()),
        }
    }

    pub fn matmul(&self, b: &Rep) -> DMResult<Rep> {
        self.check("*", b, (0, self.shape().1), (0, b.shape().0))?;
        Ok(match (self, b) {
            (Rep::Dense(x), Rep::Dense(y)) => Rep::Dense(x.matmul(y)?),
            (Rep::Sparse(x), Rep::Sparse(y)) => Rep::Sparse(x.matmul(y)?),
            _ => unreachable!("checked"),
        })
    }

    /// `A + B`, `A - B` and `A * B` of `DomainMatrix`: the domains unified
    /// and the formats made dense when they differ.
    pub fn op(&self, b: &Rep, op: char) -> DMResult<Rep> {
        let v = Rep::unify_all(&[self.clone(), b.clone()], Some(true))?;
        match op {
            '+' => v[0].add(&v[1]),
            '-' => v[0].sub(&v[1]),
            _ => v[0].matmul(&v[1]),
        }
    }

    /// `A._scalarmul(lamda, reverse)`.
    pub fn scalarmul(&self, lamda: &Coef, reverse: bool) -> Rep {
        let k = self.dom();
        let (m, n) = self.shape();
        if lamda.is_zero() && !k.is_exraw() {
            Rep::Sparse(SMat::zeros(m, n, k))
        } else if k.is_one(lamda) {
            self.clone()
        } else {
            self.mul_scalar(lamda, reverse)
        }
    }

    /// `A ** n`.
    pub fn pow(&self, n: i64) -> DMResult<Rep> {
        let (r, c) = self.shape();
        if r != c {
            return Err(DMError::NonSquare("Power of a nonsquare matrix".into()));
        }
        if n < 0 {
            return Err(DMError::NotImplemented("Negative powers".into()));
        }
        Ok(match n {
            0 => Rep::Sparse(SMat::eye(r, r, self.dom())),
            1 => self.clone(),
            _ if n % 2 == 1 => self.op(&self.pow(n - 1)?, '*')?,
            _ => {
                let s = self.pow(n / 2)?;
                s.op(&s, '*')?
            }
        })
    }

    pub fn transpose(&self) -> Rep {
        match self {
            Rep::Dense(d) => Rep::Dense(d.transpose()),
            Rep::Sparse(s) => Rep::Sparse(s.transpose()),
        }
    }

    /// `A.hstack(*B)`: in `A`'s format.
    pub fn hstack(&self, others: &[Rep]) -> DMResult<Rep> {
        let mut all = vec![self.clone()];
        all.extend(others.iter().cloned());
        let v = Rep::unify_all(&all, Some(self.is_dense()))?;
        Ok(match &v[0] {
            Rep::Dense(d) => {
                Rep::Dense(d.hstack(&v[1..].iter().map(Rep::to_dense).collect::<Vec<_>>()))
            }
            Rep::Sparse(s) => {
                Rep::Sparse(s.hstack(&v[1..].iter().map(Rep::to_sparse).collect::<Vec<_>>()))
            }
        })
    }

    /// `A.vstack(*B)`: dense when the formats differ.
    pub fn vstack(&self, others: &[Rep]) -> DMResult<Rep> {
        let mut all = vec![self.clone()];
        all.extend(others.iter().cloned());
        let v = Rep::unify_all(&all, Some(true))?;
        Ok(match &v[0] {
            Rep::Dense(d) => {
                Rep::Dense(d.vstack(&v[1..].iter().map(Rep::to_dense).collect::<Vec<_>>()))
            }
            Rep::Sparse(s) => {
                Rep::Sparse(s.vstack(&v[1..].iter().map(Rep::to_sparse).collect::<Vec<_>>()))
            }
        })
    }

    pub fn rank(&self) -> DMResult<usize> {
        Ok(super::rref::rref(self, "auto")?.1.len())
    }

    /// `A.nullspace(divide_last)`.
    pub fn nullspace(&self, divide_last: bool) -> DMResult<Rep> {
        let k = self.dom().clone();
        if divide_last && !k.is_field() {
            return Err(DMError::NotAField(
                "Cannot normalize vectors over a non-field".into(),
            ));
        }
        let (r, pivots) = if divide_last {
            super::rref::rref(self, "auto")?
        } else {
            let (r, den, pivots) = super::rref::rref_den(self, "auto", true)?;
            let u = k.canonical_unit(&den);
            let r = if k.is_one(&u) {
                r
            } else {
                r.scalarmul(&u, false)
            };
            (r, pivots)
        };
        Ok(r.nullspace_from_rref(Some(&pivots)))
    }

    /// The `IndexError`/`KeyError` SymPy's `nullspace_from_rref(pivots)`
    /// raises for pivots that don't fit the matrix (`None`: they fit).
    pub fn nullspace_pivots_fault(&self, pivots: &[usize]) -> Option<PivotFault> {
        let n = self.shape().1;
        if pivots.is_empty() {
            return None;
        }
        match self {
            Rep::Dense(d) => {
                let m = d.rows;
                if m == 0 || pivots[0] >= n {
                    return Some(PivotFault::Index);
                }
                let nonpivot = (0..n).any(|i| !pivots.contains(&i));
                let bad = pivots
                    .iter()
                    .enumerate()
                    .any(|(ii, &jj)| jj >= n || ii >= m);
                (nonpivot && bad).then_some(PivotFault::Index)
            }
            Rep::Sparse(s) => {
                if pivots.len() == n {
                    return None;
                }
                let Some(row0) = s.a.get(&0) else {
                    return Some(PivotFault::Key(0));
                };
                if !row0.contains_key(&pivots[0]) {
                    return Some(PivotFault::Key(pivots[0]));
                }
                let bad = s
                    .a
                    .iter()
                    .any(|(&i, ai)| i >= pivots.len() && ai.keys().any(|j| !pivots.contains(j)));
                bad.then_some(PivotFault::Index)
            }
        }
    }

    pub fn nullspace_from_rref(&self, pivots: Option<&[usize]>) -> Rep {
        match self {
            Rep::Dense(d) => Rep::Dense(d.nullspace_from_rref(pivots).0),
            Rep::Sparse(s) => Rep::Sparse(s.nullspace_from_rref(pivots).0),
        }
    }

    pub fn inv(&self) -> DMResult<Rep> {
        if !self.dom().is_field() {
            return Err(DMError::NotAField("Not a field".into()));
        }
        let (m, n) = self.shape();
        if m != n {
            return Err(DMError::NonSquare(String::new()));
        }
        Ok(match self {
            Rep::Dense(d) => Rep::Dense(d.inv()?),
            Rep::Sparse(s) => Rep::Sparse(s.to_dense().inv()?.to_sparse()),
        })
    }

    pub fn det(&self) -> DMResult<Coef> {
        let (m, n) = self.shape();
        if m != n {
            return Err(DMError::NonSquare(String::new()));
        }
        self.to_dense().det()
    }

    /// `A.adj_poly_det(cp)`.
    pub fn adj_poly_det(&self, cp: Option<Vec<Coef>>) -> DMResult<(Vec<Coef>, Coef)> {
        let (m, n) = self.shape();
        if m != n {
            return Err(DMError::NonSquare("Matrix must be square".into()));
        }
        let k = self.dom().clone();
        let cp = match cp {
            Some(c) => c,
            None => self.charpoly()?,
        };
        let last = cp.last().cloned().unwrap_or_else(|| k.zero());
        if cp.len() % 2 == 1 {
            let f = cp[..cp.len() - 1].iter().map(|c| k.neg(c)).collect();
            Ok((f, last))
        } else {
            Ok((cp[..cp.len() - 1].to_vec(), k.neg(&last)))
        }
    }

    /// `A.eval_poly(p)`.
    pub fn eval_poly(&self, p: &[Coef]) -> DMResult<Rep> {
        let (m, n) = self.shape();
        if m != n {
            return Err(DMError::NonSquare("Matrix must be square".into()));
        }
        let k = self.dom().clone();
        let eye = Rep::Sparse(SMat::eye(m, m, &k));
        if p.is_empty() {
            return Ok(Rep::Sparse(SMat::zeros(m, n, &k)));
        }
        let mut pa = eye.scalarmul(&p[0], true);
        for pi in &p[1..] {
            pa = self.op(&pa, '*')?.op(&eye.scalarmul(pi, true), '+')?;
        }
        Ok(pa)
    }

    /// `A.eval_poly_mul(p, B)`.
    pub fn eval_poly_mul(&self, p: &[Coef], b: &Rep) -> DMResult<Rep> {
        let (m, n) = self.shape();
        let (mb, nb) = b.shape();
        if m != n {
            return Err(DMError::NonSquare("Matrix must be square".into()));
        }
        if mb != n {
            return Err(DMError::Shape("Matrices are not aligned".into()));
        }
        if self.dom() != b.dom() {
            return Err(DMError::Domain("Matrices must have the same domain".into()));
        }
        if p.is_empty() {
            let z = SMat::zeros(mb, nb, b.dom());
            return Ok(if b.is_dense() {
                Rep::Dense(z.to_dense())
            } else {
                Rep::Sparse(z)
            });
        }
        let mut pab = b.scalarmul(&p[0], true);
        for pi in &p[1..] {
            pab = self.op(&pab, '*')?.op(&b.scalarmul(pi, true), '+')?;
        }
        Ok(pab)
    }

    /// `A.solve_den_charpoly(b, cp, check)`.
    pub fn solve_den_charpoly(
        &self,
        b: &Rep,
        cp: Option<Vec<Coef>>,
        check: bool,
    ) -> DMResult<(Rep, Coef)> {
        // `A, b = self.unify(b)`, then `self`'s adjugate polynomial applied
        // to the unified `b`, as SymPy computes it.
        let v = Rep::unify_all(&[self.clone(), b.clone()], None)?;
        let b = &v[1];
        let (m, n) = self.shape();
        let (mb, _) = b.shape();
        if m != n {
            return Err(DMError::NonSquare("Matrix must be square".into()));
        }
        if mb != m {
            return Err(DMError::Shape(
                "Matrix and vector must have the same number of rows".into(),
            ));
        }
        let (f, det) = self.adj_poly_det(cp)?;
        if check && det.is_zero() {
            return Err(DMError::NonInvertible("Matrix is not invertible".into()));
        }
        Ok((self.eval_poly_mul(&f, b)?, det))
    }

    /// `A.solve_den_rref(b)`.
    pub fn solve_den_rref(&self, b: &Rep) -> DMResult<(Rep, Coef)> {
        let (m, n) = self.shape();
        let (bm, bn) = b.shape();
        if m != bm {
            return Err(DMError::Shape("Matrix equation shape mismatch.".into()));
        }
        if m < n {
            return Err(DMError::Shape("Underdetermined matrix equation.".into()));
        }
        let aug = self.hstack(std::slice::from_ref(b))?;
        let (r, den, pivots) = super::rref::rref_den(&aug, "auto", true)?;
        if pivots.len() != n || pivots.last().is_some_and(|&p| p >= n) {
            return Err(DMError::NonInvertible("Non-unique solution.".into()));
        }
        let rows: Vec<usize> = (0..n).collect();
        let cols: Vec<usize> = (n..n + bn).collect();
        Ok((r.extract(&rows, &cols), den))
    }

    /// `A.solve_den(b, method)`.
    pub fn solve_den(&self, b: &Rep, method: Option<&str>) -> DMResult<(Rep, Coef)> {
        let (m, n) = self.shape();
        let (bm, _) = b.shape();
        if m != bm {
            return Err(DMError::Shape("Matrix equation shape mismatch.".into()));
        }
        match method.unwrap_or("rref") {
            "charpoly" if m != n => Err(DMError::NonSquare(
                "method='charpoly' requires a square matrix.".into(),
            )),
            "charpoly" => self.solve_den_charpoly(b, None, true),
            "rref" => self.solve_den_rref(b),
            _ => Err(DMError::BadInput(
                "method should be 'rref' or 'charpoly'".into(),
            )),
        }
    }

    /// `A.adj_det()`.
    pub fn adj_det(&self) -> DMResult<(Rep, Coef)> {
        let (m, _) = self.shape();
        let eye = Rep::Sparse(SMat::eye(m, m, self.dom()));
        let (adj, det) = self.solve_den_charpoly(&eye, None, false)?;
        Ok((
            if self.is_dense() {
                adj.to_fmt(true)
            } else {
                adj
            },
            det,
        ))
    }

    pub fn lu(&self) -> DMResult<super::Lu<Rep>> {
        if !self.dom().is_field() {
            return Err(DMError::NotAField("Not a field".into()));
        }
        let (l, u, s) = self.to_dense().lu()?;
        Ok(if self.is_dense() {
            (Rep::Dense(l), Rep::Dense(u), s)
        } else {
            (Rep::Sparse(l.to_sparse()), Rep::Sparse(u.to_sparse()), s)
        })
    }

    pub fn lu_solve(&self, rhs: &Rep) -> DMResult<Rep> {
        if self.shape().0 != rhs.shape().0 {
            return Err(DMError::Shape("Shape".into()));
        }
        if !self.dom().is_field() {
            return Err(DMError::NotAField("Not a field".into()));
        }
        let x = self.to_dense().lu_solve(&rhs.to_dense())?;
        Ok(self.like(x))
    }

    fn like(&self, d: DMat) -> Rep {
        if self.is_dense() {
            Rep::Dense(d)
        } else {
            Rep::Sparse(d.to_sparse())
        }
    }

    pub fn qr(&self) -> DMResult<(Rep, Rep)> {
        let (q, r) = self.to_dense().qr()?;
        Ok((self.like(q), self.like(r)))
    }

    pub fn fflu(&self) -> DMResult<(Rep, Rep, Rep, Rep)> {
        let (p, l, d, u) = self.to_dense().fflu()?;
        Ok((self.like(p), self.like(l), self.like(d), self.like(u)))
    }

    /// `A.cancel_denom(denom)`.
    pub fn cancel_denom(&self, denom: &Coef) -> DMResult<(Rep, Coef)> {
        let k = self.dom().clone();
        if denom.is_zero() {
            return Err(DMError::ZeroDivision("denominator is zero".into()));
        }
        if k.is_one(denom) {
            return Ok((self.clone(), denom.clone()));
        }
        let (mut els, idx) = self.flat_nz();
        let u = if k.is_negative(denom) {
            k.neg(&k.one())
        } else {
            k.canonical_unit(denom)
        };
        let content = dup_content(&els, &k);
        let mut common = k.try_gcd(&content, denom)?;
        let mut denom = denom.clone();
        if !k.is_one(&content) {
            common = k.try_gcd(&content, &denom)?;
            if !k.is_one(&common) {
                els = dup_quo_ground(&els, &common, &k)?;
                denom = k.quo(&denom, &common)?;
            }
        }
        if !k.is_one(&u) {
            els = dup_mul_ground(&els, &u, &k);
            denom = k.mul(&u, &denom);
        } else if k.is_one(&common) {
            return Ok((self.clone(), denom));
        }
        Ok((self.from_flat_nz(els, &idx, &k), denom))
    }

    /// `A.cancel_denom_elementwise(denom)`.
    pub fn cancel_denom_elementwise(&self, denom: &Coef) -> DMResult<(Rep, Rep)> {
        let k = self.dom().clone();
        if denom.is_zero() {
            return Err(DMError::ZeroDivision("denominator is zero".into()));
        }
        let (m, n) = self.shape();
        if k.is_one(denom) {
            let ones = DMat::new(vec![vec![k.one(); n]; m], m, n, k.clone());
            return Ok((self.clone(), Rep::Dense(ones)));
        }
        let (els, idx) = self.flat_nz();
        let mut nums = vec![];
        let mut dens = vec![];
        for e in &els {
            let g = k.try_gcd(e, denom)?;
            nums.push(k.quo(e, &g)?);
            dens.push(k.quo(denom, &g)?);
        }
        Ok((
            self.from_flat_nz(nums, &idx, &k),
            self.from_flat_nz(dens, &idx, &k),
        ))
    }

    pub fn content(&self) -> Coef {
        let (els, _) = self.flat_nz();
        dup_content(&els, self.dom())
    }

    pub fn primitive(&self) -> DMResult<(Coef, Rep)> {
        let k = self.dom().clone();
        let (els, idx) = self.flat_nz();
        let (c, prims) = dup_primitive(&els, &k)?;
        Ok((c, self.from_flat_nz(prims, &idx, &k)))
    }
}

/// See [`Rep::nullspace_pivots_fault`]: a list `IndexError` or a dict
/// `KeyError` (the missing key).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PivotFault {
    Index,
    Key(usize),
}
