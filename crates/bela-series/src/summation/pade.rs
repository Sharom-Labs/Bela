//! Exact Padé matching over Q, with rational pole/zero isolation.
use num_rational::BigRational as Q;
use num_traits::{One, Zero};
use bela_core::{Error, Result};
use bela_polys::{
    densearith::dup_exquo,
    domain::{Coef, Dom},
    euclidtools::dup_gcd,
    sqfreetools::dup_sqf_list,
};
use bela_polys_roots::dup_isolate_all_roots_sqf;

#[derive(Debug)]
pub struct Pade {
    /// Reduced polynomials, in ascending degree, with denominator[0] = 1.
    pub numerator: Vec<Q>,
    pub denominator: Vec<Q>,
    cancelled: Vec<Coef>,
}

#[derive(Debug)]
pub struct RootBox {
    pub real: (Q, Q),
    pub imag: (Q, Q),
    pub multiplicity: usize,
}

#[derive(Debug)]
pub struct PoleReport {
    pub poles: Vec<RootBox>,
    pub zeros: Vec<RootBox>,
    /// Indices into poles and zeros, with separation proved below the
    /// diagnostic threshold. Close pairs are not automatically removed.
    pub doublets: Vec<(usize, usize)>,
    /// Pairs whose distance could not be classified at this precision.
    pub unresolved: Vec<(usize, usize)>,
    pub cancelled: Vec<RootBox>,
}

/// Match through degree m+n; never fill an unknown coefficient with zero.
/// When the normalized system is rank deficient, free coordinates are set
/// to zero and the resulting rational function is still checked exactly.
pub fn approximant(a: &[Q], m: usize, n: usize) -> Result<Pade> {
    if m > 32 || n > 16 || a.len() <= m + n {
        return Err(Error::InvalidArgument(
            "Padé needs m+n+1 known coefficients within the degree budget".into(),
        ));
    }
    let get = |k: usize, j: usize| k.checked_sub(j).map_or_else(Q::zero, |i| a[i].clone());
    let mut matrix: Vec<Vec<Q>> = (m + 1..=m + n)
        .map(|k| {
            let mut row: Vec<_> = (1..=n).map(|j| get(k, j)).collect();
            row.push(-&a[k]);
            row
        })
        .collect();
    let mut pivots = Vec::new();
    for j in 0..n {
        let i = pivots.len();
        let Some(r) = (i..n).find(|&r| !matrix[r][j].is_zero()) else {
            continue;
        };
        matrix.swap(i, r);
        let pivot = matrix[i][j].clone();
        for x in &mut matrix[i][j..] {
            *x /= &pivot;
        }
        let row = matrix[i].clone();
        for (r, other) in matrix.iter_mut().enumerate() {
            if r != i {
                let factor = other[j].clone();
                if !factor.is_zero() {
                    for (b, a) in other[j..].iter_mut().zip(&row[j..]) {
                        *b -= &factor * a;
                    }
                }
            }
        }
        pivots.push(j);
    }
    if matrix[pivots.len()..].iter().any(|r| !r[n].is_zero()) {
        return Err(Error::InvalidArgument(
            "no normalized Padé approximant matches this prefix at the requested degrees".into(),
        ));
    }
    let mut q = vec![Q::zero(); n + 1];
    q[0] = Q::one();
    for (i, j) in pivots.into_iter().enumerate() {
        q[j + 1] = matrix[i][n].clone();
    }
    let convolve = |k| q.iter().enumerate().map(|(j, b)| b * get(k, j)).sum::<Q>();
    if (m + 1..=m + n).any(|k| !convolve(k).is_zero()) {
        return Err(Error::Unsupported(
            "Padé match could not be verified".into(),
        ));
    }
    reduce((0..=m).map(convolve).collect(), q)
}

pub(super) fn qq(a: &[Q]) -> Vec<Coef> {
    a.iter()
        .rev()
        .skip_while(|x| x.is_zero())
        .map(|x| Coef::Rat(x.clone()))
        .collect()
}

