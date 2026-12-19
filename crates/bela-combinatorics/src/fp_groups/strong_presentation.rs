//! Strong presentations of permutation groups (SymPy's
//! `PermutationGroup.strong_presentation`, Sims' Verify algorithm, [1]
//! Holt, Chapter 6): relators in the strong generators `x_i`, built up
//! the stabilizer chain with `_verify` and `_block_verify`.

use super::Presentation;
use crate::free_groups::Word;
use crate::group::dict::OrdDict;
use crate::group::homomorphism::block_homomorphism;
use crate::group::series::group;
use crate::group::{PermGroup, orbits};
use crate::perm::{self, Af};
use crate::pyset::{IntSet, PySet, int_hash, perm_set, tuple_hash};
use crate::{Error, ErrorKind, Result};

/// A homomorphism from the free group on `images.len()` generators to a
/// permutation group (SymPy's `GroupHomomorphism` with a free domain).
#[derive(Clone)]
struct FreeHom {
    images: Vec<Af>,
    codomain_degree: usize,
    codomain: PermGroup,
    image: Option<PermGroup>,
    inverses: Option<OrdDict<Af, Word>>,
}

impl FreeHom {
    fn new(images: Vec<Af>, codomain: PermGroup) -> FreeHom {
        FreeHom {
            images,
            codomain_degree: codomain.degree,
            codomain,
            image: None,
            inverses: None,
        }
    }

    /// `self(w)`.
    fn apply(&self, w: &Word) -> Af {
        let mut value = perm::identity(self.codomain_degree);
        for &(g, p) in &w.0 {
            value = perm::mul(&value, &perm::pow(&self.images[g as usize], p));
        }
        value
    }

    fn image(&mut self) -> Result<&mut PermGroup> {
        if self.image.is_none() {
            let values: Vec<Af> = perm_set(self.images.iter().cloned())
                .iter()
                .cloned()
                .collect();
            for v in &values {
                if !self.codomain.contains(v, true)? {
                    return Err(Error::value(
                        "The group does not contain the supplied generators",
                    ));
                }
            }
            self.image = Some(group(values));
        }
        Ok(self.image.as_mut().unwrap())
    }

    fn invs(&mut self) -> Result<OrdDict<Af, Word>> {
        let mut inv: OrdDict<Af, Word> = OrdDict::new();
        for (k, v) in self.images.iter().enumerate() {
            if !(inv.contains(v) || perm::is_identity(v)) {
                inv.insert(v.clone(), Word::generator(k as u32));
            }
        }
        let image = self.image()?;
        for g in image.strong_gens() {
            if inv.contains(&g) || perm::is_identity(&g) {
                continue;
            }
            let mut w = Word::identity();
            let mut parts = image
                .strong_gens_slp
                .get(&g)
                .cloned()
                .ok_or_else(key_error)?;
            parts.reverse();
            for s in parts {
                w = w.mul(&lookup(&inv, &s)?);
            }
            inv.insert(g, w);
        }
        Ok(inv)
    }

    /// `self.invert(g)`: a word mapping to `g`.
    fn invert(&mut self, g: &[usize]) -> Result<Word> {
        if self.inverses.is_none() {
            self.inverses = Some(self.invs()?);
        }
        let mut gens = self.image()?.generator_product(g, false)?;
        gens.reverse();
        let inv = self.inverses.as_ref().unwrap();
        let mut w = Word::identity();
        for s in gens {
            if perm::is_identity(&s) {
                continue;
            }
            w = w.mul(&lookup(inv, &s)?);
        }
        Ok(w)
    }
}

fn key_error() -> Error {
    Error::value("KeyError")
}

/// `inverses[s]`, else `inverses[s**-1]**-1`.
fn lookup(inv: &OrdDict<Af, Word>, s: &[usize]) -> Result<Word> {
    if let Some(w) = inv.get(&s.to_vec()) {
        return Ok(w.clone());
    }
    inv.get(&perm::invert(s))
        .map(|w| w.inverse())
        .ok_or_else(key_error)
}

/// The points of the orbit of `alpha`, as the Python set SymPy has.
fn orbit_set(g: &PermGroup, alpha: usize) -> IntSet {
    IntSet::from_ints(orbits::orbit(g.degree, &g.gens, alpha))
}

