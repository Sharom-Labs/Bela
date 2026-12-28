//! Isolating the real roots of several polynomials at once: each factor's
//! roots are isolated separately, then intervals of different factors are
//! refined until they no longer overlap.

use std::collections::BTreeMap;
use std::sync::Arc;

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Zero};

use super::real::{
    Bounds, inner_isolate_negative_roots, inner_isolate_positive_roots, negated_interval,
};
use super::refine::{mobius_to_interval, refine_once, to_zz};
use super::zpoly::{self, ZPoly};
use super::{Indices, Interval, IsolatedRoot, Mobius};
use bela_polys::domain::{Coef, Dom, PResult};
use bela_polys::factorization::dup_factor_list;

/// `_disjoint_p(M, N, strict)`: whether two Möbius transforms give disjoint
/// intervals (touching ends count as disjoint unless `strict`).
fn disjoint_p(m: &Mobius, n: &Mobius, strict: bool) -> bool {
    let ordered = |m: &Mobius| {
        let [a, b, c, d] = m.clone();
        let (ad, bc) = (&a * &d, &b * &c);
        (ad == bc, if ad > bc { [b, a, d, c] } else { [a, b, c, d] })
    };
    let (point1, [a1, b1, c1, d1]) = ordered(m);
    let (point2, [a2, b2, c2, d2]) = ordered(n);
    if point1 && point2 {
        return true;
    }
    let (l, r) = (&a2 * &d1, &c2 * &b1);
    let (l2, r2) = (&b2 * &c1, &d2 * &a1);
    if strict {
        l > r || l2 < r2
    } else {
        l >= r || l2 <= r2
    }
}

/// One isolated root while disjoining: the transformed polynomial, the
/// transform, the factor's tag and the factor itself.
type Entry<T> = (ZPoly, Mobius, T, Arc<ZPoly>);

fn disjoin_all<T>(roots: &mut [Entry<T>], strict: bool, fast: bool) {
    for i in 0..roots.len() {
        let (head, tail) = roots.split_at_mut(i + 1);
        let x = &mut head[i];
        for y in tail.iter_mut() {
            while !disjoint_p(&x.1, &y.1, strict) {
                let (f, m) = refine_once(std::mem::take(&mut x.0), x.1.clone(), fast);
                (x.0, x.1) = (f, m);
                let (g, n) = refine_once(std::mem::take(&mut y.0), y.1.clone(), fast);
                (y.0, y.1) = (g, n);
            }
        }
    }
}

/// Under `strict`, move the first interval that ends at zero off it.
fn leave_zero<T>(roots: &mut [Entry<T>], fast: bool) {
    if let Some(x) = roots.iter_mut().find(|x| x.1[0].is_zero()) {
        while x.1[0].is_zero() {
            let (f, m) = refine_once(std::mem::take(&mut x.0), x.1.clone(), fast);
            (x.0, x.1) = (f, m);
        }
    }
}

/// `_real_isolate_and_disjoin(factors, K, eps, inf, sup, strict, basis=True,
/// fast)`: the negative and the positive roots of every factor, as
/// `(interval, tag, factor)`.
#[allow(clippy::type_complexity)]
pub(crate) fn real_isolate_and_disjoin<T: Clone>(
    factors: &[(ZPoly, T)],
    eps: Option<&BigRational>,
    bounds: Bounds<'_>,
    strict: bool,
    fast: bool,
) -> (
    Vec<(Interval, T, Arc<ZPoly>)>,
    Vec<(Interval, T, Arc<ZPoly>)>,
) {
    let (mut pos, mut neg): (Vec<Entry<T>>, Vec<Entry<T>>) = (vec![], vec![]);
    for (f, k) in factors {
        let basis = Arc::new(f.clone());
        for (g, m) in inner_isolate_positive_roots(f, eps, bounds, fast) {
            pos.push((g, m, k.clone(), basis.clone()));
        }
        for (g, n) in inner_isolate_negative_roots(f, eps, bounds, fast) {
            neg.push((g, n, k.clone(), basis.clone()));
        }
    }
    disjoin_all(&mut pos, strict, fast);
    disjoin_all(&mut neg, strict, fast);
    if strict {
        leave_zero(&mut neg, fast);
        leave_zero(&mut pos, fast);
    }
    let neg = neg
        .into_iter()
        .map(|(_, m, k, f)| (negated_interval(&m), k, f))
        .collect();
    let pos = pos
        .into_iter()
        .map(|(_, m, k, f)| (mobius_to_interval(&m), k, f))
        .collect();
    (neg, pos)
}

