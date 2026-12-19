//! `DomainMatrix.rref` and `rref_den` (`sympy/polys/matrices/rref.py`):
//! the choice between Gauss-Jordan elimination over the field (`GJ`),
//! fraction-free elimination (`FF`) and clearing denominators first
//! (`CD`), and the format to eliminate in.

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::One as _;

use super::{DMError, DMResult, Rep, SMat};
use crate::domain::{Coef, Dom};

/// A method and whether it was asked for in dense form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    GJ,
    FF,
    CD,
}

/// `_dm_rref_choose_method(M, method, denominator=...)`: the method and
/// the format (`true` for dense) to use.
pub fn choose_method(m: &Rep, method: &str, denominator: bool) -> DMResult<(Method, bool)> {
    if method != "auto" {
        let (name, dense) = match method.strip_suffix("_dense") {
            Some(n) => (n, true),
            None => (method, false),
        };
        let mth = match name {
            "GJ" => Method::GJ,
            "FF" => Method::FF,
            "CD" => Method::CD,
            _ => {
                return Err(DMError::PyValue(format!(
                    "Unknown method for rref: {method}"
                )));
            }
        };
        return Ok((mth, dense));
    }
    let k = m.dom();
    Ok(match k {
        Dom::ZZ => (choose_zz(m), false),
        Dom::QQ => (choose_qq(m), false),
        Dom::RR(_) | Dom::CC(_) => (Method::GJ, true),
        Dom::EX(_) if m.is_dense() && !denominator => (Method::GJ, true),
        _ if denominator => (Method::FF, false),
        _ => (Method::GJ, false),
    })
}

/// `_dm_row_density(M)`: the mean number of nonzero elements of the
/// nonzero rows, their number and the number of columns.
fn row_density(m: &Rep) -> (f64, usize, usize) {
    let s = m.to_sparse();
    let ncols = s.cols;
    if s.a.is_empty() {
        return (0.0, 0, ncols);
    }
    let nrows_nz = s.a.len();
    let density = s.nnz() as f64 / nrows_nz as f64;
    (density, nrows_nz, ncols)
}

fn elements(m: &Rep) -> Vec<Coef> {
    m.to_sparse()
        .a
        .values()
        .flat_map(|r| r.values().cloned())
        .collect()
}

fn bit_length(n: &BigInt) -> u64 {
    n.bits()
}

fn choose_qq(m: &Rep) -> Method {
    let (density, _, ncols) = row_density(m);
    if density < (5.0f64).min(ncols as f64 / 2.0) {
        return Method::GJ;
    }
    let els = elements(m);
    let numer_bits = els
        .iter()
        .map(|e| match e {
            Coef::Rat(q) => bit_length(q.numer()),
            _ => 0,
        })
        .max()
        .unwrap_or(1);
    let mut lcm = BigInt::one();
    for e in &els {
        if let Coef::Rat(q) = e {
            lcm = lcm.lcm(q.denom());
            if bit_length(&lcm) > 5 * numer_bits {
                return Method::GJ;
            }
        }
    }
    if bit_length(&lcm) < 50 {
        Method::CD
    } else {
        Method::FF
    }
}

fn choose_zz(m: &Rep) -> Method {
    const PARAM: f64 = 10000.0;
    let (density, nrows_nz, ncols) = row_density(m);
    if nrows_nz < 10 {
        return if density < ncols as f64 / 2.0 {
            Method::GJ
        } else {
            Method::FF
        };
    }
    let nz = nrows_nz as f64;
    if density < 5.0 {
        return Method::GJ;
    } else if density > 5.0 + PARAM / nz {
        return Method::FF;
    }
    let bits = elements(m)
        .iter()
        .map(|e| match e {
            Coef::Int(n) => bit_length(n),
            _ => 0,
        })
        .max()
        .unwrap_or(1) as f64;
    let wideness = (2.0 / 3.0 * ncols as f64 / nz).max(1.0);
    let max_density = (5.0 + PARAM / (nz * bits * bits)) * wideness;
    if density < max_density {
        Method::GJ
    } else {
        Method::FF
    }
}

/// `_to_field(M)`.
fn to_field(m: &Rep) -> DMResult<Rep> {
    let f = m.dom().get_field();
    m.convert_to(&f)
}