fn same_points(a: &IntSet, b: &IntSet) -> bool {
    a.len() == b.len() && a.iter().all(|&x| b.has(x))
}

fn union(a: &IntSet, b: &IntSet) -> IntSet {
    let mut u = a.copy();
    u.merge(b);
    u
}

/// `K.generator_product(p, original=True)`, `None` for SymPy's
/// ValueError (a size mismatch).
fn gen_product(k: &mut PermGroup, p: &[usize]) -> Result<Option<Vec<Af>>> {
    match k.generator_product(p, true) {
        Ok(v) => Ok(Some(v)),
        Err(e) if e.kind == ErrorKind::Value => Ok(None),
        Err(e) => Err(e),
    }
}

/// `H._verify(K, phi, z, alpha)`: relators completing a presentation of
/// `K` to one of `H` (`Err(perm)` when `K` is not the stabilizer).
fn verify(
    h: &mut PermGroup,
    k: &mut PermGroup,
    phi: &mut FreeHom,
    z: &[usize],
    alpha: usize,
) -> Result<std::result::Result<Vec<Word>, Af>> {
    let orbit = orbit_set(h, alpha);
    let beta = perm::invert(z)[alpha];
    let k_beta = group(orbits::stabilizer(k.degree, &k.gens, beta));
    let mut gammas = vec![alpha, beta];
    let mut set: PySet<Vec<usize>> = PySet::new();
    for &o in orbit.iter() {
        let t = orbit_set(&k_beta, o).to_vec();
        let hh = tuple_hash(
            t.iter()
                .map(|&x| int_hash(x as i64))
                .collect::<Vec<_>>()
                .into_iter(),
        );
        set.add(hh, t);
    }
    for orb in set.iter() {
        if !gammas.contains(&orb[0]) {
            gammas.push(orb[0]);
        }
    }
    let mut betas = vec![alpha, beta];
    let mut transversal: OrdDict<usize, Word> = OrdDict::new();
    transversal.insert(alpha, phi.invert(&h.identity())?);
    transversal.insert(beta, phi.invert(&perm::invert(z))?);
    for (s, g, _) in orbits::orbit_transversal(k.degree, &k.gens, beta) {
        if !transversal.contains(&s) {
            let w = transversal.get(&beta).unwrap().mul(&phi.invert(&g)?);
            transversal.insert(s, w);
        }
    }
    let mut un = union(&orbit_set(k, alpha), &orbit_set(k, beta));
    while un.len() < orbit.len() {
        let mut progressed = false;
        for &gamma in &gammas.clone() {
            if un.has(gamma) {
                let r = z[gamma];
                if !un.has(r) {
                    betas.push(r);
                    let w = transversal.get(&gamma).unwrap().mul(&phi.invert(z)?);
                    transversal.insert(r, w);
                    for (s, g, _) in orbits::orbit_transversal(k.degree, &k.gens, r) {
                        if !transversal.contains(&s) {
                            let w = transversal.get(&r).unwrap().mul(&phi.invert(&g)?);
                            transversal.insert(s, w);
                        }
                    }
                    un = union(&un, &orbit_set(k, r));
                    progressed = true;
                    break;
                }
            }
        }
        if !progressed {
            return Err(Error::value("the orbits do not cover the orbit of alpha"));
        }
    }
    let mut rels: Vec<Word> = Vec::new();
    let push = |rels: &mut Vec<Word>, r: Word| {
        if !rels.contains(&r) {
            rels.push(r);
        }
    };
    for &b in &betas {
        let k_gens = group(orbits::stabilizer(k.degree, &k.gens, b)).gens;
        for y in k_gens {
            let tb = transversal.get(&b).unwrap().clone();
            let mut new_rel = tb.clone();
            let gens = k.generator_product(&y, true)?;
            for g in gens.iter().rev() {
                new_rel = new_rel.mul(&phi.invert(g)?);
            }
            new_rel = new_rel.mul(&tb.inverse());
            let p = phi.apply(&new_rel);
            let Some(gens) = gen_product(k, &p)? else {
                return Ok(Err(p));
            };
            for g in gens {
                new_rel = new_rel.mul(&phi.invert(&g)?.inverse());
            }
            push(&mut rels, new_rel);
        }
    }
    for &gamma in &gammas {
        let tz = transversal.get(&z[gamma]).cloned().ok_or_else(key_error)?;
        let mut new_rel = transversal
            .get(&gamma)
            .unwrap()
            .mul(&phi.invert(z)?)
            .mul(&tz.inverse());
        let p = phi.apply(&new_rel);
        let Some(gens) = gen_product(k, &p)? else {
            return Ok(Err(p));
        };
        for g in gens {
            new_rel = new_rel.mul(&phi.invert(&g)?.inverse());
        }
        push(&mut rels, new_rel);
    }
    Ok(Ok(rels))
}

