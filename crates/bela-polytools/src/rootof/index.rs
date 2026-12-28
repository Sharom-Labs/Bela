//! Indexing the roots of a polynomial over `ZZ`: its irreducible factors'
//! isolating intervals made disjoint and sorted (`_get_reals`,
//! `_get_complexes`, `_reals_sorted`, `_complexes_sorted`) and a global
//! index mapped to a factor and an index in it (`_reals_index`,
//! `_complexes_index`, `_indexed_root`).
#[allow(unused_imports)]
use crate::prelude::*;

use std::cmp::Ordering;

use bela_polys::domain::{Coef, Dom, PolyError};
use bela_polys_roots::{self as ri, ComplexInterval, RealInterval};
use num_bigint::BigInt;
use num_traits::{Signed, Zero};

use super::cache::{self, Key};
use super::{key_of, poly_of};
use crate::error::Result;
use crate::expr::Expr;
use crate::poly::Poly;
use crate::poly::poly_err;

/// A real root: its interval, its factor and the factor's multiplicity.
type RealRoot = (RealInterval, Key, usize);
/// A complex root: its rectangle, its factor and the multiplicity.
type ComplexRoot = (ComplexInterval, Key, usize);

fn coefs(key: &Key) -> Vec<Coef> {
    key.iter().cloned().map(Coef::Int).collect()
}

/// The isolating intervals of the real roots of the square-free `key`
/// (`_get_reals_sqf`). Only an empty list is stored here: the others are
/// not yet disjoint and sorted, and would stay so if an interrupt or an error
/// came before [`collate`] stores them. An index would mean another root.
fn reals_sqf(key: &Key, use_cache: bool) -> Result<Vec<RealInterval>> {
    if use_cache && let Some(r) = cache::reals(key) {
        return Ok(r);
    }
    let r = ri::dup_isolate_real_roots_sqf_blackbox(&coefs(key), &Dom::ZZ, None, None, None, false)
        .map_err(poly_err)?;
    finished()?;
    if r.is_empty() {
        cache::set_reals(key, vec![]);
    }
    Ok(r)
}

/// `_get_complexes_sqf`, stored as in [`reals_sqf`].
fn complexes_sqf(key: &Key, use_cache: bool) -> Result<Vec<ComplexInterval>> {
    if use_cache && let Some(r) = cache::complexes(key) {
        return Ok(r);
    }
    let r = ri::dup_isolate_complex_roots_sqf_blackbox(&coefs(key), &Dom::ZZ, None, None, None)
        .map_err(poly_err)?;
    finished()?;
    if r.is_empty() {
        cache::set_complexes(key, vec![]);
    }
    Ok(r)
}

/// `_imag_count_of_factor(f)`: the real roots of `f(I*x)`, for an `f`
/// with only even powers.
pub(super) fn imag_count(key: &Key) -> usize {
    let n = key.len() - 1;
    let mut even = Vec::with_capacity(key.len());
    for (j, c) in key.iter().enumerate() {
        let i = n - j;
        if i % 2 == 1 {
            if !c.is_zero() {
                return 0;
            }
            even.push(Coef::Int(BigInt::zero()));
        } else if (i / 2) % 2 == 1 {
            even.push(Coef::Int(-c));
        } else {
            even.push(Coef::Int(c.clone()));
        }
    }
    ri::dup_count_real_roots(&even, &Dom::ZZ, None, None).unwrap_or(0)
}

/// `_reals_sorted`: make the intervals disjoint, sort them, and store each
/// factor's in the cache in that order.
fn reals_sorted(mut reals: Vec<RealRoot>) -> Result<Vec<RealRoot>> {
    for i in 0..reals.len() {
        for j in i + 1..reals.len() {
            // Distinct roots are ordered even if their isolators touch.
            // Forcing a strict gap at a shared rational endpoint can take
            // enormous continued-fraction steps for two nearby roots.
            while reals[i].0.b() > reals[j].0.a() && reals[j].0.b() > reals[i].0.a() {
                bela_core::interrupt::check()?;
                reals[i].0 = reals[i].0.refine();
                reals[j].0 = reals[j].0.refine();
            }
        }
    }
    reals.sort_by_cached_key(|x| x.0.as_tuple());
    finished()?;
    collate(&reals, cache::set_reals);
    Ok(reals)
}

/// Fail when the computation was stopped: arithmetic goes on with stand-in
/// values then ([`bela_par::work::stop`]), which no cache may keep.
fn finished() -> Result<()> {
    bela_core::interrupt::check()?;
    if bela_par::work::stop() {
        return Err(poly_err(PolyError::NotImplemented(
            "work limit reached".into(),
        )));
    }
    Ok(())
}

/// Store each factor's intervals, in order (`cache[f] = [...]`).
fn collate<I: Clone>(roots: &[(I, Key, usize)], store: fn(&Key, Vec<I>)) {
    let mut by: Vec<(Key, Vec<I>)> = vec![];
    for (r, f, _) in roots {
        match by.iter_mut().find(|(g, _)| g == f) {
            Some((_, v)) => v.push(r.clone()),
            None => by.push((f.clone(), vec![r.clone()])),
        }
    }
    for (f, v) in by {
        store(&f, v);
    }
}

