//! `sympy/polys/numberfields/utilities.py`: powers of an algebraic integer
//! in its power basis, fundamental discriminants, the coefficient search
//! and subspace supplements.

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{ToPrimitive as _, Zero as _};

use super::{NFError, NFResult};
use crate::matrices::{Rep, SMat};

type Z = BigInt;

/// `AlgIntPowers(T, modulus)`: the coefficients of `theta**e` in the power
/// basis, for `theta` a root of the monic `T` (over `ZZ`, highest degree
/// first), reduced modulo `modulus` if given.
pub struct AlgIntPowers {
    n: usize,
    modulus: Option<Z>,
    powers: Vec<Vec<Z>>,
    max_so_far: usize,
}

impl AlgIntPowers {
    pub fn new(t: &[Z], modulus: Option<Z>) -> AlgIntPowers {
        let n = t.len() - 1;
        let mut s = AlgIntPowers {
            n,
            modulus,
            powers: vec![],
            max_so_far: n,
        };
        let mut low: Vec<Z> = t.iter().rev().cloned().collect();
        low.pop();
        let first = low.iter().map(|c| s.red(-c)).collect();
        s.powers.push(first);
        s
    }

    fn red(&self, e: Z) -> Z {
        match &self.modulus {
            None => e,
            Some(m) => e.mod_floor(m),
        }
    }

    fn compute_up_through(&mut self, e: usize) {
        let m = self.max_so_far;
        if e <= m {
            return;
        }
        let n = self.n;
        let c = self.powers[0].clone();
        for k in m + 1..=e {
            let prev = self.powers[k - 1 - n].clone();
            let b = prev[n - 1].clone();
            let mut row = vec![self.red(&c[0] * &b)];
            for i in 1..n {
                row.push(self.red(&prev[i - 1] + &c[i] * &b));
            }
            self.powers.push(row);
        }
        self.max_so_far = e;
    }

    pub fn get(&mut self, e: usize) -> Vec<Z> {
        let n = self.n;
        if e < n {
            return (0..n).map(|i| Z::from((i == e) as i64)).collect();
        }
        self.compute_up_through(e);
        self.powers[e - n].clone()
    }
}

/// `extract_fundamental_discriminant(a)`: `(D, F)` as lists of `(p, e)` in
/// the insertion order of SymPy's dicts, with `a = D * F**2`.
pub type PrimeExps = Vec<(Z, u32)>;

/// Borrowed primitive records for the two constant factorizations. Adapters
/// serialize these records; the mathematical choices stay in the engine.
pub fn discriminant_constant(n: i64) -> Option<[&'static [(i64, u32)]; 2]> {
    match n {
        0 => Some([&[], &[(0, 1)]]),
        1 => Some([&[], &[]]),
        _ => None,
    }
}

pub fn extract_fundamental_discriminant(a: &Z) -> NFResult<(PrimeExps, PrimeExps)> {
    discriminant_with_factorer(a, bela_ntheory::factorint)
}

/// The canonical-integer entry with the caller's factor-cache scope. The
/// factorer is reached only after source validation and the two early returns.
pub fn discriminant_with_factorer(
    a: &Z,
    factor: impl FnOnce(&Z) -> PrimeExps,
) -> NFResult<(PrimeExps, PrimeExps)> {
    let r = a.mod_floor(&Z::from(4));
    if !(r.is_zero() || r == Z::from(1)) {
        return Err(NFError::Value(
            "To extract fundamental discriminant, number must be 0 or 1 mod 4.".into(),
        ));
    }
    if let Some([d, f]) = a.to_i64().and_then(discriminant_constant) {
        let owned = |xs: &[(i64, u32)]| xs.iter().map(|&(p, e)| (Z::from(p), e)).collect();
        return Ok((owned(d), owned(f)));
    }
    discriminant_from_factors(factor(a)).map_err(|error| NFError::Value(error.to_string()))
}

