//! Division in the domains: exact and floor quotients, remainders,
//! gcds, lcms, extended gcds, inverses, numerators and denominators.

use super::*;

/// Fail once the work limit of the computation is reached
/// ([`bela_par::work::limited`]). Every long elimination, remainder sequence
/// and polynomial division comes through here.
#[inline(always)]
pub(crate) fn within_work() -> PResult<()> {
    if bela_par::work::stop() {
        return Err(PolyError::NotImplemented("work limit reached".into()));
    }
    Ok(())
}

/// The result of an operation that fails past the work limit only, where
/// `other` stands in for it: nothing computed after that is used.
pub(crate) fn or_stopped<T>(result: PResult<T>, other: impl FnOnce() -> T) -> T {
    match result {
        Ok(value) => value,
        Err(_) if bela_par::work::stop() => other(),
        Err(e) => panic!("domain arithmetic failed: {e:?}"),
    }
}

/// The result of a division by something nonzero.
pub(crate) fn nonzero_division<T: Default>(result: PResult<T>) -> T {
    or_stopped(result, T::default)
}

impl Dom {
    /// The result of an operation on fractions, whose common factor may take
    /// more than the work limit.
    pub(super) fn fraction(&self, result: PResult<SFrac>) -> Coef {
        or_stopped(result.map(fc), || self.one())
    }

    /// `K.exquo(a, b)`: the exact quotient.
    pub fn exquo(&self, a: &Coef, b: &Coef) -> PResult<Coef> {
        within_work()?;
        if wide::is_wide(a) || wide::is_wide(b) {
            return match self {
                Dom::Frac(_) => wide::fraction(a)
                    .div(&wide::fraction(b))
                    .map(wide::pack_fraction),
                Dom::Poly(_) => {
                    let (q, r) = wide::polynomial(a).div(&wide::polynomial(b))?;
                    if !r.is_zero() {
                        return Err(PolyError::ExactQuotientFailed);
                    }
                    Ok(wide::pack_polynomial(q))
                }
                _ => Err(PolyError::Other("mixed domain elements".into())),
            };
        }
        if let Dom::Agca(r) = self {
            return r.exquo(a, b);
        }
        match (a, b) {
            (Coef::Int(a), Coef::Int(b)) => {
                if b.is_zero() {
                    return Err(PolyError::ZeroDivision);
                }
                crate::intgcd::exact_quotient(a, b)
                    .map(Coef::Int)
                    .ok_or(PolyError::ExactQuotientFailed)
            }
            (Coef::Rat(a), Coef::Rat(b)) => {
                if b.is_zero() {
                    return Err(PolyError::ZeroDivision);
                }
                Ok(Coef::Rat(q_div(a, b)))
            }
            // An exact division proves the remainder and obtains the quotient
            // in the same sparse pass. Bareiss needs both on every update.
            (Coef::Poly(a), Coef::Poly(b)) => Ok(pc(a.exquo(b)?)),
            // `Field.exquo`: `a / b`.
            (Coef::Ex(a), Coef::Ex(b)) if self.is_exraw() => Ok(ex(self.exb().raw_div(a, b))),
            (Coef::Ex(a), Coef::Ex(b)) => Ok(ex(self.exb().div(a, b))),
            (Coef::Frac(a), Coef::Frac(b)) => Ok(fc(a.div(b)?)),
            // `Ring.exquo`: `a % b`, then `a // b`.
            (Coef::GInt(a), Coef::GInt(b)) => {
                if gs::gi_is_zero(b) {
                    return Err(PolyError::ZeroDivision);
                }
                let (q, r) = gs::gi_divmod(a, b);
                if !gs::gi_is_zero(&r) {
                    return Err(PolyError::ExactQuotientFailed);
                }
                Ok(Coef::GInt(Box::new(q)))
            }
            (Coef::GRat(a), Coef::GRat(b)) => {
                if b.0.is_zero() && b.1.is_zero() {
                    return Err(PolyError::ZeroDivision);
                }
                Ok(Coef::GRat(Box::new(gs::gr_div(a, b))))
            }
            (Coef::Real(a, _), Coef::Real(b, _)) => Ok(self.rr(fl::r_div(a, b, self.prec())?)),
            (Coef::Cplx(a, _), Coef::Cplx(b, _)) => Ok(self.cc(fl::c_div(a, b, self.prec())?)),
            // `a` times the inverse of `b`: a zero `b` raises `NotInvertible`.
            (Coef::Mod(a), Coef::Mod(b)) => {
                let f = self.ff();
                Ok(Coef::Mod(f.mul(a, &f.inv(b)?)))
            }
            (Coef::Alg(a), Coef::Alg(b)) => Ok(Coef::Alg(Arc::new(self.alg().div(a, b)?))),
            (Coef::FinExt(a), Coef::FinExt(b)) => self.fe().exquo(a, b),
            _ => Err(PolyError::Other("mixed domain elements".into())),
        }
    }

