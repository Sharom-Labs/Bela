//! Additive representations: `partition(n, k, zeros)` (over
//! `ordered_partitions`), `power_representation(n, p, k, zeros)` as a lazy
//! iterator, and its search `pow_rep_recursive`.
#[allow(unused_imports)]
use crate::prelude::*;

use std::collections::VecDeque;

use num_integer::Integer as _;
use num_traits::{One as _, Signed as _, ToPrimitive as _, Zero as _};

use super::numbers::{CanDo, Z, can_do_sum_of_squares, prime_as_sum_of_two_squares, z};
use crate::error::{Error, Result};

/// `ordered_partitions(n, m)` (`sort=True`), each partition ascending.
pub fn ordered_partitions(n: usize, m: Option<usize>) -> Vec<Vec<usize>> {
    let mut out = vec![];
    if n < 1 || m.is_some_and(|m| m < 1) {
        out.push(vec![]);
        return out;
    }
    match m {
        None => {
            let mut a = vec![1usize; n];
            let mut y: i64 = -1;
            let mut v = n;
            while v > 0 {
                v -= 1;
                let mut x = a[v] as i64 + 1;
                while y >= 2 * x {
                    a[v] = x as usize;
                    y -= x;
                    v += 1;
                }
                let w = v + 1;
                while x <= y {
                    a[v] = x as usize;
                    a[w] = y as usize;
                    out.push(a[..w + 1].to_vec());
                    x += 1;
                    y -= 1;
                }
                a[v] = (x + y) as usize;
                y = a[v] as i64 - 1;
                out.push(a[..w].to_vec());
            }
        }
        Some(1) => out.push(vec![n]),
        Some(m) if m == n => out.push(vec![1; n]),
        Some(m) => {
            for b in 1..=n / m {
                let mut a = vec![b; m];
                let x = n - b * m;
                if x == 0 {
                    out.push(a);
                } else {
                    for mi in 1..m {
                        for ax in ordered_partitions(x, Some(mi)) {
                            let start = m - mi;
                            for (j, i) in ax.iter().enumerate() {
                                a[start + j] = i + b;
                            }
                            out.push(a.clone());
                            a[start..].fill(b);
                        }
                    }
                }
            }
        }
    }
    out
}

/// `partition(n, k, zeros)`: the partitions of `n` (into `k` parts).
pub fn partition(n: &Z, k: Option<&Z>, zeros: bool) -> Result<Vec<Vec<Z>>> {
    let small = |v: &Z| -> Result<usize> {
        if v.is_negative() {
            return Ok(0);
        }
        v.to_usize()
            .ok_or_else(|| Error::Unsupported("partition of a huge integer".into()))
    };
    let neg = |v: &Z| v < &Z::one();
    let as_z = |p: Vec<usize>| -> Vec<Z> { p.into_iter().map(Z::from).collect() };
    let parts = |n: &Z, m: Option<&Z>| -> Result<Vec<Vec<usize>>> {
        if neg(n) || m.is_some_and(neg) {
            return Ok(vec![vec![]]);
        }
        Ok(ordered_partitions(small(n)?, m.map(small).transpose()?))
    };
    match k {
        Some(k) if zeros => {
            let mut out = vec![];
            let mut m = Z::one();
            while &m <= k {
                for i in parts(n, Some(&m))? {
                    let pad = (k - Z::from(i.len())).to_usize().unwrap_or(0);
                    let mut t = vec![Z::zero(); pad];
                    t.extend(as_z(i));
                    out.push(t);
                }
                m += 1;
            }
            Ok(out)
        }
        _ => Ok(parts(n, k)?.into_iter().map(as_z).collect()),
    }
}

/// One call frame of `pow_rep_recursive`: the loop over `next_term`.
struct Frame {
    n_i: Z,
    k: usize,
    rem: Z,
    cur: Z,
    depth: usize,
}

/// `pow_rep_recursive(n_i, k, n_remaining, [], p)`, each result reversed
/// and preceded by `pad` zeros.
struct PowRec {
    p: u32,
    pad: usize,
    frames: Vec<Frame>,
    terms: Vec<Z>,
    call: Option<(Z, usize, Z)>,
}

impl PowRec {
    fn new(n_i: Z, k: usize, n: Z, p: u32, pad: usize) -> PowRec {
        PowRec {
            p,
            pad,
            frames: vec![],
            terms: vec![],
            call: Some((n_i, k, n)),
        }
    }

    fn output(&self, last: Option<&Z>) -> Vec<Z> {
        let mut t = vec![Z::zero(); self.pad];
        if let Some(l) = last {
            t.push(l.clone());
        }
        t.extend(self.terms.iter().rev().cloned());
        t
    }
}

impl Iterator for PowRec {
    type Item = Vec<Z>;

    fn next(&mut self) -> Option<Vec<Z>> {
        loop {
            if let Some((n_i, k, rem)) = self.call.take() {
                if !n_i.is_positive() || k == 0 {
                    continue;
                }
                if rem < Z::from(k) {
                    continue;
                }
                if Z::from(k) * num_traits::pow(n_i.clone(), self.p as usize) < rem {
                    continue;
                }
                if k == 1 {
                    let (nt, exact) = bela_ntheory::integer_nthroot(&rem, self.p);
                    if exact && nt <= n_i {
                        return Some(self.output(Some(&nt)));
                    }
                    continue;
                }
                self.frames.push(Frame {
                    n_i,
                    k,
                    rem,
                    cur: Z::one(),
                    depth: self.terms.len(),
                });
                continue;
            }
            let top = self.frames.last_mut()?;
            self.terms.truncate(top.depth);
            if top.cur > top.n_i {
                self.frames.pop();
                continue;
            }
            let next = top.cur.clone();
            let residual = &top.rem - num_traits::pow(next.clone(), self.p as usize);
            if residual.is_negative() {
                self.frames.pop();
                continue;
            }
            top.cur += 1;
            let k = top.k - 1;
            self.terms.push(next.clone());
            self.call = Some((next, k, residual));
        }
    }
}