/// `self._block_verify(L, alpha)`: whether `L.orbit(alpha)` is a block
/// of `self` on the orbit of `alpha`, with the block system (`Err`: an
/// element showing it is not).
fn block_verify(s: &PermGroup, l: &PermGroup, alpha: usize) -> std::result::Result<Vec<usize>, Af> {
    let mut delta = orbits::orbit(s.degree, &s.gens, alpha);
    delta.sort_unstable();
    let n = delta.len();
    let idx = |x: usize| delta.iter().position(|&d| d == x).unwrap();
    let mut p = vec![-1i64; n];
    let mut blocks = vec![usize::MAX; n];
    let mut bl: Vec<Vec<usize>> = vec![Vec::new()];
    let mut u: Vec<Af> = vec![Vec::new(); n];
    for (a, beta, _) in orbits::orbit_transversal(l.degree, &l.gens, alpha) {
        bl[0].push(a);
        let ia = idx(a);
        p[ia] = 0;
        blocks[ia] = alpha;
        u[ia] = beta;
    }
    let (mut rho, mut m) = (0usize, 0i64);
    while rho as i64 <= m {
        let beta = bl[rho][0];
        for g in &s.gens {
            let d = g[beta];
            let i_d = idx(d);
            let sigma = p[i_d];
            if sigma < 0 {
                m += 1;
                u[i_d] = perm::mul(&u[idx(beta)], g);
                p[i_d] = m;
                let rep = d;
                blocks[i_d] = rep;
                let mut newb = vec![rep];
                for &gamma in &bl[rho][1..] {
                    let i_gamma = idx(gamma);
                    let d = g[gamma];
                    let i_d = idx(d);
                    if p[i_d] < 0 {
                        u[i_d] = perm::mul(&u[i_gamma], g);
                        p[i_d] = m;
                        blocks[i_d] = rep;
                        newb.push(d);
                    } else {
                        return Err(perm::mul(
                            &perm::mul(&u[i_gamma], g),
                            &perm::invert(&u[i_d]),
                        ));
                    }
                }
                bl.push(newb);
            } else {
                for &hh in &bl[rho][1..] {
                    if !bl[sigma as usize].contains(&g[hh]) {
                        return Err(perm::mul(
                            &perm::mul(&u[idx(beta)], g),
                            &perm::invert(&u[i_d]),
                        ));
                    }
                }
            }
        }
        rho += 1;
    }
    Ok(blocks)
}

/// `GroupHomomorphism(domain, codomain, images)(elem)` for the action
/// homomorphism of the block case.
fn apply_images(
    domain: &mut PermGroup,
    codomain_degree: usize,
    images: &OrdDict<Af, Af>,
    elem: &[usize],
) -> Result<Af> {
    if !domain.contains(elem, true)? {
        return Err(Error::value(
            "The supplied element does not belong to the domain",
        ));
    }
    let mut value = perm::identity(codomain_degree);
    if perm::is_identity(elem) {
        return Ok(value);
    }
    for g in domain.generator_product(elem, true)? {
        value = match images.get(&g) {
            Some(x) => perm::mul(x, &value),
            None => perm::mul(
                &perm::invert(images.get(&perm::invert(&g)).ok_or_else(key_error)?),
                &value,
            ),
        };
    }
    Ok(value)
}