/// `dup_isolate_real_roots_list(polys, K, eps, inf, sup, strict, basis=True,
/// fast)`: the real roots of all of `polys` (over `ZZ` or `QQ`), each with
/// the multiplicity in every polynomial having it and its irreducible
/// factor.
pub fn dup_isolate_real_roots_list_basis(
    polys: &[Vec<Coef>],
    k: &Dom,
    eps: Option<&BigRational>,
    inf: Option<&BigRational>,
    sup: Option<&BigRational>,
    strict: bool,
    fast: bool,
) -> PResult<Vec<IsolatedRoot>> {
    isolate_list(polys, k, eps, inf, sup, strict, fast, false)
}

/// Rectangle edges need square-free, pairwise-coprime basis polynomials,
/// not irreducible factors. Keep the public basis-returning API unchanged.
pub(crate) fn isolate_edge_basis(
    polys: &[Vec<Coef>],
    k: &Dom,
    inf: &BigRational,
    sup: &BigRational,
) -> PResult<Vec<IsolatedRoot>> {
    isolate_list(polys, k, None, Some(inf), Some(sup), true, true, true)
}

#[allow(clippy::too_many_arguments)]
fn isolate_list(
    polys: &[Vec<Coef>],
    k: &Dom,
    eps: Option<&BigRational>,
    inf: Option<&BigRational>,
    sup: Option<&BigRational>,
    strict: bool,
    fast: bool,
    gcd_free: bool,
) -> PResult<Vec<IsolatedRoot>> {
    let bounds = Bounds { inf, sup };
    let zeros = bounds.contains_zero();
    let mut zero_indices = Indices::new();
    // Insertion-ordered, as SymPy's dict.
    let mut factors: Vec<(ZPoly, Indices)> = vec![];
    for (i, p) in polys.iter().enumerate() {
        let p = to_zz(p, k, "isolation of real roots")?;
        let (j, p) = zpoly::terms_gcd(&p);
        if zeros && j > 0 {
            zero_indices.insert(i, j);
        }
        if p.len() <= 1 {
            continue;
        }
        let parts = if gcd_free {
            let (_, parts) =
                bela_polys::sqfreetools::dup_sqf_list(&zpoly::to_coefs(&p), &Dom::ZZ, false)?;
            Arc::new(
                parts
                    .into_iter()
                    .map(|(f, m)| (zpoly::from_coefs(&f), m))
                    .collect(),
            )
        } else {
            factor_zz(p)?
        };
        for (f, m) in parts.iter().cloned() {
            match factors.iter_mut().find(|(g, _)| *g == f) {
                Some((_, indices)) => {
                    indices.insert(i, m);
                }
                None => factors.push((f, BTreeMap::from([(i, m)]))),
            }
        }
    }
    let factors = if gcd_free {
        coprime_basis(factors)?
    } else {
        factors
    };
    let (neg, pos) = real_isolate_and_disjoin(&factors, eps, bounds, strict, fast);
    let root = |(interval, indices, basis)| IsolatedRoot {
        interval,
        indices,
        basis,
    };
    let mut roots: Vec<IsolatedRoot> = neg.into_iter().map(root).collect();
    if zeros && !zero_indices.is_empty() {
        roots.push(IsolatedRoot {
            interval: (BigRational::zero(), BigRational::zero()),
            indices: zero_indices,
            basis: Arc::new(vec![BigInt::one(), BigInt::zero()]),
        });
    }
    roots.extend(pos.into_iter().map(root));
    roots.sort_by(|x, y| x.interval.cmp(&y.interval));
    Ok(roots)
}