/// `_dm_rref_GJ`.
fn rref_gj(m: &Rep) -> DMResult<(Rep, Vec<usize>)> {
    Ok(match m {
        Rep::Sparse(s) => {
            let (r, p) = s.rref()?;
            (Rep::Sparse(r), p)
        }
        Rep::Dense(d) => {
            let (r, p) = d.rref()?;
            (Rep::Dense(r), p)
        }
    })
}

/// `_dm_rref_den_FF`.
fn rref_den_ff(m: &Rep) -> DMResult<(Rep, Coef, Vec<usize>)> {
    Ok(match m {
        Rep::Sparse(s) => {
            let (r, d, p) = s.rref_den()?;
            (Rep::Sparse(r), d, p)
        }
        Rep::Dense(dm) => {
            let (r, d, p) = dm.rref_den()?;
            (Rep::Dense(r), d, p)
        }
    })
}

fn to_fmt(m: &Rep, dense: bool) -> Rep {
    match (m, dense) {
        (Rep::Dense(_), true) | (Rep::Sparse(_), false) => m.clone(),
        (_, true) => Rep::Dense(m.to_dense()),
        (_, false) => Rep::Sparse(m.to_sparse()),
    }
}

/// `DomainMatrix.rref(method=...)`.
pub fn rref(m: &Rep, method: &str) -> DMResult<(Rep, Vec<usize>)> {
    let (method, dense) = choose_method(m, method, false)?;
    let old_dense = m.is_dense();
    let mm = to_fmt(m, dense);
    let (r, pivots) = match method {
        Method::GJ => rref_gj(&to_field(&mm)?)?,
        Method::FF => {
            let (r, den, p) = rref_den_ff(&mm)?;
            (to_field(&r)?.div_scalar(&den, mm.dom())?, p)
        }
        Method::CD => {
            let (_, mr) = mm.clear_denoms_rowwise(true)?;
            let (r, den, p) = rref_den_ff(&mr)?;
            (to_field(&r)?.div_scalar(&den, mr.dom())?, p)
        }
    };
    Ok((to_fmt(&r, old_dense), pivots))
}

/// `DomainMatrix.rref_den(method=..., keep_domain=...)`.
pub fn rref_den(m: &Rep, method: &str, keep_domain: bool) -> DMResult<(Rep, Coef, Vec<usize>)> {
    let (method, dense) = choose_method(m, method, true)?;
    let old_dense = m.is_dense();
    let mm = to_fmt(m, dense);
    let (r, den, pivots) = match method {
        Method::FF => rref_den_ff(&mm)?,
        Method::GJ => {
            let (rf, pivots) = rref_gj(&to_field(&mm)?)?;
            if keep_domain && rf.dom() != mm.dom() {
                let (_, r) = rf.clear_denoms(true)?;
                let den = match pivots.first() {
                    Some(&p) => r.getitem(0, p),
                    None => r.dom().one(),
                };
                (r, den, pivots)
            } else {
                let one = rf.dom().one();
                (rf, one, pivots)
            }
        }
        Method::CD => {
            let (_, mr) = mm.clear_denoms_rowwise(true)?;
            let (rr, den, pivots) = rref_den_ff(&mr)?;
            if keep_domain && rr.dom() != mm.dom() {
                let r = to_field(&rr)?.div_scalar(&den, rr.dom())?;
                (r, mm.dom().one(), pivots)
            } else {
                let den = match pivots.first() {
                    Some(&p) => rr.getitem(0, p),
                    None => rr.dom().one(),
                };
                (rr, den, pivots)
            }
        }
    };
    Ok((to_fmt(&r, old_dense), den, pivots))
}

impl Rep {
    pub fn convert_to(&self, k: &Dom) -> DMResult<Rep> {
        Ok(match self {
            Rep::Dense(d) => Rep::Dense(d.convert_to(k)?),
            Rep::Sparse(s) => Rep::Sparse(s.convert_to(k)?),
        })
    }

    /// The element at `(i, j)`.
    pub fn getitem(&self, i: usize, j: usize) -> Coef {
        match self {
            Rep::Dense(d) => d.a[i][j].clone(),
            Rep::Sparse(s) => {
                s.a.get(&i)
                    .and_then(|r| r.get(&j))
                    .cloned()
                    .unwrap_or_else(|| s.dom.zero())
            }
        }
    }