    /// `K.quo(a, b)`: `a // b` in a ring, `a / b` in a field.
    pub fn quo(&self, a: &Coef, b: &Coef) -> PResult<Coef> {
        within_work()?;
        if matches!(self, Dom::Poly(_)) && (wide::is_wide(a) || wide::is_wide(b)) {
            return Ok(wide::pack_polynomial(
                wide::polynomial(a).div(&wide::polynomial(b))?.0,
            ));
        }
        if let Dom::Agca(r) = self {
            if !matches!(**r, crate::agca::AgcaRing::Global(_)) {
                return r.exquo(a, b);
            }
        }
        match (a, b) {
            (Coef::Int(a), Coef::Int(b)) => {
                if b.is_zero() {
                    return Err(PolyError::ZeroDivision);
                }
                Ok(Coef::Int(floordiv(a, b)))
            }
            (Coef::Poly(a), Coef::Poly(b)) => Ok(pc(a.quo(b)?)),
            (Coef::GInt(a), Coef::GInt(b)) => {
                if gs::gi_is_zero(b) {
                    return Err(PolyError::ZeroDivision);
                }
                Ok(Coef::GInt(Box::new(gs::gi_divmod(a, b).0)))
            }
            _ => self.exquo(a, b),
        }
    }

    /// `K.rem(a, b)`.
    pub fn rem(&self, a: &Coef, b: &Coef) -> PResult<Coef> {
        if matches!(self, Dom::Poly(_)) && (wide::is_wide(a) || wide::is_wide(b)) {
            return Ok(wide::pack_polynomial(
                wide::polynomial(a).div(&wide::polynomial(b))?.1,
            ));
        }
        match (a, b) {
            (Coef::Int(a), Coef::Int(b)) => {
                if b.is_zero() {
                    return Err(PolyError::ZeroDivision);
                }
                Ok(Coef::Int(floormod(a, b)))
            }
            (Coef::Poly(a), Coef::Poly(b)) => Ok(pc(a.rem(b)?)),
            (Coef::GInt(a), Coef::GInt(b)) => {
                if gs::gi_is_zero(b) {
                    return Err(PolyError::ZeroDivision);
                }
                Ok(Coef::GInt(Box::new(gs::gi_divmod(a, b).1)))
            }
            // `ExtensionElement.__mod__`: exact where defined.
            (Coef::FinExt(_), Coef::FinExt(b)) => {
                self.fe().divcheck(b).map_err(|e| match e {
                    PolyError::NotInvertible => PolyError::ZeroDivision,
                    e => e,
                })?;
                Ok(self.zero())
            }
            _ => Ok(self.zero()),
        }
    }

    /// `K.div(a, b)`: `(quo, rem)`.
    pub fn div(&self, a: &Coef, b: &Coef) -> PResult<(Coef, Coef)> {
        Ok((self.quo(a, b)?, self.rem(a, b)?))
    }

    /// `K.gcd(a, b)`. In `QQ`, the gcd of the numerators over the lcm of
    /// the denominators (`Field.gcd`).
    pub fn gcd(&self, a: &Coef, b: &Coef) -> Coef {
        or_stopped(self.try_gcd(a, b), || self.one())
    }

