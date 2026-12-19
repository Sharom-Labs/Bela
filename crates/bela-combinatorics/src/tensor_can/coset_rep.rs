//! `double_coset_can_rep`: the canonical representative of the double
//! coset `D*g*S` of slot symmetries `S` and dummy symmetries `D`
//! (Butler-Portugal), or 0 when the tensor vanishes.

use super::bsgs::{Sym, dummy_sgs};
use crate::group::dict::Transversal;
use crate::group::orbits;
use crate::perm::{self, Af};
use crate::pyset::IntSet;
use crate::{Error, Result};

/// `transversal2coset(size, base, transversal)`.
fn transversal2coset(size: usize, base: &[usize], trs: &[Transversal]) -> Vec<Vec<Af>> {
    let id = perm::identity(size);
    let mut a: Vec<Vec<Af>> = Vec::new();
    let mut j = 0;
    for i in 0..size {
        if base.contains(&i) {
            let mut v: Vec<Af> = trs[j].values().cloned().collect();
            v.sort();
            a.push(v);
            j += 1;
        } else {
            a.push(vec![id.clone()]);
        }
    }
    let mut j = a.len() as isize - 1;
    while j >= 0 && a[j as usize] == [id.clone()] {
        j -= 1;
    }
    a.truncate((j + 1) as usize);
    a
}

/// `_min_dummies(dummies, sym, indices)`.
fn min_dummies(dummies: &[Vec<usize>], indices: &[usize]) -> Vec<usize> {
    let m: Vec<Option<usize>> = dummies.iter().map(|d| d.iter().min().copied()).collect();
    indices
        .iter()
        .map(|&i| {
            for (j, d) in dummies.iter().enumerate() {
                if d.contains(&i) {
                    return m[j].unwrap();
                }
            }
            i
        })
        .collect()
}

/// `_dumx_remove(dumx, dumx_flat, p0)`: drop `p0` and its partner.
fn dumx_remove(dumx: &mut [Vec<usize>], flat: &mut Vec<usize>, p0: usize) {
    for dx in dumx.iter_mut() {
        let Some(k) = dx.iter().position(|&x| x == p0) else {
            continue;
        };
        let paired = if k % 2 == 0 { dx[k + 1] } else { dx[k - 1] };
        dx.retain_first(p0);
        dx.retain_first(paired);
        flat.retain_first(p0);
        flat.retain_first(paired);
    }
}

trait RemoveFirst {
    fn retain_first(&mut self, x: usize);
}

impl RemoveFirst for Vec<usize> {
    /// `list.remove(x)`.
    fn retain_first(&mut self, x: usize) {
        if let Some(p) = self.iter().position(|&y| y == x) {
            self.remove(p);
        }
    }
}

fn dsgs(dumx: &[Vec<usize>], sym: &[Sym], n: usize) -> Result<Vec<Af>> {
    let mut out = Vec::new();
    for (d, s) in dumx.iter().zip(sym) {
        out.extend(dummy_sgs(d, *s, n)?);
    }
    Ok(out)
}

