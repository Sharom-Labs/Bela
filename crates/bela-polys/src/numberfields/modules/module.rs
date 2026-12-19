//! The modules' operations: construction, representation, sums and products of submodules.

use super::super::utilities::AlgIntPowers;
use super::*;

impl Module {
    fn new(kind: Kind, n: usize) -> Arc<Module> {
        Arc::new(Module {
            kind,
            n,
            mult_tab: Mutex::new(None),
            starts_with_unity: Mutex::new(None),
            sq_maxrank_hnf: Mutex::new(None),
        })
    }

    /// `PowerBasis(T)` for `T` over `ZZ` (monic).
    pub fn power_basis(t: Vec<Z>) -> Arc<Module> {
        let n = t.len() - 1;
        Module::new(Kind::Power { t }, n)
    }

    /// `Submodule(parent, matrix, denom)`.
    pub fn submodule(
        parent: &Arc<Module>,
        matrix: DMat,
        denom: Z,
        mult_tab: Option<MultTab>,
    ) -> Arc<Module> {
        let n = matrix.cols;
        let m = Module::new(
            Kind::Sub {
                parent: parent.clone(),
                matrix,
                denom,
            },
            n,
        );
        *m.mult_tab.lock().unwrap() = mult_tab;
        m
    }

    pub fn parent(&self) -> Option<&Arc<Module>> {
        match &self.kind {
            Kind::Sub { parent, .. } => Some(parent),
            Kind::Power { .. } => None,
        }
    }

    pub fn is_power(&self) -> bool {
        matches!(self.kind, Kind::Power { .. })
    }

    pub fn matrix(&self) -> &DMat {
        match &self.kind {
            Kind::Sub { matrix, .. } => matrix,
            Kind::Power { .. } => panic!("a submodule"),
        }
    }

    pub fn denom(&self) -> &Z {
        match &self.kind {
            Kind::Sub { denom, .. } => denom,
            Kind::Power { .. } => panic!("a submodule"),
        }
    }

    pub fn t(&self) -> &Vec<Z> {
        match &self.kind {
            Kind::Power { t } => t,
            Kind::Sub { parent, .. } => parent.t(),
        }
    }

    /// `M.QQ_matrix`: the matrix divided by the denominator.
    pub fn qq_matrix(&self) -> Vec<Vec<Q>> {
        let d = self.denom();
        self.matrix()
            .a
            .iter()
            .map(|r| {
                r.iter()
                    .map(|c| match c {
                        Coef::Int(n) => Q::new(n.clone(), d.clone()),
                        _ => panic!("an integer"),
                    })
                    .collect()
            })
            .collect()
    }

    /// `self == other` for modules.
    pub fn same(a: &Arc<Module>, b: &Arc<Module>) -> bool {
        if Arc::ptr_eq(a, b) {
            return true;
        }
        match (&a.kind, &b.kind) {
            (Kind::Power { t: s }, Kind::Power { t }) => s == t,
            (Kind::Sub { parent: p, .. }, Kind::Sub { parent: q, .. }) => {
                Module::same(p, q) && a.qq_matrix() == b.qq_matrix()
            }
            _ => false,
        }
    }

    /// `M.ancestors(include_self)`, from the root.
    pub fn ancestors(m: &Arc<Module>, include_self: bool) -> Vec<Arc<Module>> {
        let mut a = match m.parent() {
            Some(p) => Module::ancestors(p, true),
            None => vec![],
        };
        if include_self {
            a.push(m.clone());
        }
        a
    }

    pub fn power_basis_ancestor(m: &Arc<Module>) -> Arc<Module> {
        match m.parent() {
            None => m.clone(),
            Some(p) => Module::power_basis_ancestor(p),
        }
    }

    pub fn nearest_common_ancestor(a: &Arc<Module>, b: &Arc<Module>) -> Option<Arc<Module>> {
        let (sa, oa) = (Module::ancestors(a, true), Module::ancestors(b, true));
        let mut nca = None;
        for (x, y) in sa.iter().zip(&oa) {
            if Module::same(x, y) {
                nca = Some(x.clone());
            } else {
                break;
            }
        }
        nca
    }

