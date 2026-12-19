//! Module homomorphisms (`sympy.polys.agca.homomorphisms`): maps of free
//! modules, submodules and quotients given by the images of the
//! generators (`MatrixHomomorphism`), with kernels from syzygies.

use std::sync::{Arc, OnceLock};

use super::module::{Input, ModKind, Module, Sub, SubKind, Vector, type_error, value_error};
use crate::domain::{Coef, PResult};

/// `FreeModuleHomomorphism` (the domain a free module or its quotient)
/// or `SubModuleHomomorphism` (a submodule or a subquotient).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HomKind {
    Free,
    Sub,
}

#[derive(Debug)]
pub struct Hom {
    pub domain: Arc<Module>,
    pub codomain: Arc<Module>,
    /// The images of the generators, as elements of `target(codomain)`.
    pub matrix: Vec<Vector>,
    pub kind: HomKind,
    ker: OnceLock<Arc<Module>>,
    img: OnceLock<Arc<Module>>,
}

/// The module the matrix entries are converted into: the codomain, or a
/// submodule's container.
pub fn target(codomain: &Arc<Module>) -> Arc<Module> {
    match &codomain.kind {
        ModKind::Sub(s) => s.container.clone(),
        _ => codomain.clone(),
    }
}

impl Hom {
    /// Observe already-computed results when transferring a mathematical
    /// result to source-owned fields. This never computes or retains a new cache.
    pub fn cached_results(&self) -> (Option<Arc<Module>>, Option<Arc<Module>>) {
        (self.ker.get().cloned(), self.img.get().cloned())
    }

    /// `MatrixHomomorphism(domain, codomain, matrix)`, the entries given
    /// as elements of `from` (or sequences).
    pub fn new(
        domain: &Arc<Module>,
        codomain: &Arc<Module>,
        entries: Vec<Input<'_>>,
        kind: HomKind,
    ) -> PResult<Arc<Hom>> {
        if domain.ring != codomain.ring {
            return Err(value_error("Source and codomain must be over same ring"));
        }
        if entries.len() != domain.rank {
            return Err(value_error(format!(
                "Need to provide {} elements, got {}",
                domain.rank,
                entries.len()
            )));
        }
        let t = target(codomain);
        let matrix = entries
            .into_iter()
            .map(|e| t.convert(e))
            .collect::<PResult<Vec<_>>>()?;
        Ok(Arc::new(Hom {
            domain: domain.clone(),
            codomain: codomain.clone(),
            matrix,
            kind,
            ker: OnceLock::new(),
            img: OnceLock::new(),
        }))
    }

    /// A homomorphism with the same matrix (the entries elements of the
    /// old target).
    fn remake(
        &self,
        domain: &Arc<Module>,
        codomain: &Arc<Module>,
        kind: HomKind,
    ) -> PResult<Arc<Hom>> {
        let t = target(&self.codomain);
        let entries = self.matrix.iter().map(|v| Input::Elem(&t, v)).collect();
        Hom::new(domain, codomain, entries, kind)
    }

    /// `h._apply(elem)`: the combination of the matrix's entries.
    fn apply(&self, elem: &Vector) -> PResult<Vector> {
        let t = target(&self.codomain);
        let ops = self.domain.ops();
        let mut acc = t.convert(Input::Zero)?;
        for (x, e) in elem.iter().zip(&self.matrix) {
            acc = ops.vadd(&acc, &ops.vscale(e, x)?)?;
        }
        Ok(acc)
    }

    /// `h(elem)`.
    pub fn call(&self, e: Input<'_>) -> PResult<Vector> {
        let x = self.domain.convert(e)?;
        let y = self.apply(&x)?;
        let t = target(&self.codomain);
        self.codomain.convert(Input::Elem(&t, &y))
    }

    /// `h.image()`.
    pub fn image(&self) -> PResult<Arc<Module>> {
        if let Some(i) = self.img.get() {
            return Ok(i.clone());
        }
        let gens: Vec<Vector> = match self.kind {
            HomKind::Free => self.matrix.clone(),
            HomKind::Sub => self
                .domain
                .gens()
                .iter()
                .map(|g| self.call(Input::Elem(&self.domain, g)))
                .collect::<PResult<_>>()?,
        };
        let i = self.codomain.submodule(gens, None)?;
        Ok(self.img.get_or_init(|| i).clone())
    }