fn ascending(a: Vec<Coef>) -> Result<Vec<Q>> {
    a.into_iter()
        .rev()
        .map(|x| match x {
            Coef::Rat(r) => Ok(r),
            Coef::Int(i) => Ok(Q::from_integer(i)),
            _ => Err(Error::Unsupported("expected a rational polynomial".into())),
        })
        .collect()
}

fn poly_err(e: impl std::fmt::Debug) -> Error {
    Error::Unsupported(format!("Padé polynomial analysis: {e:?}"))
}

pub(super) fn reduce(p: Vec<Q>, q: Vec<Q>) -> Result<Pade> {
    let (p, q) = (qq(&p), qq(&q));
    let gcd = dup_gcd(&p, &q, &Dom::QQ).map_err(poly_err)?;
    let mut numerator = ascending(dup_exquo(&p, &gcd, &Dom::QQ).map_err(poly_err)?)?;
    let mut denominator = ascending(dup_exquo(&q, &gcd, &Dom::QQ).map_err(poly_err)?)?;
    let scale = denominator
        .first()
        .filter(|a| !a.is_zero())
        .cloned()
        .ok_or_else(|| Error::Unsupported("pole at the center of the power series".into()))?;
    for a in numerator.iter_mut().chain(&mut denominator) {
        *a /= &scale;
    }
    Ok(Pade {
        numerator,
        denominator,
        cancelled: gcd,
    })
}

fn roots(a: &[Coef], eps: &Q) -> Result<Vec<RootBox>> {
    if a.len() < 2 {
        return Ok(vec![]);
    }
    let (_, factors) = dup_sqf_list(a, &Dom::QQ, false).map_err(poly_err)?;
    let mut out = Vec::new();
    for (f, multiplicity) in factors {
        let (reals, complexes) =
            dup_isolate_all_roots_sqf(&f, &Dom::QQ, Some(eps), None, None, false)
                .map_err(poly_err)?;
        out.extend(reals.into_iter().map(|real| RootBox {
            real,
            imag: (Q::zero(), Q::zero()),
            multiplicity,
        }));
        out.extend(complexes.into_iter().map(|((a, b), (c, d))| RootBox {
            real: (a, c),
            imag: (b, d),
            multiplicity,
        }));
    }
    if out.iter().map(|x| x.multiplicity).sum::<usize>() + 1 != a.len() {
        return Err(Error::Unsupported(
            "not all Padé roots were isolated".into(),
        ));
    }
    Ok(out)
}

impl Pade {
    pub fn poles(&self, eps: &Q) -> Result<Vec<RootBox>> {
        if eps <= &Q::zero() {
            return Err(Error::InvalidArgument(
                "root tolerance must be positive".into(),
            ));
        }
        roots(&qq(&self.denominator), eps)
    }

    pub fn analyze(&self, proximity: &Q) -> Result<PoleReport> {
        let eps = proximity / Q::from_integer(16.into());
        let poles = self.poles(&eps)?;
        let zeros = roots(&qq(&self.numerator), &eps)?;
        let cancelled = roots(&self.cancelled, &eps)?;
        let mut report = PoleReport {
            poles,
            zeros,
            doublets: vec![],
            unresolved: vec![],
            cancelled,
        };
        let limit = proximity * proximity;
        for (i, p) in report.poles.iter().enumerate() {
            for (j, z) in report.zeros.iter().enumerate() {
                let (a, b) = squared_distance(&p.real, &z.real);
                let (c, d) = squared_distance(&p.imag, &z.imag);
                if b + d <= limit {
                    report.doublets.push((i, j));
                } else if a + c <= limit {
                    report.unresolved.push((i, j));
                }
            }
        }
        Ok(report)
    }
}

pub(super) fn squared_distance(a: &(Q, Q), b: &(Q, Q)) -> (Q, Q) {
    let l = &a.0 - &b.1;
    let h = &a.1 - &b.0;
    let a = &l * &l;
    let b = &h * &h;
    if l > Q::zero() {
        (a, b)
    } else if h < Q::zero() {
        (b, a)
    } else {
        (Q::zero(), a.max(b))
    }
}

#[cfg(test)]
mod tests;