/// Whether the real part of the rectangle `u` is of one sign
/// (`u.ax*u.bx > 0`).
fn straddles_not(u: &ComplexInterval) -> bool {
    (u.ax() * u.bx()).is_positive()
}

/// `_reals_index(reals, index)`.
fn reals_index(reals: &[RealRoot], index: usize) -> (Key, usize) {
    let mut i = 0;
    for (j, (_, f, k)) in reals.iter().enumerate() {
        if index < i + k {
            let n = reals[..j].iter().filter(|r| r.1 == *f).count();
            return (f.clone(), n);
        }
        i += k;
    }
    unreachable!("a real root index in range")
}

/// `_complexes_index(complexes, index)`.
fn complexes_index(complexes: &[ComplexRoot], index: usize) -> (Key, usize) {
    let mut i = 0;
    for (j, (_, f, k)) in complexes.iter().enumerate() {
        if index < i + k {
            let n = complexes[..j].iter().filter(|r| r.1 == *f).count();
            let nreals = cache::reals_len(f).unwrap_or(0);
            return (f.clone(), n + nreals);
        }
        i += k;
    }
    unreachable!("a complex root index in range")
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait RootofIndexContextInternal {
    /// `_pure_factors(poly)`: the irreducible factors over `ZZ`.
    fn rootof_pure_factors(&self, poly: &Poly) -> Result<Vec<(Key, usize)>>;
    /// The factors in SymPy's `ordered` order: by node count, then by
    /// `default_sort_key`.
    fn rootof_ordered(&self, keys: &mut [(Key, usize)]);
    /// `_get_reals(factors)`.
    fn rootof_get_reals(&self, factors: &[(Key, usize)], use_cache: bool) -> Result<Vec<RealRoot>>;
    /// `_get_complexes(factors)`.
    fn rootof_get_complexes(
        &self,
        factors: &[(Key, usize)],
        use_cache: bool,
    ) -> Result<Vec<ComplexRoot>>;
    /// `_refine_imaginary`: refine until the real parts of the roots that
    /// aren't imaginary are of one sign.
    fn rootof_refine_imaginary(&self, complexes: Vec<ComplexRoot>) -> Result<Vec<ComplexRoot>>;
    /// `_complexes_sorted` (with `_refine_complexes`): disjoint rectangles,
    /// off the real axis, stored in the cache per factor.
    fn rootof_complexes_sorted(&self, complexes: Vec<ComplexRoot>) -> Result<Vec<ComplexRoot>>;
    /// `_indexed_root(poly, index, lazy)`: the factor of `poly` the
    /// `index`-th root belongs to, and its index there.
    fn rootof_indexed_root(&self, poly: &Poly, index: usize, lazy: bool) -> Result<(Key, usize)>;
    /// `_ensure_reals_init` (`complex` false) and `_ensure_complexes_init`.
    fn rootof_ensure_init(&self, key: &Key, index: usize, complex: bool) -> Result<()>;
    /// `_real_roots(poly)`.
    fn rootof_real_roots_raw(&self, poly: &Poly) -> Result<Vec<(Key, usize)>>;
    /// `_all_roots(poly, use_cache)`.
    fn rootof_all_roots_raw(&self, poly: &Poly, use_cache: bool) -> Result<Vec<(Key, usize)>>;
}

impl RootofIndexContextInternal for crate::Context {
    fn rootof_pure_factors(&self, poly: &Poly) -> Result<Vec<(Key, usize)>> {
        bela_core::interrupt::check()?;
        let (_, factors) = self.poly_factor_list(poly)?;
        bela_core::interrupt::check()?;
        factors
            .into_iter()
            .map(|(f, k)| Ok((key_of(&self.poly_set_domain(&f, &Dom::ZZ)?), k)))
            .collect()
    }
    fn rootof_ordered(&self, keys: &mut [(Key, usize)]) {
        let x = self.symbol("x");
        let sk = |k: &Key| {
            let e: Expr = self.poly_as_expr(&poly_of(k, &x));
            (crate::order::node_count(&e), crate::order::sort_key(&e))
        };
        keys.sort_by(|a, b| {
            let (na, ka) = sk(&a.0);
            let (nb, kb) = sk(&b.0);
            na.partial_cmp(&nb)
                .unwrap_or(Ordering::Equal)
                .then_with(|| ka.cmp(&kb))
                .then_with(|| a.1.cmp(&b.1))
        });
    }
    fn rootof_get_reals(&self, factors: &[(Key, usize)], use_cache: bool) -> Result<Vec<RealRoot>> {
        let mut reals = vec![];
        for (f, k) in factors {
            bela_core::interrupt::check()?;
            for r in reals_sqf(f, use_cache)? {
                reals.push((r, f.clone(), *k));
            }
        }
        reals_sorted(reals)
    }
    fn rootof_get_complexes(
        &self,
        factors: &[(Key, usize)],
        use_cache: bool,
    ) -> Result<Vec<ComplexRoot>> {
        let mut factors = factors.to_vec();
        self.rootof_ordered(&mut factors);
        let mut complexes = vec![];
        for (f, k) in &factors {
            for r in complexes_sqf(f, use_cache)? {
                complexes.push((r, f.clone(), *k));
            }
        }
        self.rootof_complexes_sorted(complexes)
    }
    fn rootof_refine_imaginary(&self, complexes: Vec<ComplexRoot>) -> Result<Vec<ComplexRoot>> {
        let mut sifted: Vec<(Key, Vec<ComplexRoot>)> = vec![];
        for c in complexes {
            match sifted.iter_mut().find(|(g, _)| *g == c.1) {
                Some((_, v)) => v.push(c),
                None => sifted.push((c.1.clone(), vec![c])),
            }
        }
        let mut keys: Vec<(Key, usize)> = sifted.iter().map(|(k, _)| (k.clone(), 0)).collect();
        self.rootof_ordered(&mut keys);
        let mut out = vec![];
        for (f, _) in keys {
            let pos = sifted.iter().position(|(g, _)| *g == f).expect("a factor");
            let mut roots = std::mem::take(&mut sifted[pos].1);
            let nimag = imag_count(&f);
            if nimag == 0 {
                for (mut u, g, k) in roots {
                    while !straddles_not(&u) {
                        u = u.refine().map_err(poly_err)?;
                    }
                    out.push((u, g, k));
                }
            } else {
                let mut potential: Vec<usize> = (0..roots.len()).collect();
                loop {
                    for i in potential.clone() {
                        let u = &roots[i].0;
                        if straddles_not(u) {
                            potential.retain(|&j| j != i);
                        } else if u.ax() != u.bx() {
                            roots[i].0 = u.refine().map_err(poly_err)?;
                        }
                    }
                    if potential.len() == nimag || potential.len() <= 1 {
                        break;
                    }
                }
                out.extend(roots);
            }
        }
        Ok(out)
    }
    fn rootof_complexes_sorted(&self, mut complexes: Vec<ComplexRoot>) -> Result<Vec<ComplexRoot>> {
        for i in 0..complexes.len() {
            for j in i + 1..complexes.len() {
                let (u, v) = complexes[i]
                    .0
                    .refine_disjoint(&complexes[j].0)
                    .map_err(poly_err)?;
                complexes[i].0 = u;
                complexes[j].0 = v;
            }
        }
        let mut complexes = self.rootof_refine_imaginary(complexes)?;
        for c in complexes.iter_mut() {
            while !(c.0.ay() * c.0.by()).is_positive() {
                c.0 = c.0.refine().map_err(poly_err)?;
            }
        }
        finished()?;
        collate(&complexes, cache::set_complexes);
        Ok(complexes)
    }
    fn rootof_indexed_root(&self, poly: &Poly, index: usize, lazy: bool) -> Result<(Key, usize)> {
        let factors = self.rootof_pure_factors(poly)?;
        if lazy && factors.len() == 1 && factors[0].1 == 1 {
            return Ok((factors[0].0.clone(), index));
        }
        let reals = self.rootof_get_reals(&factors, true)?;
        let count: usize = reals.iter().map(|r| r.2).sum();
        if index < count {
            return Ok(reals_index(&reals, index));
        }
        let complexes = self.rootof_get_complexes(&factors, true)?;
        Ok(complexes_index(&complexes, index - count))
    }
    fn rootof_ensure_init(&self, key: &Key, index: usize, complex: bool) -> Result<()> {
        if !cache::contains(key, complex) {
            let x = self.symbol("x");
            self.rootof_indexed_root(&poly_of(key, &x), index, false)?;
        }
        Ok(())
    }
    fn rootof_real_roots_raw(&self, poly: &Poly) -> Result<Vec<(Key, usize)>> {
        let factors = self.rootof_pure_factors(poly)?;
        let reals = self.rootof_get_reals(&factors, true)?;
        let count: usize = reals.iter().map(|r| r.2).sum();
        Ok((0..count).map(|i| reals_index(&reals, i)).collect())
    }
    fn rootof_all_roots_raw(&self, poly: &Poly, use_cache: bool) -> Result<Vec<(Key, usize)>> {
        let factors = self.rootof_pure_factors(poly)?;
        let reals = self.rootof_get_reals(&factors, use_cache)?;
        let count: usize = reals.iter().map(|r| r.2).sum();
        let mut roots: Vec<(Key, usize)> = (0..count).map(|i| reals_index(&reals, i)).collect();
        let complexes = self.rootof_get_complexes(&factors, use_cache)?;
        let ccount: usize = complexes.iter().map(|r| r.2).sum();
        roots.extend((0..ccount).map(|i| complexes_index(&complexes, i)));
        Ok(roots)
    }
}