/// Irreducible factors with their multiplicities.
type Factors = Arc<Vec<(ZPoly, usize)>>;

/// The irreducible factors of an integer polynomial (`dup_factor_list`), kept
/// for a while: refining a complex root's box isolates the roots of the
/// same side polynomials on every rectangle sharing that side.
fn factor_zz(p: ZPoly) -> PResult<Factors> {
    use std::cell::RefCell;
    use std::collections::HashMap;
    thread_local! {
        static CACHE: RefCell<HashMap<ZPoly, Factors>> =
            RefCell::new(HashMap::new());
    }
    if let Some(hit) = CACHE.with(|c| c.borrow().get(&p).cloned()) {
        return Ok(hit);
    }
    let factors: Arc<Vec<(ZPoly, usize)>> = Arc::new(
        dup_factor_list(&zpoly::to_coefs(&p), &Dom::ZZ)?
            .1
            .into_iter()
            .map(|(f, m)| (zpoly::from_coefs(&f), m))
            .collect(),
    );
    if bela_par::work::stop() {
        // Cut short: these may not be the factors.
        return Ok(factors);
    }
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        if c.len() >= 256 {
            c.clear();
        }
        c.insert(p, factors.clone());
    });
    Ok(factors)
}

/// `dup_isolate_real_roots_list(polys, K, eps, inf, sup, strict, fast)`, as
/// `intervals(F_list)` returns it: `((s, t), {index: multiplicity})`.
pub fn dup_isolate_real_roots_list(
    polys: &[Vec<Coef>],
    k: &Dom,
    eps: Option<&BigRational>,
    inf: Option<&BigRational>,
    sup: Option<&BigRational>,
    strict: bool,
    fast: bool,
) -> PResult<Vec<(Interval, Indices)>> {
    Ok(
        dup_isolate_real_roots_list_basis(polys, k, eps, inf, sup, strict, fast)?
            .into_iter()
            .map(|r| (r.interval, r.indices))
            .collect(),
    )
}

/// Refine square-free components by gcd intersections, carrying every
/// original polynomial's multiplicity. No irreducible factorization.
fn coprime_basis(parts: Vec<(ZPoly, Indices)>) -> PResult<Vec<(ZPoly, Indices)>> {
    use bela_polys::densearith::dup_exquo;
    use bela_polys::euclidtools::dup_inner_gcd;
    let mut basis: Vec<(ZPoly, Indices)> = Vec::new();
    for (f, tag) in parts {
        let mut f = zpoly::to_coefs(&f);
        let mut refined = Vec::new();
        for (g, old_tag) in basis {
            if f.len() <= 1 {
                refined.push((g, old_tag));
                continue;
            }
            let g = zpoly::to_coefs(&g);
            let (h, fq, gq) = dup_inner_gcd(&f, &g, &Dom::ZZ)?;
            if h.len() <= 1 {
                refined.push((zpoly::from_coefs(&g), old_tag));
                continue;
            }
            // Verify the reconstruction locally as well as relying on the
            // gcd kernel's exact cofactor contract.
            debug_assert_eq!(dup_exquo(&f, &h, &Dom::ZZ)?, fq);
            debug_assert_eq!(dup_exquo(&g, &h, &Dom::ZZ)?, gq);
            if gq.len() > 1 {
                refined.push((zpoly::from_coefs(&gq), old_tag.clone()));
            }
            let mut merged = old_tag;
            for (i, m) in &tag {
                if let Some(old) = merged.insert(*i, *m) {
                    debug_assert_eq!(old, *m);
                }
            }
            refined.push((zpoly::from_coefs(&h), merged));
            f = fq;
        }
        if f.len() > 1 {
            refined.push((zpoly::from_coefs(&f), tag));
        }
        basis = refined;
    }
    Ok(basis)
}

#[cfg(test)]
#[path = "disjoin/basis_tests.rs"]
mod basis_tests;
