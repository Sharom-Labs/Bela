//! The reduced row echelon form of a rational matrix by multimodular
//! Gauss-Jordan elimination: the form modulo word-size primes, combined
//! by the Chinese remainder theorem, rationally reconstructed and
//! verified exactly.
//!
//! The reduced row echelon form is unique, so this gives what SymPy's
//! elimination over `QQ` gives, without the gcds of entries hundreds of
//! bits long that make the rational elimination slow.

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_rational::BigRational;
use num_traits::{One as _, Zero as _};

use crate::zmod::{self, Crt, Primes};

/// Give up (and leave the matrix to rational elimination) after this many
/// primes.
const MAX_PRIMES: usize = 2000;

/// The rows `a` cleared of denominators (scaling a row keeps the form).
fn integer_rows(a: &[Vec<BigRational>]) -> Vec<Vec<BigInt>> {
    a.iter()
        .map(|row| {
            let den = row.iter().fold(BigInt::one(), |l, x| l.lcm(x.denom()));
            row.iter().map(|x| x.numer() * (&den / x.denom())).collect()
        })
        .collect()
}

/// The reduced form modulo `p` (in place) and its pivot columns.
fn rref_mod(m: &mut [Vec<u64>], ncols: usize, p: u64) -> Vec<usize> {
    let nrows = m.len();
    let mut pivots = vec![];
    let mut row = 0;
    for col in 0..ncols {
        if row == nrows {
            break;
        }
        let Some(i) = (row..nrows).find(|&i| m[i][col] != 0) else {
            continue;
        };
        m.swap(row, i);
        let inv = zmod::inv(m[row][col], p);
        for x in &mut m[row][col..] {
            *x = zmod::mul(*x, inv, p);
        }
        let (before, rest) = m.split_at_mut(row);
        let (prow, after) = rest.split_first_mut().expect("the pivot row");
        for other in before.iter_mut().chain(after.iter_mut()) {
            let f = other[col];
            if f == 0 {
                continue;
            }
            for (x, &y) in other[col..].iter_mut().zip(&prow[col..]) {
                if y != 0 {
                    *x = zmod::sub(*x, zmod::mul(f, y, p), p);
                }
            }
        }
        pivots.push(col);
        row += 1;
    }
    pivots
}

/// The positions `(row, col)` of the entries of a reduced form with these
/// pivots that are not fixed by the shape: right of the row's pivot, in
/// a non-pivot column.
fn free_positions(pivots: &[usize], ncols: usize) -> Vec<(usize, usize)> {
    let mut is_pivot = vec![false; ncols];
    for &p in pivots {
        is_pivot[p] = true;
    }
    let mut out = vec![];
    for (k, &pk) in pivots.iter().enumerate() {
        for (j, &piv) in is_pivot.iter().enumerate().skip(pk + 1) {
            if !piv {
                out.push((k, j));
            }
        }
    }
    out
}

/// Whether every row of `a` is the combination of the rows of the form
/// (`num / den`, pivots `pivots`) given by its entries in the pivot
/// columns.
fn spans(
    a: &[Vec<BigInt>],
    pivots: &[usize],
    pos: &[(usize, usize)],
    num: &[BigInt],
    den: &BigInt,
    ncols: usize,
) -> bool {
    // The form's free entries by column, as (row, numerator).
    let mut by_col: Vec<Vec<(usize, &BigInt)>> = vec![vec![]; ncols];
    for (&(k, j), v) in pos.iter().zip(num) {
        if !v.is_zero() {
            by_col[j].push((k, v));
        }
    }
    let mut is_pivot = vec![false; ncols];
    for &p in pivots {
        is_pivot[p] = true;
    }
    for row in a {
        for j in (0..ncols).filter(|&j| !is_pivot[j]) {
            let mut s = BigInt::zero();
            for &(k, v) in &by_col[j] {
                let c = &row[pivots[k]];
                if !c.is_zero() {
                    s += c * v;
                }
            }
            if s != den * &row[j] {
                return false;
            }
        }
    }
    true
}

/// The rank rows of the reduced row echelon form of the rational matrix
/// `a` (`ncols` columns) and its pivot columns, or `None` to leave it to
/// rational elimination.
pub fn rref_qq_multimodular(
    a: &[Vec<BigRational>],
    ncols: usize,
) -> Option<(Vec<Vec<BigRational>>, Vec<usize>)> {
    rref_with(a, ncols, WAVE_MIN_OPS)
}

/// Waves need about this many word operations per form. The forms are
/// only part of the time (the acceptance, rational reconstruction and the
/// exact `spans` check are serial), and waves of cheaper forms measured
/// slower than the serial loop on a loaded machine (section 13 of
/// `docs/design/parallelism.md`), so in practice only matrices of about
/// 125 rows and more use them.
const WAVE_MIN_OPS: usize = 2_000_000;

