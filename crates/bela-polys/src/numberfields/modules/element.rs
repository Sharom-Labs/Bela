//! The elements' operations: arithmetic, unification and conversions.

use super::*;

impl ModElt {
    pub fn new(m: &Arc<Module>, col: Vec<Z>, denom: Z) -> ModElt {
        ModElt {
            module: m.clone(),
            col,
            denom,
        }
    }

    pub fn n(&self) -> usize {
        self.module.n
    }

    pub fn qq_col(&self) -> Vec<Q> {
        self.col
            .iter()
            .map(|c| Q::new(c.clone(), self.denom.clone()))
            .collect()
    }

    /// `elt.reduced()`.
    pub fn reduced(&self) -> ModElt {
        if self.denom.is_one() {
            return self.clone();
        }
        let g = self.col.iter().fold(self.denom.clone(), |g, c| g.gcd(c));
        if g.is_one() {
            return self.clone();
        }
        ModElt::new(
            &self.module,
            self.col.iter().map(|c| c / &g).collect(),
            &self.denom / &g,
        )
    }

    /// `elt.reduced_mod_p(p)`: the coefficients' residues (symmetric).
    pub fn reduced_mod_p(&self, p: &Z) -> ModElt {
        let half = p >> 1usize;
        let col = self
            .col
            .iter()
            .map(|c| {
                let r = c.mod_floor(p);
                if r > half { r - p } else { r }
            })
            .collect();
        ModElt::new(&self.module, col, self.denom.clone())
    }

    pub fn to_parent(&self) -> NFResult<ModElt> {
        match &self.module.kind {
            Kind::Sub {
                parent,
                matrix,
                denom,
            } => {
                let c = matrix.matmul(&to_col(&self.col))?;
                Ok(ModElt::new(parent, col_ints(&c), denom * &self.denom))
            }
            Kind::Power { .. } => Err(NFError::Value("Not an element of a Submodule.".into())),
        }
    }

    pub fn to_ancestor(&self, anc: &Arc<Module>) -> NFResult<ModElt> {
        if Module::same(anc, &self.module) {
            return Ok(self.clone());
        }
        self.to_parent()?.to_ancestor(anc)
    }

    pub fn over_power_basis(&self) -> NFResult<ModElt> {
        let mut e = self.clone();
        while !e.module.is_power() {
            e = e.to_parent()?;
        }
        Ok(e)
    }

    pub fn is_compat(&self, o: &ModElt) -> bool {
        Module::same(&self.module, &o.module)
    }

    pub fn unify(&self, o: &ModElt) -> NFResult<(ModElt, ModElt)> {
        if self.is_compat(o) {
            return Ok((self.clone(), o.clone()));
        }
        match Module::nearest_common_ancestor(&self.module, &o.module) {
            Some(nca) => Ok((self.to_ancestor(&nca)?, o.to_ancestor(&nca)?)),
            None => Err(NFError::Unification(String::new())),
        }
    }

    /// `self == other` (compatible elements with equal values).
    pub fn eq_elt(&self, o: &ModElt) -> bool {
        self.is_compat(o) && self.qq_col() == o.qq_col()
    }

    /// `self.equiv(other)` for another element.
    pub fn equiv(&self, o: &ModElt) -> NFResult<bool> {
        if self.eq_elt(o) {
            return Ok(true);
        }
        let (a, b) = self.unify(o)?;
        Ok(a.eq_elt(&b))
    }

    /// `self.equiv(r)` for a rational.
    pub fn equiv_rational(&self, r: &Q) -> NFResult<bool> {
        if self.module.is_power() {
            let one = Module::basis_element(&self.module, 0).mul_rational(r);
            return Ok(self.eq_elt(&one));
        }
        self.over_power_basis()?.equiv_rational(r)
    }

    pub fn add(&self, o: &ModElt) -> NFResult<ModElt> {
        if self.is_compat(o) {
            let m = ilcm(&self.denom, &o.denom);
            let (u, v) = (&m / &self.denom, &m / &o.denom);
            let col = self
                .col
                .iter()
                .zip(&o.col)
                .map(|(a, b)| &u * a + &v * b)
                .collect();
            return Ok(ModElt::new(&self.module, col, m).reduced());
        }
        let (a, b) = self.unify(o)?;
        a.add(&b)
    }