    /// `h.kernel()`.
    pub fn kernel(&self) -> PResult<Arc<Module>> {
        if let Some(k) = self.ker.get() {
            return Ok(k.clone());
        }
        let syz = self.image()?.syzygy_module(None)?;
        let gens: Vec<Vector> = match self.kind {
            HomKind::Free => {
                let f = syz.container();
                syz.gens()
                    .iter()
                    .map(|g| self.domain.convert(Input::Elem(&f, g)))
                    .collect::<PResult<_>>()?
            }
            HomKind::Sub => {
                let ops = self.domain.ops();
                let dgens = self.domain.gens();
                let c = self.domain.container();
                let mut out = vec![];
                for s in syz.gens() {
                    let mut acc = c.convert(Input::Zero)?;
                    for (xi, gi) in s.iter().zip(dgens) {
                        acc = ops.vadd(&acc, &ops.vscale(gi, xi)?)?;
                    }
                    out.push(acc);
                }
                out
            }
        };
        let k = self.domain.submodule(gens, None)?;
        Ok(self.ker.get_or_init(|| k).clone())
    }

    /// `h.restrict_domain(sm)`.
    pub fn restrict_domain(self: &Arc<Hom>, sm: &Arc<Module>) -> PResult<Arc<Hom>> {
        if !self.domain.is_submodule(sm)? {
            return Err(value_error("sm must be a submodule of the domain"));
        }
        if sm.equals(&self.domain)? {
            return Ok(self.clone());
        }
        self.remake(sm, &self.codomain, HomKind::Sub)
    }

    /// `h.restrict_codomain(sm)`.
    pub fn restrict_codomain(self: &Arc<Hom>, sm: &Arc<Module>) -> PResult<Arc<Hom>> {
        if !sm.is_submodule(&self.image()?)? {
            return Err(value_error("the image must contain sm"));
        }
        if sm.equals(&self.codomain)? {
            return Ok(self.clone());
        }
        self.remake(&self.domain, sm, self.kind)
    }

    /// `h.quotient_domain(sm)`.
    pub fn quotient_domain(self: &Arc<Hom>, sm: &Arc<Module>) -> PResult<Arc<Hom>> {
        if !self.kernel()?.is_submodule(sm)? {
            return Err(value_error("kernel must contain sm"));
        }
        if sm.is_zero()? {
            return Ok(self.clone());
        }
        let q = self.domain.quotient_module(sm)?;
        self.remake(&q, &self.codomain, self.kind)
    }

    /// `h.quotient_codomain(sm)`.
    pub fn quotient_codomain(self: &Arc<Hom>, sm: &Arc<Module>) -> PResult<Arc<Hom>> {
        if !self.codomain.is_submodule(sm)? {
            return Err(value_error("sm must be a submodule of codomain"));
        }
        if sm.is_zero()? {
            return Ok(self.clone());
        }
        let q = self.codomain.quotient_module(sm)?;
        let qt = target(&q);
        let t = target(&self.codomain);
        let entries = self
            .matrix
            .iter()
            .map(|v| qt.convert(Input::Elem(&t, v)))
            .collect::<PResult<Vec<_>>>()?;
        Hom::new(
            &self.domain,
            &q,
            entries.iter().map(|v| Input::Elem(&qt, v)).collect(),
            self.kind,
        )
    }

    /// `h._compose(oth)`: `oth` after `h`.
    pub fn compose(self: &Arc<Hom>, oth: &Arc<Hom>) -> PResult<Arc<Hom>> {
        let t = target(&self.codomain);
        let entries = self
            .matrix
            .iter()
            .map(|v| oth.call(Input::Elem(&t, v)))
            .collect::<PResult<Vec<_>>>()?;
        let ot = oth.codomain.clone();
        let ott = target(&ot);
        let conv = entries
            .iter()
            .map(|v| ott.convert(Input::Elem(&ot, v)))
            .collect::<PResult<Vec<_>>>()?;
        Hom::new(
            &self.domain,
            &ot,
            conv.iter().map(|v| Input::Elem(&ott, v)).collect(),
            self.kind,
        )
    }

    /// `c*h`.
    pub fn mul_scalar(self: &Arc<Hom>, c: &Coef) -> PResult<Arc<Hom>> {
        let ops = self.domain.ops();
        let t = target(&self.codomain);
        let m = self
            .matrix
            .iter()
            .map(|v| ops.vscale(v, c))
            .collect::<PResult<Vec<_>>>()?;
        Hom::new(
            &self.domain,
            &self.codomain,
            m.iter().map(|v| Input::Elem(&t, v)).collect(),
            self.kind,
        )
    }

    /// `h._check_hom(oth)`: the same domain and codomain.
    pub fn same_spaces(&self, oth: &Hom) -> PResult<bool> {
        Ok(oth.domain.equals(&self.domain)? && oth.codomain.equals(&self.codomain)?)
    }

    /// `h + oth`.
    pub fn add(self: &Arc<Hom>, oth: &Arc<Hom>) -> PResult<Arc<Hom>> {
        if !self.same_spaces(oth)? {
            return Err(type_error("unsupported operand"));
        }
        let ops = self.domain.ops();
        let t = target(&self.codomain);
        let m = self
            .matrix
            .iter()
            .zip(&oth.matrix)
            .map(|(x, y)| ops.vadd(x, y))
            .collect::<PResult<Vec<_>>>()?;
        Hom::new(
            &self.domain,
            &self.codomain,
            m.iter().map(|v| Input::Elem(&t, v)).collect(),
            self.kind,
        )
    }