/// [`rref_qq_multimodular`] with the wave threshold given (tests lower it).
fn rref_with(
    a: &[Vec<BigRational>],
    ncols: usize,
    min_ops: usize,
) -> Option<(Vec<Vec<BigRational>>, Vec<usize>)> {
    let ints = integer_rows(a);
    let mut state = State {
        best: None,
        pos: vec![],
        crt: Crt::new(),
        fail_at: 0,
    };
    let mut primes = Primes::new().take(MAX_PRIMES);
    let wave = waves(&ints, ncols, min_ops);
    if wave > 1 {
        // Waves of primes (design §6.2): a wave's forms are computed on
        // the pool, then the serial acceptance runs over them in prime
        // order, so it sees the serial loop's forms in its order and stops
        // where it stops; forms after that are wasted.
        loop {
            let ps: Vec<u64> = primes.by_ref().take(wave).collect();
            if ps.is_empty() {
                return None;
            }
            let forms = bela_par::map_plain(&ps, 2, |&p| form(&ints, ncols, p));
            for (&p, (m, pivots)) in ps.iter().zip(forms) {
                if let Some(r) = state.accept(&ints, ncols, p, &m, pivots) {
                    return r;
                }
            }
        }
    }
    for p in primes {
        let (m, pivots) = form(&ints, ncols, p);
        if let Some(r) = state.accept(&ints, ncols, p, &m, pivots) {
            return r;
        }
    }
    None
}

/// The wave size: twice the thread count (fewer joins, for at most
/// `2w - 1` wasted forms), or 1 (the serial loop) when one form costs less than about 50 us (`rows * cols * min(rows, cols)` for the
/// elimination plus the residues) or no region can run.
fn waves(ints: &[Vec<BigInt>], ncols: usize, min_ops: usize) -> usize {
    let w = bela_par::threads();
    if w <= 1 || bela_par::in_worker() {
        return 1;
    }
    let nrows = ints.len();
    let limbs: usize = ints
        .iter()
        .flatten()
        .map(|x| x.bits() as usize / 64 + 1)
        .sum();
    let ops = nrows * ncols * nrows.min(ncols) + limbs;
    if ops < min_ops { 1 } else { 2 * w }
}

/// The reduced form modulo `p` and its pivots.
fn form(ints: &[Vec<BigInt>], ncols: usize, p: u64) -> (Vec<Vec<u64>>, Vec<usize>) {
    let mut m: Vec<Vec<u64>> = ints
        .iter()
        .map(|r| r.iter().map(|x| zmod::residue(x, p)).collect())
        .collect();
    let pivots = rref_mod(&mut m, ncols, p);
    (m, pivots)
}

/// The serial loop's acceptance state, over the forms in prime order.
struct State {
    best: Option<Vec<usize>>,
    pos: Vec<(usize, usize)>,
    crt: Crt,
    fail_at: usize,
}

/// A form and its pivot columns.
type Form = (Vec<Vec<BigRational>>, Vec<usize>);

impl State {
    /// Take the form `m` (pivots `pivots`) modulo `p`: `Some(result)` to
    /// stop with it.
    fn accept(
        &mut self,
        ints: &[Vec<BigInt>],
        ncols: usize,
        p: u64,
        m: &[Vec<u64>],
        pivots: Vec<usize>,
    ) -> Option<Option<Form>> {
        // A prime dividing a minor gives a smaller rank or later pivots.
        let better = match &self.best {
            None => true,
            Some(b) => pivots.len() > b.len() || (pivots.len() == b.len() && pivots < *b),
        };
        if better {
            self.pos = free_positions(&pivots, ncols);
            self.best = Some(pivots);
            self.crt = Crt::new();
            self.fail_at = 0;
        } else if Some(&pivots) != self.best.as_ref() {
            return None;
        }
        let pos = &self.pos;
        let image: Vec<u64> = pos.iter().map(|&(k, j)| m[k][j]).collect();
        self.crt.add_image(&image, p);
        if pos.is_empty() {
            return Some(
                self.best
                    .clone()
                    .and_then(|b| finish(ints, b, pos, &[], ncols)),
            );
        }
        zmod::ratrecon(&self.crt.values[self.fail_at], &self.crt.modulus)?;
        let mut vals = Vec::with_capacity(pos.len());
        for (i, v) in self.crt.values.iter().enumerate() {
            match zmod::ratrecon(v, &self.crt.modulus) {
                Some(q) => vals.push(q),
                None => {
                    self.fail_at = i;
                    break;
                }
            }
        }
        if vals.len() < pos.len() {
            return None;
        }
        let best = self.best.clone()?;
        finish(ints, best, pos, &vals, ncols).map(Some)
    }
}

/// The form with the free entries `vals`, if it spans the rows of `ints`.
fn finish(
    ints: &[Vec<BigInt>],
    pivots: Vec<usize>,
    pos: &[(usize, usize)],
    vals: &[BigRational],
    ncols: usize,
) -> Option<(Vec<Vec<BigRational>>, Vec<usize>)> {
    let den = vals.iter().fold(BigInt::one(), |l, x| l.lcm(x.denom()));
    let num: Vec<BigInt> = vals
        .iter()
        .map(|x| x.numer() * (&den / x.denom()))
        .collect();
    if !spans(ints, &pivots, pos, &num, &den, ncols) {
        return None;
    }
    let mut rows = vec![vec![BigRational::zero(); ncols]; pivots.len()];
    for (k, &pk) in pivots.iter().enumerate() {
        rows[k][pk] = BigRational::one();
    }
    for (&(k, j), v) in pos.iter().zip(vals) {
        rows[k][j] = v.clone();
    }
    Some((rows, pivots))
}

#[cfg(test)]
#[path = "modrref/tests.rs"]
mod tests;

// The phase-2 benchmark (docs/design/parallelism.md §13).
#[cfg(all(test, unix))]
include!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../bench/phase2/modrref.rs"
));