    /// The basis element `j`.
    pub fn basis_element(m: &Arc<Module>, j: usize) -> ModElt {
        let col = (0..m.n).map(|i| zi((i == j) as i64)).collect();
        ModElt::new(m, col, Z::one())
    }

    pub fn basis_elements(m: &Arc<Module>) -> Vec<ModElt> {
        (0..m.n).map(|j| Module::basis_element(m, j)).collect()
    }

    pub fn zero(m: &Arc<Module>) -> ModElt {
        Module::basis_element(m, 0).mul_rational(&Q::zero())
    }

    pub fn one(m: &Arc<Module>) -> NFResult<ModElt> {
        Module::element_from_rational(m, &Q::one())
    }

    pub fn element_from_rational(m: &Arc<Module>, a: &Q) -> NFResult<ModElt> {
        match &m.kind {
            Kind::Power { .. } => Ok(Module::basis_element(m, 0).mul_rational(a)),
            Kind::Sub { parent, .. } => {
                if Module::starts_with_unity(m)? {
                    Ok(Module::basis_element(m, 0).mul_rational(a))
                } else {
                    Module::element_from_rational(parent, a)
                }
            }
        }
    }

    pub fn starts_with_unity(m: &Arc<Module>) -> NFResult<bool> {
        if m.is_power() {
            return Ok(true);
        }
        if let Some(v) = *m.starts_with_unity.lock().unwrap() {
            return Ok(v);
        }
        let e = Module::basis_element(m, 0);
        let v = e.equiv_rational(&Q::one())?;
        *m.starts_with_unity.lock().unwrap() = Some(v);
        Ok(v)
    }

    pub fn is_sq_maxrank_hnf(m: &Arc<Module>) -> bool {
        if let Some(v) = *m.sq_maxrank_hnf.lock().unwrap() {
            return v;
        }
        let v = is_sq_maxrank_hnf(m.matrix());
        *m.sq_maxrank_hnf.lock().unwrap() = Some(v);
        v
    }

    /// `M.submodule_from_matrix(B, denom)`.
    pub fn submodule_from_matrix(m: &Arc<Module>, b: DMat, denom: Z) -> NFResult<Arc<Module>> {
        if b.dom != Dom::ZZ {
            return Err(NFError::Value("Matrix must be over ZZ.".into()));
        }
        if b.rows != m.n {
            return Err(NFError::Value(
                "Matrix row count must match base module.".into(),
            ));
        }
        Ok(Module::submodule(m, b, denom, None))
    }

    pub fn whole_submodule(m: &Arc<Module>) -> Arc<Module> {
        Module::submodule(m, DMat::eye(m.n, m.n, &Dom::ZZ), Z::one(), None)
    }

    /// `M.submodule_from_gens(gens, hnf, hnf_modulus)`.
    pub fn submodule_from_gens(
        m: &Arc<Module>,
        gens: &[ModElt],
        hnf: bool,
        modulus: Option<&Z>,
    ) -> NFResult<Arc<Module>> {
        if !gens.iter().all(|g| Module::same(&g.module, m)) {
            return Err(NFError::Value(
                "Generators must belong to this module.".into(),
            ));
        }
        if gens.is_empty() {
            return Err(NFError::Value("Need at least one generator.".into()));
        }
        let rows = gens[0].col.len();
        let d = if gens.len() == 1 {
            gens[0].denom.clone()
        } else {
            gens.iter().fold(Z::one(), |a, g| ilcm(&a, &g.denom))
        };
        let cols: Vec<Vec<Z>> = gens
            .iter()
            .map(|g| {
                let k = &d / &g.denom;
                g.col.iter().map(|c| &k * c).collect()
            })
            .collect();
        let mut b = from_columns(&cols, rows);
        if hnf {
            b = hnf_of(&b, modulus)?;
        }
        Module::submodule_from_matrix(m, b, d)
    }