    /// `K.gcd(a, b)`, with errors (a heuristic polynomial gcd can fail).
    pub fn try_gcd(&self, a: &Coef, b: &Coef) -> PResult<Coef> {
        if wide::is_wide(a) || wide::is_wide(b) {
            return match self {
                Dom::Poly(_) => wide::polynomial(a)
                    .gcd(&wide::polynomial(b))
                    .map(wide::pack_polynomial),
                Dom::Frac(_) => {
                    let a = wide::fraction(a);
                    let b = wide::fraction(b);
                    let p = a.numer.gcd(&b.numer)?;
                    let q = a.denom.lcm(&b.denom)?;
                    BigFrac::new(p, q).map(wide::pack_fraction)
                }
                _ => Err(PolyError::Other("mixed domain elements".into())),
            };
        }
        Ok(match (a, b) {
            (Coef::Int(a), Coef::Int(b)) => Coef::Int(igcd(a, b)),
            (Coef::Rat(a), Coef::Rat(b)) => {
                let p = igcd(a.numer(), b.numer());
                let q = ilcm(a.denom(), b.denom());
                Coef::Rat(BigRational::new(p, q))
            }
            (Coef::Poly(a), Coef::Poly(b)) => pc(a.gcd(b)?),
            // `ExpressionDomain.gcd` is one.
            (Coef::Ex(_), Coef::Ex(_)) => self.one(),
            (Coef::GInt(a), Coef::GInt(b)) => Coef::GInt(Box::new(gs::gi_gcd(a, b))),
            // `RealField.gcd` and `ComplexField.gcd` are one.
            (Coef::Real(_, _), Coef::Real(_, _))
            | (Coef::Cplx(_, _), Coef::Cplx(_, _))
            | (Coef::Mod(_), Coef::Mod(_))
            | (Coef::Alg(_), Coef::Alg(_)) => self.one(),
            // `Field.gcd` over ZZ_I.
            (Coef::GRat(a), Coef::GRat(b)) => {
                let p = gs::gi_gcd(&gs::gr_numer(a), &gs::gr_numer(b));
                let da = (gs::gr_denom(a), BigInt::zero());
                let db = (gs::gr_denom(b), BigInt::zero());
                let q = gs::gi_lcm(&da, &db);
                let r = |x: &BigInt| BigRational::from_integer(x.clone());
                Coef::GRat(Box::new(gs::gr_div(
                    &(r(&p.0), r(&p.1)),
                    &(r(&q.0), r(&q.1)),
                )))
            }
            // `Field.gcd`: through the ring.
            (Coef::Frac(a), Coef::Frac(b)) => {
                let p = a.numer.gcd(&b.numer)?;
                let q = a.denom.lcm(&b.denom)?;
                fc(SFrac::new(p, q)?)
            }
            _ => panic!("mixed domain elements"),
        })
    }

    /// `K.lcm(a, b)`, with errors (`ZZ_I.lcm(0, 0)` divides by zero).
    pub fn try_lcm(&self, a: &Coef, b: &Coef) -> PResult<Coef> {
        if wide::is_wide(a) || wide::is_wide(b) {
            return match self {
                Dom::Poly(_) => wide::polynomial(a)
                    .lcm(&wide::polynomial(b))
                    .map(wide::pack_polynomial),
                Dom::Frac(_) => {
                    let a = wide::fraction(a);
                    let b = wide::fraction(b);
                    let p = a.numer.lcm(&b.numer)?;
                    let q = a.denom.gcd(&b.denom)?;
                    BigFrac::new(p, q).map(wide::pack_fraction)
                }
                _ => Err(PolyError::Other("mixed domain elements".into())),
            };
        }
        if let (Coef::GInt(x), Coef::GInt(y)) = (a, b) {
            let g = gs::gi_gcd(x, y);
            if gs::gi_is_zero(&g) {
                return Err(PolyError::ZeroDivision);
            }
            return Ok(Coef::GInt(Box::new(gs::gi_divmod(&gs::gi_mul(x, y), &g).0)));
        }
        Ok(self.lcm(a, b))
    }