    /// `A.mul(b)`: each element times `b` on the right.
    pub fn mul_scalar(&self, b: &Coef, right: bool) -> Rep {
        match self {
            Rep::Dense(d) => Rep::Dense(d.mul_scalar(b, right)),
            Rep::Sparse(s) => Rep::Sparse(s.mul_scalar(b, right)),
        }
    }

    /// `A / lamda` (`DomainMatrix.__truediv__`) for `A` over a field and
    /// `lamda` an element of `k0`.
    pub fn div_scalar(&self, lamda: &Coef, k0: &Dom) -> DMResult<Rep> {
        let k = self.dom().unify(k0, None)?;
        let a = self.convert_to(&k)?;
        let l = k.convert_from(lamda, k0)?;
        if l.is_zero() {
            return Err(DMError::ZeroDivision(String::new()));
        }
        if k.is_one(&l) {
            return Ok(a);
        }
        let inv = k.exquo(&k.one(), &l)?;
        Ok(a.mul_scalar(&inv, false))
    }

    /// The nonzero elements in order and the places to put them back.
    pub fn flat_nz(&self) -> (Vec<Coef>, Vec<(usize, usize)>) {
        let s = self.to_sparse();
        let mut els = vec![];
        let mut idx = vec![];
        for (&i, r) in &s.a {
            for (&j, e) in r {
                els.push(e.clone());
                idx.push((i, j));
            }
        }
        (els, idx)
    }

    /// `self.from_flat_nz(elements, data, domain)`, keeping the format.
    pub fn from_flat_nz(&self, els: Vec<Coef>, idx: &[(usize, usize)], k: &Dom) -> Rep {
        let (rows, cols) = self.shape();
        let mut s = SMat::zeros(rows, cols, k);
        for (e, &(i, j)) in els.into_iter().zip(idx) {
            if !e.is_zero() {
                s.a.entry(i).or_default().insert(j, e);
            }
        }
        match self {
            Rep::Dense(_) => Rep::Dense(s.to_dense()),
            Rep::Sparse(_) => Rep::Sparse(s),
        }
    }

    /// `DomainMatrix.clear_denoms(convert)`: the common denominator (an
    /// element of the ring) and the numerators.
    pub fn clear_denoms(&self, convert: bool) -> DMResult<(Coef, Rep)> {
        let k0 = self.dom().clone();
        let k1 = if k0.has_assoc_ring() {
            k0.get_ring()
        } else {
            k0.clone()
        };
        let (els, idx) = self.flat_nz();
        let (den, els1) = crate::densetools::dup_clear_denoms(&els, &k0, Some(&k1), convert);
        let knum = if convert { k1 } else { k0 };
        Ok((den, self.from_flat_nz(els1, &idx, &knum)))
    }

    /// `DomainMatrix.clear_denoms_rowwise(convert)`: the denominators of the
    /// rows and the numerators.
    pub fn clear_denoms_rowwise(&self, convert: bool) -> DMResult<(Vec<Coef>, Rep)> {
        let k0 = self.dom().clone();
        let k1 = if k0.has_assoc_ring() {
            k0.get_ring()
        } else {
            k0.clone()
        };
        let s = self.to_sparse();
        let mut dens = vec![k0.one(); s.rows];
        let knum = if convert { k1.clone() } else { k0.clone() };
        let mut out = SMat::zeros(s.rows, s.cols, &knum);
        for (&i, r) in &s.a {
            let els: Vec<Coef> = r.values().cloned().collect();
            let (den, num) = crate::densetools::dup_clear_denoms(&els, &k0, Some(&k1), convert);
            dens[i] = den;
            let row = out.a.entry(i).or_default();
            for (&j, e) in r.keys().zip(num.iter()) {
                if !e.is_zero() {
                    row.insert(j, e.clone());
                }
            }
        }
        Ok(match self {
            Rep::Dense(_) => (dens, Rep::Dense(out.to_dense())),
            Rep::Sparse(_) => (dens, Rep::Sparse(out)),
        })
    }
}