    /// `M.mult_tab()`.
    pub fn mult_tab(m: &Arc<Module>) -> NFResult<MultTab> {
        if let Some(t) = m.mult_tab.lock().unwrap().clone() {
            return Ok(t);
        }
        let n = m.n;
        let tab = match &m.kind {
            Kind::Power { t } => {
                let mut pows = AlgIntPowers::new(t, None);
                (0..n)
                    .map(|u| (u..n).map(|v| pows.get(u + v)).collect())
                    .collect()
            }
            Kind::Sub { .. } => {
                let gens = Module::basis_element_pullbacks(m);
                let mut tab = vec![];
                for u in 0..n {
                    let mut row = vec![];
                    for v in u..n {
                        let p = gens[u].mul(&gens[v])?;
                        row.push(Module::represent(m, &p)?);
                    }
                    tab.push(row);
                }
                tab
            }
        };
        *m.mult_tab.lock().unwrap() = Some(tab.clone());
        Ok(tab)
    }

    pub fn basis_element_pullbacks(m: &Arc<Module>) -> Vec<ModElt> {
        Module::basis_elements(m)
            .into_iter()
            .map(|e| e.to_parent().expect("a submodule"))
            .collect()
    }

    /// `M.represent(elt)`: the coefficients of `elt` in this module's
    /// basis, over `ZZ`.
    pub fn represent(m: &Arc<Module>, elt: &ModElt) -> NFResult<Vec<Z>> {
        match &m.kind {
            Kind::Power { .. } => {
                if Module::same(&elt.module, m) && elt.denom.is_one() {
                    Ok(elt.col.clone())
                } else {
                    Err(NFError::Closure(
                        "Element not representable in ZZ[theta].".into(),
                    ))
                }
            }
            Kind::Sub { parent, .. } => {
                if Module::same(&elt.module, m) {
                    return Ok(elt.col.clone());
                }
                if Module::same(&elt.module, parent) {
                    let a = m.qq_matrix();
                    let b: Vec<Q> = elt.qq_col();
                    let x = solve_qq(&a, &b).ok_or_else(|| {
                        NFError::Closure("Element outside QQ-span of this basis.".into())
                    })?;
                    return x
                        .iter()
                        .map(|q| {
                            if q.is_integer() {
                                Ok(q.to_integer())
                            } else {
                                Err(NFError::Closure(
                                    "Element in QQ-span but not ZZ-span of this basis.".into(),
                                ))
                            }
                        })
                        .collect();
                }
                if !parent.is_power() {
                    let c = Module::represent(parent, elt)?;
                    let pe = ModElt::new(parent, c, Z::one());
                    return Module::represent(m, &pe);
                }
                Err(NFError::Closure(
                    "Element outside ancestor chain of this module.".into(),
                ))
            }
        }
    }

    /// `M.reduced()` of a submodule.
    pub fn reduced(m: &Arc<Module>) -> Arc<Module> {
        let d = m.denom();
        if d.is_one() {
            return m.clone();
        }
        let mut g = d.clone();
        for r in &m.matrix().a {
            for c in r {
                if let Coef::Int(n) = c {
                    g = g.gcd(n);
                }
            }
        }
        if g.is_one() {
            return m.clone();
        }
        let a = m
            .matrix()
            .a
            .iter()
            .map(|r| r.iter().map(|c| Coef::Int(c.as_int() / &g)).collect())
            .collect();
        let mat = DMat::new(a, m.matrix().rows, m.matrix().cols, Dom::ZZ);
        let mt = m.mult_tab.lock().unwrap().clone();
        Module::submodule(m.parent().expect("a submodule"), mat, d / &g, mt)
    }

    /// `M.discard_before(r)`.
    pub fn discard_before(m: &Arc<Module>, r: usize) -> Arc<Module> {
        let mat = m.matrix();
        let w = mat.extract(
            &(0..mat.rows).collect::<Vec<_>>(),
            &(r..mat.cols).collect::<Vec<_>>(),
        );
        let s = m.n - r;
        let mt = m.mult_tab.lock().unwrap().clone().map(|t| {
            (0..s)
                .map(|u| (u..s).map(|v| t[r + u][v - u][r..].to_vec()).collect())
                .collect()
        });
        Module::submodule(m.parent().expect("a submodule"), w, m.denom().clone(), mt)
    }

