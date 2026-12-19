//! `SubModulePolyRing`: submodules of free modules over the old
//! polynomial rings, computed with standard bases of their generators
//! (`sdm_groebner` with Mora's normal form) as SymPy does ([SCA] Greuel and
//! Pfister, "A Singular Introduction to Commutative Algebra").

use std::sync::Arc;

use super::module::{Input, Module, Ops, SubKind, Vector, agca, value_error};
use super::order::Order;
use crate::distributedmodules::{
    NormalForm, Sdm, sdm_groebner, sdm_nf_buchberger_reduced, sdm_nf_mora,
};
use crate::domain::{PResult, PolyError};
use crate::orderings::MonomialOrder;

/// The normal form `reduce_element` takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nf {
    Mora,
    BuchbergerReduced,
}

impl Module {
    fn poly_order(&self) -> &Order {
        match &self.sub().expect("a submodule").kind {
            SubKind::PolyRing { order, .. } => order,
            _ => unreachable!("a SubModulePolyRing"),
        }
    }

    fn to_sdm(&self, v: &[crate::domain::Coef]) -> PResult<Sdm> {
        agca(&self.ring)?.vector_to_sdm(v, self.poly_order())
    }

    fn sdm_vector(&self, s: &Sdm, n: usize) -> PResult<Vector> {
        agca(&self.ring)?.sdm_to_vector(s, n)
    }

    /// The ground domain the distributed module elements are over.
    fn ground(&self) -> PResult<crate::domain::Dom> {
        Ok(agca(&self.ring)?.ground_dom().clone())
    }

    /// `M._groebner()`.
    fn groebner(&self) -> PResult<&Vec<Sdm>> {
        let s = self.sub().expect("a submodule");
        let SubKind::PolyRing { order, gb, .. } = &s.kind else {
            unreachable!("a SubModulePolyRing")
        };
        if let Some(g) = gb.get() {
            return Ok(g);
        }
        let gens = s
            .gens
            .iter()
            .map(|g| self.to_sdm(g))
            .collect::<PResult<Vec<_>>>()?;
        let k = self.ground()?;
        let (g, _) = sdm_groebner(&gens, NormalForm::Mora, order, &k, false)?;
        Ok(gb.get_or_init(|| g))
    }

    /// `M._groebner(extended=True)`.
    fn groebner_extended(&self) -> PResult<&(Vec<Sdm>, Vec<Sdm>)> {
        let s = self.sub().expect("a submodule");
        let SubKind::PolyRing { order, gbe, .. } = &s.kind else {
            unreachable!("a SubModulePolyRing")
        };
        if let Some(g) = gbe.get() {
            return Ok(g);
        }
        let gens = s
            .gens
            .iter()
            .map(|g| self.to_sdm(g))
            .collect::<PResult<Vec<_>>>()?;
        let k = self.ground()?;
        let r = sdm_groebner(&gens, NormalForm::Mora, order, &k, true)?;
        Ok(gbe.get_or_init(|| r))
    }

    /// `M._groebner_vec()`: the standard basis as vectors.
    pub fn groebner_vec(&self) -> PResult<Vec<Vector>> {
        self.groebner()?
            .iter()
            .map(|x| self.sdm_vector(x, self.rank))
            .collect()
    }

    /// `M._groebner_vec(extended=True)`: the standard basis and each
    /// element in terms of the generators.
    pub fn groebner_vec_extended(&self) -> PResult<(Vec<Vector>, Vec<Vector>)> {
        let (gb, gbe) = self.groebner_extended()?;
        let n = self.gens().len();
        let g = gb
            .iter()
            .map(|x| self.sdm_vector(x, self.rank))
            .collect::<PResult<_>>()?;
        let e = gbe
            .iter()
            .map(|x| self.sdm_vector(x, n))
            .collect::<PResult<_>>()?;
        Ok((g, e))
    }

    /// `SubModulePolyRing._contains(x)`.
    pub(super) fn poly_contains(&self, x: &Vector) -> PResult<bool> {
        let f = self.to_sdm(x)?;
        let k = self.ground()?;
        let (h, _) = sdm_nf_mora(&f, self.groebner()?, self.poly_order(), &k, None)?;
        Ok(h.is_empty())
    }

    /// `SubModulePolyRing.reduce_element(x, NF)`.
    pub(super) fn poly_reduce(self: &Arc<Module>, x: &Vector, nf: Option<Nf>) -> PResult<Vector> {
        let f = self.to_sdm(x)?;
        let k = self.ground()?;
        let g = self.groebner()?;
        let o = self.poly_order();
        let h = match nf.unwrap_or(Nf::Mora) {
            Nf::Mora => sdm_nf_mora(&f, g, o, &k, None)?.0,
            Nf::BuchbergerReduced => sdm_nf_buchberger_reduced(&f, g, o, &k)?,
        };
        let v = self.sdm_vector(&h, self.rank)?;
        self.container().convert(Input::Seq(v))
    }

    /// `SubModulePolyRing._syzygies()`: the generators `f_j` extended by
    /// the unit vectors `e_j` of `R**k`; a standard basis for an
    /// elimination order, and the part of it with first `r` components
    /// zero.
    pub(super) fn poly_syzygies(self: &Arc<Module>) -> PResult<Vec<Vector>> {
        let s = self.sub().expect("a submodule");
        let k = s.gens.len();
        let r = self.rank;
        let ring = &self.ring;
        let rkr = Module::free_module(ring, r + k)?;
        let mut newgens = vec![];
        for (j, f) in s.gens.iter().enumerate() {
            let mut m = vec![ring.zero(); r + k];
            m[..r].clone_from_slice(&f[..r]);
            for i in 0..k {
                m[r + i] = if j == i { ring.one() } else { ring.zero() };
            }
            newgens.push(m);
        }
        let f = Module::submodule_of(&rkr, newgens, Some((MonomialOrder::Ilex, false)))?;
        let g = f.groebner_vec()?;
        let ops = self.ops();
        let mut g0 = vec![];
        for x in g {
            if ops.is_zero_vec(&x[..r])? {
                g0.push(x[r..].to_vec());
            }
        }
        Ok(g0)
    }