    /// `K.lcm(a, b)`.
    pub fn lcm(&self, a: &Coef, b: &Coef) -> Coef {
        if wide::is_wide(a) || wide::is_wide(b) {
            return or_stopped(self.try_lcm(a, b), || self.one());
        }
        match (a, b) {
            (Coef::Int(a), Coef::Int(b)) => Coef::Int(ilcm(a, b)),
            (Coef::Rat(a), Coef::Rat(b)) => {
                let p = ilcm(a.numer(), b.numer());
                let q = igcd(a.denom(), b.denom());
                Coef::Rat(BigRational::new(p, q))
            }
            (Coef::Poly(a), Coef::Poly(b)) => or_stopped(a.lcm(b).map(pc), || self.one()),
            (Coef::Ex(a), Coef::Ex(b)) => ex(self.exb().lcm(a, b)),
            (Coef::GInt(a), Coef::GInt(b)) => Coef::GInt(Box::new(gs::gi_lcm(a, b))),
            (Coef::Real(_, _), Coef::Real(_, _))
            | (Coef::Cplx(_, _), Coef::Cplx(_, _))
            | (Coef::Mod(_), Coef::Mod(_))
            | (Coef::Alg(_), Coef::Alg(_)) => self.mul(a, b),
            (Coef::GRat(a), Coef::GRat(b)) => {
                let p = gs::gi_lcm(&gs::gr_numer(a), &gs::gr_numer(b));
                let da = (gs::gr_denom(a), BigInt::zero());
                let db = (gs::gr_denom(b), BigInt::zero());
                let q = gs::gi_gcd(&da, &db);
                let r = |x: &BigInt| BigRational::from_integer(x.clone());
                Coef::GRat(Box::new(gs::gr_div(
                    &(r(&p.0), r(&p.1)),
                    &(r(&q.0), r(&q.1)),
                )))
            }
            (Coef::Frac(a), Coef::Frac(b)) => {
                let parts = a
                    .numer
                    .lcm(&b.numer)
                    .and_then(|p| Ok((p, a.denom.gcd(&b.denom)?)));
                self.fraction(parts.and_then(|(p, q)| SFrac::new(p, q)))
            }
            _ => panic!("mixed domain elements"),
        }
    }

    /// `K.gcdex(a, b)`: `(s, t, h)` with `s*a + t*b == h == gcd(a, b)`.
    pub fn gcdex(&self, a: &Coef, b: &Coef) -> PResult<(Coef, Coef, Coef)> {
        Ok(match (a, b) {
            (Coef::Int(a), Coef::Int(b)) => {
                let (s, t, h) = int_gcdex(a, b);
                (Coef::Int(s), Coef::Int(t), Coef::Int(h))
            }
            // `PolynomialRing.gcdex`: `a.gcdex(b)` (`dmp_gcdex`).
            (Coef::Poly(f), Coef::Poly(g)) => {
                let ring = &f.ring;
                if ring.ngens() != 1 {
                    return Err(PolyError::Other(
                        "multivariate polynomials not supported".into(),
                    ));
                }
                let leaf = |p: &SPoly| match p.to_dense() {
                    crate::densebasic::Dmp::L(c) => c,
                    _ => unreachable!("a univariate polynomial"),
                };
                let (s, t, h) = crate::euclidtools::dup_gcdex(&leaf(f), &leaf(g), &ring.dom)?;
                let back = |c: Vec<Coef>| {
                    Coef::Poly(Arc::new(SPoly::from_dense(
                        ring,
                        &crate::densebasic::Dmp::L(c),
                    )))
                };
                (back(s), back(t), back(h))
            }
            (Coef::Rat(a), Coef::Rat(_)) => {
                // Field.gcdex
                let d = self.gcd(&Coef::Rat(a.clone()), b);
                if a.is_zero() {
                    if b.is_zero() {
                        return Ok((self.zero(), self.one(), self.zero()));
                    }
                    let q = self.exquo(&d, b)?;
                    return Ok((self.zero(), q, d));
                }
                let q = self.exquo(&d, &Coef::Rat(a.clone()))?;
                (q, self.zero(), d)
            }
            (Coef::GInt(a), Coef::GInt(b)) => {
                let (s, t, h) = gs::gi_gcdex(a, b);
                (
                    Coef::GInt(Box::new(s)),
                    Coef::GInt(Box::new(t)),
                    Coef::GInt(Box::new(h)),
                )
            }
            (Coef::Ex(_), Coef::Ex(_))
            | (Coef::Frac(_), Coef::Frac(_))
            | (Coef::GRat(_), Coef::GRat(_))
            | (Coef::Real(_, _), Coef::Real(_, _))
            | (Coef::Cplx(_, _), Coef::Cplx(_, _))
            | (Coef::Mod(_), Coef::Mod(_))
            | (Coef::Alg(_), Coef::Alg(_)) => {
                // Field.gcdex
                let d = self.gcd(a, b);
                if a.is_zero() {
                    if b.is_zero() {
                        return Ok((self.zero(), self.one(), self.zero()));
                    }
                    return Ok((self.zero(), self.exquo(&d, b)?, d));
                }
                (self.exquo(&d, a)?, self.zero(), d)
            }
            _ => {
                return Err(PolyError::NotImplemented(format!(
                    "gcdex over {}",
                    self.name()
                )));
            }
        })
    }