    /// `A.add(B, hnf, hnf_modulus)` of compatible submodules.
    pub fn add(
        a: &Arc<Module>,
        b: &Arc<Module>,
        hnf: bool,
        modulus: Option<&Z>,
    ) -> NFResult<Arc<Module>> {
        let (d, e) = (a.denom(), b.denom());
        let m = ilcm(d, e);
        let (x, y) = (&m / d, &m / e);
        let scale = |mat: &DMat, k: &Z| mat.mul_scalar(&Coef::Int(k.clone()), true);
        let mut bm = scale(a.matrix(), &x).hstack(&[scale(b.matrix(), &y)]);
        if hnf {
            bm = hnf_of(&bm, modulus)?;
        }
        Module::submodule_from_matrix(a.parent().expect("a submodule"), bm, m)
    }

    /// `A.mul(r)` for a rational `r`.
    pub fn mul_rational(a: &Arc<Module>, r: &Q) -> Arc<Module> {
        let (n, d) = (r.numer(), r.denom());
        if n.is_one() && d.is_one() {
            return a.clone();
        }
        let mat = a.matrix().mul_scalar(&Coef::Int(n.clone()), false);
        Module::reduced(&Module::submodule(
            a.parent().expect("a submodule"),
            mat,
            a.denom() * d,
            None,
        ))
    }

    /// `A.mul(alpha)` for an element of the parent.
    pub fn mul_element(
        a: &Arc<Module>,
        alpha: &ModElt,
        hnf: bool,
        modulus: Option<&Z>,
    ) -> NFResult<Arc<Module>> {
        let gens = Module::basis_element_pullbacks(a)
            .iter()
            .map(|e| alpha.mul(e))
            .collect::<NFResult<Vec<_>>>()?;
        Module::submodule_from_gens(a.parent().expect("a submodule"), &gens, hnf, modulus)
    }

    /// `A.mul(B)` for compatible submodules.
    pub fn mul_submodule(
        a: &Arc<Module>,
        b: &Arc<Module>,
        hnf: bool,
        modulus: Option<&Z>,
    ) -> NFResult<Arc<Module>> {
        let (al, be) = (
            Module::basis_element_pullbacks(a),
            Module::basis_element_pullbacks(b),
        );
        let mut gens = vec![];
        for x in &al {
            for y in &be {
                gens.push(x.mul(y)?);
            }
        }
        Module::submodule_from_gens(a.parent().expect("a submodule"), &gens, hnf, modulus)
    }

    /// `A.reduce_element(elt)`.
    pub fn reduce_element(a: &Arc<Module>, elt: &ModElt) -> NFResult<ModElt> {
        if !Module::same(&elt.module, a.parent().expect("a submodule")) {
            return Err(NFError::NotImplemented(String::new()));
        }
        if !Module::is_sq_maxrank_hnf(a) {
            return Err(NFError::Structure(
                "Reduction not implemented unless matrix square max-rank HNF".into(),
            ));
        }
        let bs = Module::basis_element_pullbacks(a);
        let mut x = elt.clone();
        for i in (0..a.n).rev() {
            let b = &bs[i];
            let q = (&x.col[i] * &b.denom).div_floor(&(&b.col[i] * &x.denom));
            x = x.sub(&b.mul_rational(&Q::from_integer(q)))?;
        }
        Ok(x)
    }

    /// `PowerBasis.element_from_poly(f)` for `f` over `QQ`, highest degree
    /// first.
    pub fn element_from_poly(m: &Arc<Module>, f: &[Q]) -> NFResult<ModElt> {
        let n = m.n;
        let t: Vec<Coef> = m
            .t()
            .iter()
            .map(|c| Coef::Rat(Q::from_integer(c.clone())))
            .collect();
        let mut f: Vec<Coef> = f.iter().map(|c| Coef::Rat(c.clone())).collect();
        if f.len() > n {
            f = crate::densearith::dup_rem(&f, &t, &Dom::QQ)?;
        }
        if f.is_empty() {
            return Ok(Module::zero(m));
        }
        let (d, c) = crate::densetools::dup_clear_denoms(&f, &Dom::QQ, None, true);
        let mut c: Vec<Z> = c.iter().map(|x| x.as_int().clone()).collect();
        c.reverse();
        c.resize(n, Z::zero());
        Ok(ModElt::new(m, c, d.as_int().clone()))
    }
}
