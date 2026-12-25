//! Orbits and stabilizers of permutation generators (`_orbit`, `_orbits`,
//! `_orbit_transversal`, `_stabilizer`, `schreier_vector`, `orbit_rep`).
//! Orbits come back in the order their points were found, which is the
//! insertion order of the Python set SymPy builds from them.

use crate::perm::{self, Af};
use crate::pyset::IntSet;
use crate::{Error, ErrorKind, Result};

fn index_error(m: &str) -> Error {
    Error {
        kind: ErrorKind::Index,
        message: m.into(),
    }
}

/// `v = [None]*degree; v[alpha] = ...`: the `IndexError` SymPy's
/// `_stabilizer` and `schreier_vector` raise for a point past the degree.
fn check_point(degree: usize, alpha: usize) -> Result<()> {
    if alpha >= degree {
        return Err(index_error("list assignment index out of range"));
    }
    Ok(())
}

/// [`stabilizer`] of a point given by the caller: `IndexError` past the
/// degree, as SymPy.
pub fn stabilizer_checked(degree: usize, gens: &[Af], alpha: usize) -> Result<Vec<Af>> {
    check_point(degree, alpha)?;
    Ok(stabilizer(degree, gens, alpha))
}

/// [`schreier_vector`] of a point given by the caller: `IndexError` past
/// the degree, as SymPy.
pub fn schreier_vector_checked(
    degree: usize,
    gens: &[Af],
    alpha: usize,
) -> Result<Vec<Option<i64>>> {
    check_point(degree, alpha)?;
    Ok(schreier_vector(degree, gens, alpha))
}

/// [`orbit_rep`] with a point and Schreier vector given by the caller:
/// Python's list indexing (negative generator indices count from the end)
/// and its `IndexError`/`ValueError`/`TypeError`, as SymPy's loop raises
/// them.
pub fn orbit_rep_checked(
    degree: usize,
    gens: &[Af],
    beta: usize,
    sv: &[Option<i64>],
) -> Result<Option<Af>> {
    let at = |b: usize| {
        sv.get(b)
            .copied()
            .ok_or_else(|| index_error("list index out of range"))
    };
    let Some(mut k) = at(beta)? else {
        return Ok(None);
    };
    let mut beta = beta;
    let mut a: Vec<&[usize]> = Vec::new();
    while k != -1 {
        let i = if k < 0 { k + gens.len() as i64 } else { k };
        let g = usize::try_from(i)
            .ok()
            .and_then(|i| gens.get(i))
            .ok_or_else(|| index_error("list index out of range"))?;
        a.push(g);
        if a.len() > degree {
            // The way back to `alpha` passes no point twice.
            return Err(Error::value("not a Schreier vector of this group"));
        }
        beta = g
            .iter()
            .position(|&x| x == beta)
            .ok_or_else(|| Error::value(format!("{beta} is not in list")))?;
        k = at(beta)?
            .ok_or_else(|| Error::type_("list indices must be integers or slices, not NoneType"))?;
    }
    Ok(Some(if a.is_empty() {
        perm::identity(degree)
    } else {
        perm::rmuln(&a)
    }))
}

/// The orbit of the point `alpha`, in breadth-first order.
pub fn orbit(degree: usize, gens: &[Af], alpha: usize) -> Vec<usize> {
    orbit_union(degree, gens, &[alpha])
}

/// The orbit of the points `alpha` under the action on points
/// (`action='union'`, or a single point).
pub fn orbit_union(degree: usize, gens: &[Af], alpha: &[usize]) -> Vec<usize> {
    let mut orb = alpha.to_vec();
    let mut used = vec![false; degree];
    for &a in alpha {
        used[a] = true;
    }
    let mut k = 0;
    while k < orb.len() {
        let b = orb[k];
        for g in gens {
            let t = g[b];
            if !used[t] {
                orb.push(t);
                used[t] = true;
            }
        }
        k += 1;
    }
    orb
}

/// The orbit of the tuple `alpha` (`action='tuples'`).
pub fn orbit_tuples(gens: &[Af], alpha: &[usize]) -> Vec<Vec<usize>> {
    let mut orb = vec![alpha.to_vec()];
    let mut used: std::collections::HashSet<Vec<usize>> = orb.iter().cloned().collect();
    let mut k = 0;
    while k < orb.len() {
        for g in gens {
            let t: Vec<usize> = orb[k].iter().map(|&x| g[x]).collect();
            if used.insert(t.clone()) {
                orb.push(t);
            }
        }
        k += 1;
    }
    orb
}