/// Failures of the factorization split (ordinary validated integers cannot
/// reach them, but a host's integer subclass may override `%` or equality).
#[derive(Debug)]
pub enum DiscriminantError {
    MissingTwo,
    NonpositiveTwoExponent,
}
impl std::fmt::Display for DiscriminantError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MissingTwo => f.write_str("2"),
            Self::NonpositiveTwoExponent => f.write_str("assertion failed: e2 > 0"),
        }
    }
}

/// The two source passes over an already computed, ordered factorization.
pub fn discriminant_from_factors(
    factors: PrimeExps,
) -> Result<(PrimeExps, PrimeExps), DiscriminantError> {
    let mut d: PrimeExps = vec![];
    let mut f: PrimeExps = vec![];
    let mut num_3_mod_4 = 0;
    for (p, e) in factors {
        if e % 2 == 1 {
            d.push((p.clone(), 1));
            if p.mod_floor(&Z::from(4)) == Z::from(3) {
                num_3_mod_4 += 1;
            }
            if e >= 3 {
                f.push((p, (e - 1) / 2));
            }
        } else {
            f.push((p, e / 2));
        }
    }
    let two = Z::from(2);
    let even = d.iter().any(|(p, _)| *p == two);
    if even || num_3_mod_4 % 2 == 1 {
        let i = f
            .iter()
            .position(|(p, _)| *p == two)
            .ok_or(DiscriminantError::MissingTwo)?;
        if f[i].1 == 0 {
            return Err(DiscriminantError::NonpositiveTwoExponent);
        }
        if f[i].1 == 1 {
            f.remove(i);
        } else {
            f[i].1 -= 1;
        }
        match d.iter_mut().find(|(p, _)| *p == two) {
            Some(x) => x.1 = if even { 3 } else { 2 },
            None => d.push((two, if even { 3 } else { 2 })),
        }
    }
    Ok((d, f))
}

/// `coeff_search(m, R)`: integer coefficient vectors of growing size.
pub struct CoeffSearch {
    r0: i64,
    r: i64,
    c: Vec<i64>,
    pending: bool,
}

impl CoeffSearch {
    pub fn new(m: usize, r: i64) -> CoeffSearch {
        CoeffSearch {
            r0: r,
            r,
            c: vec![r; m],
            pending: true,
        }
    }

    fn advance(&mut self) {
        let m = self.c.len();
        let mut j = m - 1;
        while self.c[j] == -self.r {
            j -= 1;
        }
        self.c[j] -= 1;
        for i in j + 1..m {
            self.c[i] = self.r;
        }
        if self.c.iter().all(|x| *x == 0) {
            self.r += 1;
            self.c = vec![self.r; m];
        }
    }
}

impl Iterator for CoeffSearch {
    type Item = Vec<i64>;

    fn next(&mut self) -> Option<Vec<i64>> {
        loop {
            if !self.pending {
                self.advance();
            }
            self.pending = false;
            let r = self.r;
            if r == self.r0 || self.c.contains(&r) || self.c.contains(&-r) {
                return Some(self.c.clone());
            }
        }
    }
}

/// `supplement_a_subspace(M)`: an invertible matrix whose first columns
/// are those of `M` (over a field), inverted.
pub fn supplement_a_subspace(m: &Rep) -> NFResult<Rep> {
    let (n, r) = m.shape();
    let eye = Rep::Sparse(SMat::eye(n, n, m.dom()));
    let maug = m.hstack(&[eye])?;
    let (rr, pivots) = crate::matrices::rref::rref(&maug, "auto")?;
    if pivots.len() < r || pivots[..r] != (0..r).collect::<Vec<_>>()[..] {
        return Err(NFError::Rank("M was not of maximal rank".into()));
    }
    let a = rr.extract(&(0..n).collect::<Vec<_>>(), &(r..r + n).collect::<Vec<_>>());
    Ok(a.inv()?)
}