    /// `SubModulePolyRing._in_terms_of_generators(e)`: from a syzygy of
    /// `e` and the generators with a unit first entry.
    pub(super) fn poly_in_terms(self: &Arc<Module>, e: &Vector) -> PResult<Vector> {
        let s = self.sub().expect("a submodule");
        let f = Module::free_module(&self.ring, self.rank)?;
        let mut gens = vec![e.clone()];
        gens.extend(s.gens.iter().cloned());
        let m = Module::submodule_of(&f, gens, None)?;
        let syz = m.syzygy_module(Some((MonomialOrder::Ilex, false)))?;
        let g = syz.groebner_vec()?;
        let ops = self.ops();
        for x in g {
            if ops.is_unit(&x[0])? {
                return x[1..]
                    .iter()
                    .map(|y| ops.div(&ops.neg(y)?, &x[0]))
                    .collect();
            }
        }
        Err(value_error("is not an element of the module"))
    }

    /// `SubModulePolyRing._intersect(other, relations=True)` ([SCA] 2.8.2).
    pub(super) fn poly_intersect(
        self: &Arc<Module>,
        other: &Arc<Module>,
    ) -> PResult<(Arc<Module>, Vec<Vector>, Vec<Vector>)> {
        let ring = &self.ring;
        let (fi, hi) = (self.gens(), other.gens());
        let r = self.rank;
        let mut gens: Vec<Vector> = vec![];
        for k in 0..r {
            let mut c = vec![ring.zero(); 2 * r];
            c[k] = ring.one();
            c[r + k] = ring.one();
            gens.push(c);
        }
        for f in fi {
            let mut d = f.clone();
            d.extend(vec![ring.zero(); r]);
            gens.push(d);
        }
        for h in hi {
            let mut e = vec![ring.zero(); r];
            e.extend(h.iter().cloned());
            gens.push(e);
        }
        let free = Module::free_module(ring, 2 * r)?;
        let syz = Module::submodule_of(&free, gens, None)?.syzygies()?;
        let ops = self.ops();
        let mut nonzero = vec![];
        for x in syz {
            if !ops.is_zero_vec(&x[..r])? {
                nonzero.push(x);
            }
        }
        let container = self.container();
        let res_gens = nonzero
            .iter()
            .map(|x| ops.vneg(&x[..r]))
            .collect::<PResult<Vec<_>>>()?;
        let res = Module::submodule_of(&container, res_gens, None)?;
        let reln1 = nonzero
            .iter()
            .map(|x| x[r..r + fi.len()].to_vec())
            .collect();
        let reln2 = nonzero.iter().map(|x| x[r + fi.len()..].to_vec()).collect();
        Ok((res, reln1, reln2))
    }

    /// `SubModulePolyRing._module_quotient(other, relations)` ([SCA]
    /// 2.8.4): the ideal of `R` (a submodule of `R**1`).
    pub(super) fn poly_module_quotient(
        self: &Arc<Module>,
        other: &Arc<Module>,
        relations: bool,
    ) -> PResult<(Arc<Module>, Vec<Vector>)> {
        let ring = self.ring.clone();
        let ogens = other.gens();
        if relations && ogens.len() != 1 {
            return Err(PolyError::NotImplemented(
                "relations of a module quotient by several generators".into(),
            ));
        }
        let ideal = |gens: Vec<Vector>| -> PResult<Arc<Module>> {
            let f1 = Module::free_module(&ring, 1)?;
            Module::submodule_of(&f1, gens, None)
        };
        if ogens.is_empty() {
            return Ok((ideal(vec![vec![ring.one()]])?, vec![]));
        }
        if ogens.len() == 1 {
            let mut g1 = ogens[0].clone();
            g1.push(ring.one());
            let mut gens = vec![g1];
            for x in self.gens() {
                let mut v = x.clone();
                v.push(ring.zero());
                gens.push(v);
            }
            let free = Module::free_module(&ring, self.rank + 1)?;
            let m = Module::submodule_of(&free, gens, Some((MonomialOrder::Ilex, false)))?;
            let ops = Ops(&ring);
            let n = self.rank;
            if !relations {
                let mut out = vec![];
                for x in m.groebner_vec()? {
                    if ops.is_zero_vec(&x[..n])? {
                        out.push(vec![x[n].clone()]);
                    }
                }
                return Ok((ideal(out)?, vec![]));
            }
            let (g, r) = m.groebner_vec_extended()?;
            let mut out = vec![];
            let mut rel = vec![];
            for (x, rx) in g.iter().zip(&r) {
                if ops.is_zero_vec(&x[..n])? {
                    out.push(vec![x[n].clone()]);
                    rel.push(ops.vneg(&rx[1..])?);
                }
            }
            return Ok((ideal(out)?, rel));
        }
        // I : <h_1, ..., h_n> = the intersection of the I : <h_i>.
        let container = self.container();
        let mut acc: Option<Arc<Module>> = None;
        for x in ogens {
            let sm = Module::submodule_of(&container, vec![x.clone()], None)?;
            let (q, _) = self.poly_module_quotient(&sm, false)?;
            acc = Some(match acc {
                None => q,
                Some(a) => a.intersect(&q)?.0,
            });
        }
        Ok((acc.expect("generators"), vec![]))
    }
}
