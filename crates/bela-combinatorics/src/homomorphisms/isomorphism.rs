//! Searching for isomorphisms (`group_isomorphism`, `is_isomorphic`).

use num_integer::Integer as _;

use super::{Groups, Hom, HomCheck, Kind, OrderVal, apply, homomorphism, invert, is_isomorphism};
use crate::{Error, Result};

/// The k-permutations of `0..n` in `itertools.permutations` order.
fn permutations(n: usize, k: usize) -> impl Iterator<Item = Vec<usize>> {
    // Search lazily: the target contains all group elements, not just its
    // generators, so materializing nPk candidates would exhaust memory.
    let mut current = (k <= n).then(|| (0..k).collect::<Vec<_>>());
    std::iter::from_fn(move || {
        let out = current.take()?;
        for pos in (0..k).rev() {
            if let Some(next) = (out[pos] + 1..n).find(|i| !out[..pos].contains(i)) {
                let mut v = out[..pos].to_vec();
                v.push(next);
                for i in 0..n {
                    if v.len() == k {
                        break;
                    }
                    if !v.contains(&i) {
                        v.push(i);
                    }
                }
                current = Some(v);
                break;
            }
        }
        Some(out)
    })
}

/// `group_isomorphism(G, H, isomorphism)`: whether `G` and `H` are
/// isomorphic and, with `isomorphism`, an isomorphism (or `None`).
#[allow(clippy::type_complexity)]
pub fn group_isomorphism<S: Groups>(
    s: &mut S,
    g: &S::G,
    h: &S::G,
    isomorphism: bool,
) -> Result<(bool, Option<Hom<S::G, S::E>>)> {
    let (kg, kh) = (s.kind(g)?, s.kind(h)?);
    if kg == Kind::Free || kh == Kind::Free {
        return Err(Error::type_(
            "The group must be a PermutationGroup or an FpGroup",
        ));
    }
    let (mut g, mut h) = (g.clone(), h.clone());
    if kg == Kind::Fp && kh == Kind::Fp {
        g = s.simplify(&g)?;
        h = s.simplify(&h)?;
        let (gg, hg) = (s.generators(&g)?, s.generators(&h)?);
        let mut same = gg.len() == hg.len();
        if same {
            for (a, b) in gg.iter().zip(&hg) {
                if !s.eq(a, b)? {
                    same = false;
                    break;
                }
            }
        }
        if same {
            if !isomorphism {
                return Ok((true, None));
            }
            let t = homomorphism(s, &g, &h, &gg, &hg, true)?;
            return Ok((true, Some(t)));
        }
    }
    let g_order = s.order(&g)?;
    let h_order = s.order(&h)?;
    if g_order == OrderVal::Infinite {
        return Err(Error::not_implemented(
            "Isomorphism methods are not implemented for infinite groups.",
        ));
    }
    let mut h_iso = None;
    let target = if kh == Kind::Fp {
        if h_order == OrderVal::Infinite {
            return Err(Error::not_implemented(
                "Isomorphism methods are not implemented for infinite groups.",
            ));
        }
        let (p, t) = s.to_perm_group(&h)?;
        h_iso = Some(t);
        p
    } else {
        h.clone()
    };
    if !g_order.same(&h_order) || s.is_abelian(&g)? != s.is_abelian(&h)? {
        return Ok((false, None));
    }
    if !isomorphism {
        let n = g_order.as_int().unwrap_or_default();
        if n.gcd(&bela_ntheory::totient(&n)) == 1.into() {
            return Ok((true, None));
        }
    }
    let gens = s.generators(&g)?;
    let tgens = s.elements(&target)?;
    let identity = s.identity(&target)?;
    // The relators, generators and identity are the same for every
    // candidate; each generator's image is that of the first equal
    // generator (`dict(zip(gens, images))`), whatever the images are.
    // (Prepared at the first candidate, where the source first reads them.)
    let mut prepared: Option<(HomCheck<S>, Vec<Option<usize>>)> = None;
    // Different elements have different images, and generators that are equal
    // in the group have the same one.
    let mut in_perm = if s.kind(&g)? == Kind::Fp {
        Some(s.to_perm_group(&g)?.1)
    } else {
        None
    };
    let mut distinct: Vec<S::E> = vec![];
    let mut class = Vec::with_capacity(gens.len());
    for x in &gens {
        let x = match in_perm.as_mut() {
            Some(t) => apply(s, t, x)?,
            None => x.clone(),
        };
        let mut found = None;
        for (j, y) in distinct.iter().enumerate() {
            if s.eq(y, &x)? {
                found = Some(j);
                break;
            }
        }
        class.push(found.unwrap_or(distinct.len()));
        if found.is_none() {
            distinct.push(x);
        }
    }
    for subset in permutations(tgens.len(), distinct.len()) {
        let mut images: Vec<S::E> = class.iter().map(|&j| tgens[subset[j]].clone()).collect();
        while images.len() < gens.len() {
            images.push(identity.clone());
        }
        if prepared.is_none() {
            let check = HomCheck::new(s, &g, &target)?;
            let mut first = Vec::with_capacity(check.gens.len());
            for x in &check.gens {
                let mut found = None;
                for (j, y) in gens.iter().enumerate() {
                    if s.eq(y, x)? {
                        found = Some(j);
                        break;
                    }
                }
                first.push(found);
            }
            prepared = Some((check, first));
        }
        let (check, first) = prepared.as_ref().expect("prepared");
        if check.holds(s, &target, |_, gi| Ok(first[gi].map(|j| images[j].clone())))? {
            if let Some(t) = h_iso.as_mut() {
                images = images
                    .iter()
                    .map(|x| invert(s, t, x))
                    .collect::<Result<_>>()?;
            }
            let mut t = homomorphism(s, &g, &h, &gens, &images, false)?;
            if is_isomorphism(s, &mut t)? {
                return Ok((true, if isomorphism { Some(t) } else { None }));
            }
        }
    }
    Ok((false, None))
}

#[cfg(test)]
#[path = "isomorphism/tests.rs"]
mod tests;