    /// `h - oth`.
    pub fn sub(self: &Arc<Hom>, oth: &Arc<Hom>) -> PResult<Arc<Hom>> {
        if !self.same_spaces(oth)? {
            return Err(type_error("unsupported operand"));
        }
        let minus_one = self.domain.ops().neg(&self.domain.ring.one())?;
        self.add(&oth.mul_scalar(&minus_one)?)
    }

    /// `h.is_zero()`.
    pub fn is_zero(&self) -> PResult<bool> {
        self.image()?.is_zero()
    }

    /// `h == oth`.
    pub fn equals(self: &Arc<Hom>, oth: &Arc<Hom>) -> PResult<bool> {
        if !self.same_spaces(oth)? {
            return Ok(false);
        }
        self.sub(oth)?.is_zero()
    }

    pub fn is_injective(&self) -> PResult<bool> {
        self.kernel()?.is_zero()
    }

    pub fn is_surjective(&self) -> PResult<bool> {
        self.image()?.equals(&self.codomain)
    }

    pub fn is_isomorphism(&self) -> PResult<bool> {
        Ok(self.is_injective()? && self.is_surjective()?)
    }
}

/// `freepres(module)` of `homomorphism`: the free module, the submodule
/// and the killed module presenting `module`.
fn freepres(m: &Arc<Module>) -> PResult<(Arc<Module>, Arc<Module>, Arc<Module>)> {
    match &m.kind {
        ModKind::Free(_) => Ok((m.clone(), m.clone(), m.submodule(vec![], None)?)),
        ModKind::Quotient { base, killed } => Ok((base.clone(), base.clone(), killed.clone())),
        ModKind::Sub(s) => match &s.kind {
            SubKind::SubQuotient { base } => {
                let killed = m.killed_module().expect("a quotient").clone();
                Ok((base.container(), base.clone(), killed))
            }
            _ => Ok((s.container.clone(), m.clone(), m.submodule(vec![], None)?)),
        },
    }
}

/// `homomorphism(domain, codomain, matrix)`: the map sending the
/// generators of `domain` to the elements of `matrix` (given to the
/// codomain's presentation).
pub fn homomorphism(
    domain: &Arc<Module>,
    codomain: &Arc<Module>,
    matrix: Vec<Input<'_>>,
) -> PResult<Arc<Hom>> {
    let (sf, ss, sq) = freepres(domain)?;
    let (tf, ts, tq) = freepres(codomain)?;
    // `c(x)`: the entry's data in the codomain's free presentation.
    let entries = matrix
        .into_iter()
        .map(|x| match &codomain.kind {
            ModKind::Free(_) => codomain.convert(x),
            ModKind::Quotient { .. } => codomain.convert(x),
            ModKind::Sub(s) => s.container.convert(x),
        })
        .collect::<PResult<Vec<_>>>()?;
    let h = Hom::new(
        &sf,
        &tf,
        entries.iter().map(|v| Input::Seq(v.clone())).collect(),
        HomKind::Free,
    )?;
    h.restrict_domain(&ss)?
        .restrict_codomain(&ts)?
        .quotient_codomain(&tq)?
        .quotient_domain(&sq)
}

impl Module {
    /// `M.identity_hom()`.
    pub fn identity_hom(self: &Arc<Module>) -> PResult<Arc<Hom>> {
        match &self.kind {
            ModKind::Free(_) => {
                let b = self.basis();
                homomorphism(self, self, b.into_iter().map(Input::Seq).collect())
            }
            ModKind::Quotient { base, killed } => base
                .identity_hom()?
                .quotient_codomain(killed)?
                .quotient_domain(killed),
            ModKind::Sub(s) => s
                .container
                .identity_hom()?
                .restrict_domain(self)?
                .restrict_codomain(self),
        }
    }

    /// `M.inclusion_hom()` of a submodule.
    pub fn inclusion_hom(self: &Arc<Module>) -> PResult<Arc<Hom>> {
        let s = self.sub().ok_or_else(|| type_error("not a submodule"))?;
        s.container.identity_hom()?.restrict_domain(self)
    }

    /// `M.quotient_hom()` of a quotient module or a subquotient.
    pub fn quotient_hom(self: &Arc<Module>) -> PResult<Arc<Hom>> {
        match &self.kind {
            ModKind::Quotient { base, killed } => base.identity_hom()?.quotient_codomain(killed),
            ModKind::Sub(Sub {
                kind: SubKind::SubQuotient { base },
                ..
            }) => {
                let killed = self.killed_module().expect("a quotient");
                base.identity_hom()?.quotient_codomain(killed)
            }
            _ => Err(type_error("not a quotient module")),
        }
    }
}