/// `G.strong_presentation()` before `simplify_presentation`: the
/// relators in the strong generators.
pub fn strong_presentation(g: &mut PermGroup) -> Result<Presentation> {
    let strong_gens = g.strong_gens();
    let mut stabs: Vec<PermGroup> = g.basic_stabilizers().into_iter().map(group).collect();
    let mut base = g.base();
    let nsg = strong_gens.len();
    let mut phi = FreeHom::new(strong_gens.clone(), g.clone());
    let mut h = group(vec![g.identity()]);
    let mut rels: Vec<Word> = Vec::new();
    let mut intermediate: Vec<Af> = Vec::new();
    while let Some(hs) = stabs.pop() {
        let alpha = base.pop().unwrap();
        // `K = H; H = stabs.pop()`.
        let mut k = std::mem::replace(&mut h, hs.clone());
        let mut new_gens: Vec<Af> = Vec::new();
        for x in hs.gens.clone() {
            if !k.contains(&x, true)? {
                new_gens.push(x);
            }
        }
        if k.order() == 1.into() {
            let z = new_gens.pop().ok_or_else(|| Error {
                kind: ErrorKind::Index,
                message: "pop from empty list".into(),
            })?;
            let o: i64 = perm::stats::order(&z).try_into().unwrap_or(i64::MAX);
            rels = vec![Word::generator(nsg as u32 - 1).pow(o)];
            intermediate = vec![z.clone()];
            k = group(intermediate.clone());
        }
        while let Some(z) = new_gens.pop() {
            intermediate.insert(0, z.clone());
            let mut k_s = group(intermediate.clone());
            let orbit = orbit_set(&k_s, alpha);
            let orbit_k = orbit_set(&k, alpha);
            let new_rels: Vec<Word> = if same_points(&orbit_k, &orbit) {
                let (mut rel, p) = if k.contains(&z, true)? {
                    (phi.invert(&z)?, z.clone())
                } else {
                    let sv = orbits::schreier_vector(k.degree, &k.gens, alpha);
                    let t = orbits::orbit_rep(k.degree, &k.gens, z[alpha], &sv)
                        .ok_or_else(|| Error::value("not in the orbit"))?;
                    let rel = phi.invert(&z)?.mul(&phi.invert(&t)?.inverse());
                    (rel, perm::mul(&z, &perm::invert(&t)))
                };
                for x in k.generator_product(&p, true)? {
                    rel = rel.mul(&phi.invert(&x)?.inverse());
                }
                vec![rel]
            } else if orbit_k.len() == 1 {
                verify(&mut k_s, &mut k, &mut phi, &z, alpha)?.unwrap_or_default()
            } else {
                match block_verify(&k_s, &k, alpha) {
                    Err(_) => {
                        return Err(Error::value(
                            "local variable 'new_rels' referenced before assignment",
                        ));
                    }
                    Ok(block) => {
                        let t = block_homomorphism(&k_s, &block);
                        let m = t.codomain.degree;
                        let d = k_s.degree;
                        let mut pp: Af = Vec::new();
                        for i in 0..m {
                            let c = crate::perm::forms::from_cycle_args(
                                &[i as i64, (i + d) as i64],
                                None,
                            )?;
                            pp = perm::mul(&pp, &c);
                        }
                        let mut images: OrdDict<Af, Af> = OrdDict::new();
                        for (x, ti) in t.images.items() {
                            images.insert(
                                x.clone(),
                                perm::mul(&perm::mul(&perm::mul(x, &pp), ti), &pp),
                            );
                        }
                        for x in &strong_gens[..nsg.saturating_sub(k_s.gens.len())] {
                            images.insert(x.clone(), x.clone());
                        }
                        let mut k_s_act = group(images.values().cloned().collect());
                        let act_degree = k_s_act.degree;
                        let mut kact_gens = Vec::new();
                        for x in &k.gens {
                            kact_gens.push(apply_images(g, act_degree, &images, x)?);
                        }
                        let mut k_act = group(kact_gens);
                        let mut composed = Vec::new();
                        for x in &phi.images {
                            composed.push(apply_images(g, act_degree, &images, x)?);
                        }
                        let mut fphi = FreeHom::new(composed, k_s_act.clone());
                        let fz = apply_images(g, act_degree, &images, &z)?;
                        verify(&mut k_s_act, &mut k_act, &mut fphi, &fz, d)?.unwrap_or_default()
                    }
                }
            };
            for r in new_rels {
                if !rels.contains(&r) {
                    rels.push(r);
                }
            }
            k = k_s;
        }
    }
    let names = (0..nsg).map(|i| format!("x_{i}")).collect();
    Ok(Presentation::new(nsg, rels, names))
}