/// The orbit of the set `alpha` (`action='sets'`), each set as the tuple
/// of a Python frozenset of it (in that frozenset's iteration order).
pub fn orbit_sets(gens: &[Af], alpha: &[usize]) -> Vec<Vec<usize>> {
    let key = |pts: &[usize]| {
        let mut s = pts.to_vec();
        s.sort_unstable();
        s.dedup();
        s
    };
    let mut orb = vec![key(alpha)];
    let mut shown = vec![IntSet::from_ints(alpha.iter().copied()).to_vec()];
    let mut used: std::collections::HashSet<Vec<usize>> = orb.iter().cloned().collect();
    let mut k = 0;
    while k < orb.len() {
        for g in gens {
            let image: Vec<usize> = shown[k].iter().map(|&x| g[x]).collect();
            let t = key(&image);
            if used.insert(t.clone()) {
                orb.push(t);
                shown.push(IntSet::from_ints(image).to_vec());
            }
        }
        k += 1;
    }
    shown
}

/// `_orbits(degree, gens)`: the orbits, by smallest point.
pub fn orbits(degree: usize, gens: &[Af]) -> Vec<Vec<usize>> {
    let mut seen = vec![false; degree];
    let mut out = Vec::new();
    for i in 0..degree {
        if !seen[i] {
            let o = orbit(degree, gens, i);
            for &p in &o {
                seen[p] = true;
            }
            out.push(o);
        }
    }
    out
}

/// One orbit-transversal entry: the point, the element taking `alpha`
/// there, and the word for it (indices into the generators, applied last
/// first).
pub type TransversalItem = (usize, Af, Vec<usize>);

/// `_orbit_transversal(degree, gens, alpha, pairs=True, slp=True)`.
pub fn orbit_transversal(degree: usize, gens: &[Af], alpha: usize) -> Vec<TransversalItem> {
    let mut tr: Vec<TransversalItem> = vec![(alpha, perm::identity(degree), Vec::new())];
    let mut used = vec![false; degree];
    used[alpha] = true;
    let mut k = 0;
    while k < tr.len() {
        let x = tr[k].0;
        for (gi, g) in gens.iter().enumerate() {
            let t = g[x];
            if !used[t] {
                // `gens.index(gn)`: the first generator equal to it.
                let idx = gens.iter().position(|h| h == g).unwrap_or(gi);
                let mut slp = vec![idx];
                slp.extend_from_slice(&tr[k].2);
                let px = perm::rmul(g, &tr[k].1);
                tr.push((t, px, slp));
                used[t] = true;
            }
        }
        k += 1;
    }
    tr
}

/// `_stabilizer(degree, gens, alpha)`: Schreier generators of the
/// stabilizer of `alpha`.
pub fn stabilizer(degree: usize, gens: &[Af], alpha: usize) -> Vec<Af> {
    let mut orb = vec![alpha];
    let mut table: Vec<Option<Af>> = vec![None; degree];
    let mut table_inv: Vec<Option<Af>> = vec![None; degree];
    table[alpha] = Some(perm::identity(degree));
    table_inv[alpha] = Some(perm::identity(degree));
    let mut used = vec![false; degree];
    used[alpha] = true;
    let mut stab: Vec<Af> = Vec::new();
    let mut k = 0;
    while k < orb.len() {
        let b = orb[k];
        for g in gens {
            let t = g[b];
            if !used[t] {
                let gt = perm::rmul(g, table[b].as_ref().unwrap());
                orb.push(t);
                table_inv[t] = Some(perm::invert(&gt));
                table[t] = Some(gt);
                used[t] = true;
            } else {
                let sg = perm::rmuln(&[
                    table_inv[t].as_ref().unwrap(),
                    g,
                    table[b].as_ref().unwrap(),
                ]);
                if !stab.contains(&sg) {
                    stab.push(sg);
                }
            }
        }
        k += 1;
    }
    stab
}

/// `schreier_vector(alpha)`: for each point of the orbit, the index of
/// the generator that reached it (-1 at `alpha`); `None` off the orbit.
pub fn schreier_vector(degree: usize, gens: &[Af], alpha: usize) -> Vec<Option<i64>> {
    let mut v = vec![None; degree];
    v[alpha] = Some(-1);
    let mut orb = vec![alpha];
    let mut used = vec![false; degree];
    used[alpha] = true;
    let mut k = 0;
    while k < orb.len() {
        let b = orb[k];
        for (i, g) in gens.iter().enumerate() {
            let t = g[b];
            if !used[t] {
                orb.push(t);
                used[t] = true;
                v[t] = Some(i as i64);
            }
        }
        k += 1;
    }
    v
}

/// `orbit_rep(alpha, beta, schreier_vector)`: an element taking `alpha`
/// to `beta`, or `None` when `beta` is off the orbit.
pub fn orbit_rep(degree: usize, gens: &[Af], beta: usize, sv: &[Option<i64>]) -> Option<Af> {
    let mut k = sv[beta]?;
    let mut beta = beta;
    let mut a: Vec<&[usize]> = Vec::new();
    while k != -1 {
        let g = &gens[k as usize];
        a.push(g);
        beta = g.iter().position(|&x| x == beta).unwrap();
        k = sv[beta].unwrap_or(-1);
    }
    if a.is_empty() {
        Some(perm::identity(degree))
    } else {
        Some(perm::rmuln(&a))
    }
}