    /// `K.invert(a, b)`: the inverse of `a` modulo `b`.
    pub fn invert(&self, a: &Coef, b: &Coef) -> PResult<Coef> {
        match self {
            _ if self.is_field() => {
                if a.is_zero() {
                    Err(PolyError::NotInvertible)
                } else {
                    self.exquo(&self.one(), a)
                }
            }
            _ => {
                let (s, _, h) = self.gcdex(a, b)?;
                if self.is_one(&h) {
                    self.rem(&s, b)
                } else {
                    Err(PolyError::NotInvertible)
                }
            }
        }
    }

    /// `K.revert(a)`: `1/a` for a unit.
    pub fn revert(&self, a: &Coef) -> PResult<Coef> {
        if let Dom::Agca(r) = self {
            return r.revert(a);
        }
        match self {
            _ if self.is_field() => {
                if a.is_zero() {
                    Err(PolyError::NotReversible)
                } else {
                    self.exquo(&self.one(), a)
                }
            }
            _ => {
                if self.is_one(a) || self.is_one(&self.neg(a)) {
                    Ok(a.clone())
                } else {
                    Err(PolyError::NotReversible)
                }
            }
        }
    }

    /// `K.numer(a)` and `K.denom(a)`.
    pub fn numer(&self, a: &Coef) -> Coef {
        match a {
            Coef::Rat(r) => Coef::Rat(BigRational::from_integer(r.numer().clone())),
            Coef::Ex(e) => ex(self.exb().numer(e)),
            Coef::Frac(f) => pc(f.numer.clone()),
            Coef::BigFrac(f) => wide::pack_polynomial(f.numer.clone()),
            Coef::GRat(g) => Coef::GInt(Box::new(gs::gr_numer(g))),
            _ => a.clone(),
        }
    }

    pub fn denom(&self, a: &Coef) -> Coef {
        match a {
            Coef::Rat(r) => Coef::Rat(BigRational::from_integer(r.denom().clone())),
            Coef::Ex(e) => ex(self.exb().denom(e)),
            Coef::Frac(f) => pc(f.denom.clone()),
            Coef::BigFrac(f) => wide::pack_polynomial(f.denom.clone()),
            Coef::GRat(g) => gi(gs::gr_denom(g), BigInt::zero()),
            _ => self.one(),
        }
    }

    /// `K.canonical_unit(a)`: -1 for negative elements, else 1 (for a
    /// polynomial, that of its leading coefficient).
    pub fn canonical_unit(&self, a: &Coef) -> Coef {
        match (self, a) {
            (Dom::Poly(r), Coef::Poly(p)) => pc(SPoly::ground(r, r.dom.canonical_unit(&p.lc()))),
            (Dom::Poly(r), Coef::BigPoly(p)) => pc(SPoly::ground(r, r.dom.canonical_unit(&p.lc()))),
            (_, Coef::GInt(g)) => Coef::GInt(Box::new(gs::gi_canonical_unit(g))),
            (_, Coef::GRat(g)) => {
                let x = |r: &BigRational| {
                    if r.is_positive() {
                        1
                    } else if r.is_negative() {
                        -1
                    } else {
                        0
                    }
                };
                let u = gs::gi_canonical_unit(&(BigInt::from(x(&g.0)), BigInt::from(x(&g.1))));
                gq(
                    BigRational::from_integer(u.0),
                    BigRational::from_integer(u.1),
                )
            }
            _ => {
                if self.is_negative(a) {
                    self.neg(&self.one())
                } else {
                    self.one()
                }
            }
        }
    }
}
