//! The unification of domains, their characteristics and names.

use super::*;

impl Dom {
    /// `K0.unify(K1, symbols)`: the smallest domain containing both; with
    /// `symbols`, neither domain may use them as generators.
    pub fn unify(&self, k1: &Dom, symbols: Option<&[crate::rings::Gen]>) -> PResult<Dom> {
        self.unify_with(k1, symbols, &|k0: &Dom, k1: &Dom| {
            Err(PolyError::Other(format!(
                "Cannot unify {} with {}",
                k0.name(),
                k1.name()
            )))
        })
    }

    /// `K.characteristic()`.
    pub fn characteristic(&self) -> BigInt {
        match self {
            Dom::FF(f) => f.p.clone(),
            Dom::Poly(r) | Dom::Frac(r) => r.dom.characteristic(),
            Dom::FinExt(e) => e.dom.characteristic(),
            Dom::Agca(r) => r.ground_dom().characteristic(),
            _ => BigInt::zero(),
        }
    }

    /// [`Dom::unify`], with `alg(K0, K1)` unifying two algebraic fields
    /// (or one with a Gaussian domain), which needs the host's primitive
    /// elements.
    pub fn unify_with(
        &self,
        k1: &Dom,
        symbols: Option<&[crate::rings::Gen]>,
        alg: &dyn Fn(&Dom, &Dom) -> PResult<Dom>,
    ) -> PResult<Dom> {
        if let Some(syms) = symbols {
            let clash = |k: &Dom| match k {
                Dom::Poly(r) | Dom::Frac(r) => r.symbols.iter().any(|g| syms.contains(g)),
                _ => false,
            };
            if clash(self) || clash(k1) {
                return Err(PolyError::Other(format!(
                    "Cannot unify {} with {}, given generators",
                    self.name(),
                    k1.name()
                )));
            }
        }
        if self == k1 {
            return Ok(self.clone());
        }
        let c0 = self.characteristic();
        let c1 = k1.characteristic();
        if !c0.is_zero() || !c1.is_zero() {
            if c0 != c1 {
                return Err(PolyError::Other(format!(
                    "Cannot unify {} with {}",
                    self.name(),
                    k1.name()
                )));
            }
        } else {
            match (self, k1) {
                (Dom::EXRAW(_), _) => return Ok(self.clone()),
                (_, Dom::EXRAW(_)) => return Ok(k1.clone()),
                _ => {}
            }
            if let Some(r) =
                crate::finext::unify(self, k1, &|a: &Dom, b: &Dom| a.unify_with(b, None, alg))
            {
                return r;
            }
        }
        match (self, k1) {
            (Dom::EX(_), _) => Ok(self.clone()),
            (_, Dom::EX(_)) => Ok(k1.clone()),
            (Dom::Poly(_) | Dom::Frac(_), _) | (_, Dom::Poly(_) | Dom::Frac(_)) => {
                // `unify_composite`
                let parts = |k: &Dom| match k {
                    Dom::Poly(r) | Dom::Frac(r) => (r.dom.clone(), r.symbols.clone()),
                    _ => (k.clone(), vec![]),
                };
                let ((g0, s0), (g1, s1)) = (parts(self), parts(k1));
                let mut ground = g0.unify_with(&g1, None, alg)?;
                let syms = crate::rings::unify_gens(&s0, &s1);
                let mixed = (self.is_frac() && k1.is_poly()) || (k1.is_frac() && self.is_poly());
                if mixed
                    && (!g0.is_field() || !g1.is_field())
                    && ground.is_field()
                    && ground.has_assoc_ring()
                {
                    ground = ground.get_ring();
                }
                let composite = |k: &Dom| k.is_poly() || k.is_frac();
                let use_k0 = composite(self) && (!composite(k1) || self.is_frac() || k1.is_poly());
                let ring = PolyRing::try_new(syms, ground)?;
                Ok(if (use_k0 && self.is_frac()) || (!use_k0 && k1.is_frac()) {
                    Dom::Frac(ring)
                } else {
                    Dom::Poly(ring)
                })
            }
            // Complex and real fields: the larger precision; RR with a
            // Gaussian domain is CC.
            (Dom::CC(p), Dom::CC(q)) | (Dom::CC(p), Dom::RR(q)) | (Dom::RR(q), Dom::CC(p)) => {
                Ok(Dom::CC(*p.max(q)))
            }
            (Dom::CC(_), _) => Ok(self.clone()),
            (_, Dom::CC(_)) => Ok(k1.clone()),
            (Dom::RR(p), Dom::RR(q)) => Ok(Dom::RR(*p.max(q))),
            (Dom::RR(p), Dom::ZZ_I | Dom::QQ_I) | (Dom::ZZ_I | Dom::QQ_I, Dom::RR(p)) => {
                Ok(Dom::CC(*p))
            }
            (Dom::RR(_), _) => Ok(self.clone()),
            (_, Dom::RR(_)) => Ok(k1.clone()),
            (Dom::Alg(_), Dom::Alg(_) | Dom::ZZ_I | Dom::QQ_I)
            | (Dom::ZZ_I | Dom::QQ_I, Dom::Alg(_)) => alg(self, k1),
            (Dom::Alg(_), _) => Ok(self.clone()),
            (_, Dom::Alg(_)) => Ok(k1.clone()),
            (Dom::QQ_I, _) | (_, Dom::QQ_I) => Ok(Dom::QQ_I),
            (Dom::ZZ_I, Dom::QQ) | (Dom::QQ, Dom::ZZ_I) => Ok(Dom::QQ_I),
            (Dom::ZZ_I, _) | (_, Dom::ZZ_I) => Ok(Dom::ZZ_I),
            (Dom::QQ, _) | (_, Dom::QQ) => Ok(Dom::QQ),
            _ => Ok(Dom::ZZ),
        }
    }

    /// The domain's name, as SymPy prints it (`ZZ`, `QQ`, `ZZ[x,y]`).
    pub fn name(&self) -> String {
        match self {
            Dom::ZZ => "ZZ".into(),
            Dom::QQ => "QQ".into(),
            Dom::Poly(r) => r.name(),
            Dom::EX(_) => "EX".into(),
            Dom::ZZ_I => "ZZ_I".into(),
            Dom::QQ_I => "QQ_I".into(),
            Dom::RR(_) => "RR".into(),
            Dom::CC(_) => "CC".into(),
            Dom::Frac(r) => {
                let syms: Vec<String> = r.symbols.iter().map(|g| g.0.name()).collect();
                format!("{}({})", r.dom.name(), syms.join(","))
            }
            Dom::FF(f) => format!("GF({})", f.p),
            Dom::Alg(a) => a.name.clone(),
            Dom::EXRAW(_) => "EXRAW".into(),
            Dom::FinExt(e) => e.name(),
            Dom::Agca(r) => r.name(),
        }
    }
}

#[cfg(test)]
#[path = "unify/collision_tests.rs"]
mod collision_tests;