    pub fn add_rational(&self, r: &Q) -> NFResult<ModElt> {
        self.add(&Module::element_from_rational(&self.module, r)?)
    }

    pub fn neg(&self) -> ModElt {
        self.mul_rational(&Q::from_integer(zi(-1)))
    }

    pub fn sub(&self, o: &ModElt) -> NFResult<ModElt> {
        self.add(&o.neg())
    }

    pub fn mul(&self, o: &ModElt) -> NFResult<ModElt> {
        if self.is_compat(o) {
            let tab = Module::mult_tab(&self.module)?;
            let n = self.n();
            let (a, b) = (&self.col, &o.col);
            let mut c = vec![Z::zero(); n];
            for u in 0..n {
                for v in u..n {
                    let mut x = &a[u] * &b[v];
                    if v > u {
                        x += &a[v] * &b[u];
                    }
                    if !x.is_zero() {
                        let r = &tab[u][v - u];
                        for k in 0..n {
                            c[k] += &x * &r[k];
                        }
                    }
                }
            }
            return Ok(ModElt::new(&self.module, c, &self.denom * &o.denom));
        }
        let (a, b) = self.unify(o)?;
        a.mul(&b)
    }

    pub fn mul_rational(&self, r: &Q) -> ModElt {
        let (a, b) = (r.numer(), r.denom());
        if a.is_one() && b.is_one() {
            return self.clone();
        }
        ModElt::new(
            &self.module,
            self.col.iter().map(|c| c * a).collect(),
            &self.denom * b,
        )
        .reduced()
    }

    /// `self ** e` for `e >= 0` (IntegerPowerable).
    pub fn pow(&self, e: u64) -> NFResult<ModElt> {
        match e {
            0 => Module::one(&self.module),
            1 => Ok(self.clone()),
            _ => {
                let mut r: Option<ModElt> = None;
                let mut p = self.clone();
                let mut e = e;
                while e > 0 {
                    if e & 1 == 1 {
                        r = Some(match r {
                            None => p.clone(),
                            Some(x) => x.mul(&p)?,
                        });
                    }
                    e >>= 1;
                    if e > 0 {
                        p = p.mul(&p)?;
                    }
                }
                Ok(r.expect("e >= 2"))
            }
        }
    }

    /// The numerator polynomial of a power basis element, over `ZZ`,
    /// highest degree first (`elt.numerator()`).
    pub fn numerator(&self) -> Vec<Z> {
        let mut c = self.col.clone();
        c.reverse();
        while c.first().is_some_and(Z::is_zero) {
            c.remove(0);
        }
        c
    }

    /// `elt.poly()` over `QQ`.
    pub fn poly(&self) -> Vec<Q> {
        self.numerator()
            .into_iter()
            .map(|c| Q::new(c, self.denom.clone()))
            .collect()
    }

    /// `elt.norm(T)` for the defining polynomial `T` (over `ZZ`).
    pub fn norm(&self, t: &[Z]) -> NFResult<Q> {
        let tz: Vec<Coef> = t.iter().map(|c| Coef::Int(c.clone())).collect();
        let a: Vec<Coef> = self.numerator().into_iter().map(Coef::Int).collect();
        let r = crate::euclidtools::dup_resultant(&tz, &a, &Dom::ZZ)?;
        let d = num_traits::pow(self.denom.clone(), self.n());
        // `T.resultant(A) // self.denom ** n` on integers.
        Ok(Q::from_integer(r.as_int().div_floor(&d)))
    }

    /// `elt.inverse()` of a power basis element.
    pub fn inverse(&self) -> NFResult<ModElt> {
        let t: Vec<Coef> = self
            .module
            .t()
            .iter()
            .map(|c| Coef::Rat(Q::from_integer(c.clone())))
            .collect();
        let f: Vec<Coef> = self.poly().into_iter().map(Coef::Rat).collect();
        let inv = crate::euclidtools::dup_invert(&f, &t, &Dom::QQ)?;
        let inv: Vec<Q> = inv
            .into_iter()
            .map(|c| match c {
                Coef::Rat(q) => q,
                _ => unreachable!(),
            })
            .collect();
        Module::element_from_poly(&self.module, &inv)
    }

    /// `elt.is_rational`: only the constant coefficient may be nonzero.
    pub fn is_rational(&self) -> bool {
        self.col.iter().skip(1).all(Z::is_zero)
    }
}