/// `double_coset_can_rep(dummies, sym, b_S, sgens, S_transversals, g)`;
/// `None` for SymPy's 0.
pub fn double_coset_can_rep(
    dummies: &[Vec<usize>],
    sym: &[Sym],
    b_s: &[usize],
    sgens: &[Af],
    s_transversals: &[Transversal],
    g: &[usize],
) -> Result<Option<Af>> {
    let size = g.len();
    // `num_dummies = size - 2` is negative for a size below 2: every
    // `dummy_sgs(dumx[i], sym[i], num_dummies)` is "List too large".
    if size < 2 && !sym.is_empty() {
        return Err(Error::value("List too large"));
    }
    let num_dummies = size.saturating_sub(2);
    let indices: Vec<usize> = (0..num_dummies).collect();
    let all_metrics_with_sym = sym.iter().all(|s| s.is_some());
    let mut dumx: Vec<Vec<usize>> = dummies.to_vec();
    let mut dumx_flat: Vec<usize> = dumx.iter().flatten().copied().collect();
    let mut b_s = b_s.to_vec();
    let mut sgensx: Vec<Af> = sgens.to_vec();
    let s_cosets = if b_s.is_empty() {
        Vec::new()
    } else {
        transversal2coset(size, &b_s, s_transversals)
    };
    let mut dsgsx = dsgs(&dumx, sym, num_dummies)?;
    let idn = perm::identity(size);
    let mut tab: Vec<(Af, Af, Af)> = vec![(idn.clone(), idn.clone(), g.to_vec())];
    for b in 0..num_dummies {
        let testb = b_s.contains(&b) && !sgensx.is_empty();
        let deltab: Vec<usize> = if testb {
            IntSet::from_ints(orbits::orbit(size, &sgensx, b)).to_vec()
        } else {
            vec![b]
        };
        let md: Vec<usize> = if all_metrics_with_sym {
            min_dummies(&dumx, &indices)
        } else {
            (0..num_dummies)
                .map(|ii| *orbits::orbit(size, &dsgsx, ii).iter().min().unwrap())
                .collect()
        };
        let p_i = tab
            .iter()
            .map(|(_, _, h)| deltab.iter().map(|&x| md[h[x]]).min().unwrap())
            .min()
            .unwrap();
        let dxtrav: Option<Vec<Af>> = if dsgsx.is_empty() {
            None
        } else {
            let t = orbits::orbit_transversal(size, &dsgsx, p_i);
            Some(t.into_iter().map(|(_, a, _)| perm::invert(&a)).collect())
        };
        let mut deltap: Vec<usize> = vec![p_i];
        for (ii, dx) in dumx.iter().enumerate() {
            if let Some(pos) = dx.iter().position(|&x| x == p_i) {
                deltap = if sym[ii].is_some() {
                    dx.clone()
                } else {
                    dx.iter().skip(pos % 2).step_by(2).copied().collect()
                };
                break;
            }
        }
        let mut tab1: Vec<(Af, Af, Af)> = Vec::new();
        while let Some((s, d, h)) = tab.pop() {
            if deltab.iter().map(|&x| md[h[x]]).min().unwrap() != p_i {
                continue;
            }
            let deltab1: Vec<usize> = deltab
                .iter()
                .copied()
                .filter(|&x| md[h[x]] == p_i)
                .collect();
            let dg = perm::rmul(&d, g);
            let dginv = perm::invert(&dg);
            let sdeltab: Vec<usize> = deltab1.iter().map(|&x| s[x]).collect();
            let gdeltap: Vec<usize> = deltap.iter().map(|&x| dginv[x]).collect();
            let next: Vec<usize> = sdeltab
                .iter()
                .copied()
                .filter(|x| gdeltap.contains(x))
                .collect();
            for j in next {
                let s1: Af = if testb {
                    match s_cosets[b].iter().find(|hh| s[hh[b]] == j) {
                        None => continue,
                        Some(hh) => hh.iter().map(|&ix| s[ix]).collect(),
                    }
                } else {
                    s.clone()
                };
                let d1: Af = match &dxtrav {
                    Some(tr) => match tr.iter().find(|hh| hh[dg[j]] == p_i) {
                        None => continue,
                        Some(hh) => hh.clone(),
                    },
                    None => {
                        if p_i != dg[j] {
                            continue;
                        }
                        idn.clone()
                    }
                };
                let d1: Af = d.iter().map(|&ix| d1[ix]).collect();
                let h1: Af = s1.iter().map(|&ix| d1[g[ix]]).collect();
                tab1.push((s1, d1, h1));
            }
        }
        tab1.sort_by(|a, b| a.2.cmp(&b.2));
        let mut prev = vec![0usize; size];
        while let Some((s, d, h)) = tab1.pop() {
            if h[..num_dummies] == prev[..num_dummies] {
                if h[size - 1] != prev[size - 1] {
                    return Ok(None);
                }
            } else {
                tab.push((s, d, h.clone()));
            }
            prev = h;
        }
        sgensx.retain(|h| h[b] == b);
        if let Some(p) = b_s.iter().position(|&x| x == b) {
            b_s.remove(p);
        }
        dumx_remove(&mut dumx, &mut dumx_flat, p_i);
        dsgsx = dsgs(&dumx, sym, num_dummies)?;
    }
    Ok(Some(tab[0].2.clone()))
}