/// A piece of `power_representation`'s output.
enum Source {
    Items(VecDeque<Vec<Z>>),
    Rec(PowRec),
    /// Another representation with each term multiplied by a factor.
    Scaled(Box<PowerRepresentation>, Z),
}

/// The `power_representation(n, p, k, zeros)` generator.
pub struct PowerRepresentation {
    sources: VecDeque<Source>,
}

impl PowerRepresentation {
    pub fn new(n: &Z, p: &Z, k: &Z, zeros: bool) -> Result<PowerRepresentation> {
        let mut s = VecDeque::new();
        Self::build(n, p, k, zeros, &mut s)?;
        Ok(PowerRepresentation { sources: s })
    }

    fn items(v: Vec<Vec<Z>>) -> Source {
        Source::Items(v.into())
    }

    fn build(n: &Z, p: &Z, k: &Z, zeros: bool, out: &mut VecDeque<Source>) -> Result<()> {
        if n.is_negative() {
            if p.is_odd() {
                let inner = PowerRepresentation::new(&-n, p, k, zeros)?;
                out.push_back(Source::Scaled(Box::new(inner), z(-1)));
            }
            return Ok(());
        }
        if *p < Z::one() || *k < Z::one() {
            return Err(Error::InvalidArgument(format!(
                "Expecting positive integers for `(p, k)`, but got `({p}, {k})`"
            )));
        }
        if n.is_zero() {
            if zeros {
                let k = to_usize(k)?;
                out.push_back(Self::items(vec![vec![Z::zero(); k]]));
            }
            return Ok(());
        }
        if k.is_one() {
            if p.is_one() {
                out.push_back(Self::items(vec![vec![n.clone()]]));
            } else if n.is_one() {
                out.push_back(Self::items(vec![vec![z(1)]]));
            } else if let Some((b, e)) = bela_ntheory::perfect_power(n) {
                let (d, r) = Z::from(e).div_mod_floor(p);
                if r.is_zero() {
                    out.push_back(Self::items(vec![vec![num_traits::pow(b, to_usize(&d)?)]]));
                }
            }
            return Ok(());
        }
        if p.is_one() {
            out.push_back(Self::items(partition(n, Some(k), zeros)?));
            return Ok(());
        }
        if *p == z(2) {
            if *k == z(3) {
                let (m, v) = bela_ntheory::util::remove(n, &z(4));
                if v > 0 {
                    let inner = PowerRepresentation::new(&m, p, k, zeros)?;
                    out.push_back(Source::Scaled(Box::new(inner), Z::one() << v));
                    return Ok(());
                }
            }
            let feasible = can_do_sum_of_squares(n, k);
            if feasible == CanDo::No {
                return Ok(());
            }
            if !zeros {
                if *n > z(33)
                    && *k >= z(5)
                    && k <= n
                    && [13, 10, 7, 5, 4, 2, 1].iter().any(|d| n - k == z(*d))
                {
                    return Ok(());
                }
                let in_list = |v: &Z, l: &[i64]| l.iter().any(|d| *v == z(*d));
                if *k == z(4)
                    && (in_list(n, &[1, 3, 5, 9, 11, 17, 29, 41])
                        || in_list(&bela_ntheory::util::remove(n, &z(4)).0, &[2, 6, 14]))
                {
                    return Ok(());
                }
                if *k == z(3) && in_list(n, &[1, 2, 5, 10, 13, 25, 37, 58, 85, 130]) {
                    return Ok(());
                }
            }
            if feasible == CanDo::Prime {
                let (a, b) = prime_as_sum_of_two_squares(n)?.expect("a prime 4*k + 1");
                out.push_back(Self::items(vec![vec![a, b]]));
                return Ok(());
            }
        }
        let pu = p
            .to_u32()
            .ok_or_else(|| Error::Unsupported("power_representation of a huge power".into()))?;
        if *k == z(2) && *p > z(2) {
            if let Some((_, e)) = bela_ntheory::perfect_power(n) {
                if e % pu == 0 {
                    return Ok(());
                }
            }
        }
        if n >= k {
            let ku = to_usize(k)?;
            let a = bela_ntheory::integer_nthroot(&(n - (k - 1)), pu).0;
            out.push_back(Source::Rec(PowRec::new(a, ku, n.clone(), pu, 0)));
        }
        if zeros {
            let ku = to_usize(k)?;
            let a = bela_ntheory::integer_nthroot(n, pu).0;
            for i in 1..ku {
                out.push_back(Source::Rec(PowRec::new(
                    a.clone(),
                    i,
                    n.clone(),
                    pu,
                    ku - i,
                )));
            }
        }
        Ok(())
    }
}

fn to_usize(k: &Z) -> Result<usize> {
    k.to_usize()
        .ok_or_else(|| Error::Unsupported("too many terms for power_representation".into()))
}

impl Iterator for PowerRepresentation {
    type Item = Vec<Z>;

    fn next(&mut self) -> Option<Vec<Z>> {
        loop {
            let src = self.sources.front_mut()?;
            let item = match src {
                Source::Items(v) => v.pop_front(),
                Source::Rec(r) => r.next(),
                Source::Scaled(inner, m) => {
                    inner.next().map(|t| t.iter().map(|i| i * &*m).collect())
                }
            };
            match item {
                Some(t) => return Some(t),
                None => {
                    self.sources.pop_front();
                }
            }
        }
    }
}
