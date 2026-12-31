//! The ring operations of the domains' elements: sums, products,
//! powers, signs and order.

use super::*;

/// Called before an operation on an integer of so many bits: a long one takes
/// long enough to ask whether the user stopped the computation.
#[inline]
pub(crate) fn before_long(bits: u64) {
    if bits > 1 << 14 {
        bela_par::work::leave_if_stopped();
    }
}

impl Dom {
    /// Multiplication preserving errors from rational-function cancellation.
    pub fn try_mul(&self, a: &Coef, b: &Coef) -> PResult<Coef> {
        if matches!(self, Dom::Frac(_)) && (wide::is_wide(a) || wide::is_wide(b)) {
            return wide::fraction(a)
                .mul(&wide::fraction(b))
                .map(wide::pack_fraction);
        }
        if let (Coef::Frac(a), Coef::Frac(b)) = (a, b) {
            return a.mul(b).map(fc);
        }
        Ok(self.mul(a, b))
    }

    /// Addition preserving errors from rational-function cancellation.
    pub fn try_add(&self, a: &Coef, b: &Coef) -> PResult<Coef> {
        match (a, b) {
            (Coef::Frac(a), Coef::Frac(b)) => a.add(b).map(fc),
            (Coef::BigFrac(_), _) | (_, Coef::BigFrac(_)) => wide::fraction(a)
                .add(&wide::fraction(b))
                .map(wide::pack_fraction),
            _ => Ok(self.add(a, b)),
        }
    }

    /// Subtraction preserving errors from rational-function cancellation.
    pub fn try_sub(&self, a: &Coef, b: &Coef) -> PResult<Coef> {
        if matches!(self, Dom::Frac(_)) && (wide::is_wide(a) || wide::is_wide(b)) {
            return wide::fraction(a)
                .sub(&wide::fraction(b))
                .map(wide::pack_fraction);
        }
        if let (Coef::Frac(a), Coef::Frac(b)) = (a, b) {
            return a.sub(b).map(fc);
        }
        Ok(self.sub(a, b))
    }

    pub fn add(&self, a: &Coef, b: &Coef) -> Coef {
        match (a, b) {
            (Coef::Int(a), Coef::Int(b)) => Coef::Int(a + b),
            (Coef::Rat(a), Coef::Rat(b)) => Coef::Rat(q_add(a, b, false)),
            (Coef::Poly(a), Coef::Poly(b)) => pc(a.add(b)),
            (Coef::Ex(a), Coef::Ex(b)) if self.is_exraw() => ex(self.exb().raw_add(a, b)),
            (Coef::Ex(a), Coef::Ex(b)) => ex(self.exb().add(a, b)),
            (Coef::Frac(a), Coef::Frac(b)) => self.fraction(a.add(b)),
            (Coef::GInt(a), Coef::GInt(b)) => gi(&a.0 + &b.0, &a.1 + &b.1),
            (Coef::GRat(a), Coef::GRat(b)) => {
                gq(q_add(&a.0, &b.0, false), q_add(&a.1, &b.1, false))
            }
            (Coef::Real(a, _), Coef::Real(b, _)) => self.rr(fl::r_add(a, b, self.prec())),
            (Coef::Cplx(a, _), Coef::Cplx(b, _)) => self.cc(fl::c_add(a, b, self.prec())),
            (Coef::Mod(a), Coef::Mod(b)) => Coef::Mod(self.ff().add(a, b)),
            (Coef::Alg(a), Coef::Alg(b)) => Coef::Alg(Arc::new(self.alg().add(a, b))),
            (Coef::FinExt(a), Coef::FinExt(b)) => self.fe().add(a, b),
            (Coef::Quot(_), Coef::Quot(_)) => {
                self.agca_ring().add(a, b).expect("quotient arithmetic")
            }
            (Coef::BigPoly(_), _) | (_, Coef::BigPoly(_)) => {
                wide::pack_polynomial(wide::polynomial(a).add(&wide::polynomial(b)))
            }
            (Coef::BigFrac(_), _) | (_, Coef::BigFrac(_)) => super::division::or_stopped(
                wide::fraction(a)
                    .add(&wide::fraction(b))
                    .map(wide::pack_fraction),
                || self.one(),
            ),
            _ => panic!("mixed domain elements"),
        }
    }

    pub fn sub(&self, a: &Coef, b: &Coef) -> Coef {
        match (a, b) {
            (Coef::Int(a), Coef::Int(b)) => Coef::Int(a - b),
            (Coef::Rat(a), Coef::Rat(b)) => Coef::Rat(q_add(a, b, true)),
            (Coef::Poly(a), Coef::Poly(b)) => pc(a.sub(b)),
            (Coef::Ex(a), Coef::Ex(b)) if self.is_exraw() => ex(self.exb().raw_sub(a, b)),
            (Coef::Ex(a), Coef::Ex(b)) => ex(self.exb().sub(a, b)),
            (Coef::Frac(a), Coef::Frac(b)) => self.fraction(a.sub(b)),
            (Coef::GInt(a), Coef::GInt(b)) => gi(&a.0 - &b.0, &a.1 - &b.1),
            (Coef::GRat(a), Coef::GRat(b)) => gq(q_add(&a.0, &b.0, true), q_add(&a.1, &b.1, true)),
            (Coef::Real(a, _), Coef::Real(b, _)) => self.rr(fl::r_sub(a, b, self.prec())),
            (Coef::Cplx(a, _), Coef::Cplx(b, _)) => self.cc(fl::c_sub(a, b, self.prec())),
            (Coef::Mod(a), Coef::Mod(b)) => Coef::Mod(self.ff().sub(a, b)),
            (Coef::Alg(a), Coef::Alg(b)) => Coef::Alg(Arc::new(self.alg().sub(a, b))),
            (Coef::FinExt(a), Coef::FinExt(b)) => self.fe().sub(a, b),
            (Coef::Quot(_), Coef::Quot(_)) => {
                self.agca_ring().sub(a, b).expect("quotient arithmetic")
            }
            (Coef::BigPoly(_), _) | (_, Coef::BigPoly(_)) => {
                wide::pack_polynomial(wide::polynomial(a).sub(&wide::polynomial(b)))
            }
            (Coef::BigFrac(_), _) | (_, Coef::BigFrac(_)) => super::division::or_stopped(
                wide::fraction(a)
                    .sub(&wide::fraction(b))
                    .map(wide::pack_fraction),
                || self.one(),
            ),
            _ => panic!("mixed domain elements"),
        }
    }

    /// `sum(a*b for a, b in pairs)` (zero for none), accumulating
    /// polynomial products in place over an exact ground domain.
    pub fn dot<'a>(&self, pairs: impl IntoIterator<Item = (&'a Coef, &'a Coef)> + Clone) -> Coef {
        if let Dom::Poly(ring) = self
            && pairs
                .clone()
                .into_iter()
                .all(|(a, b)| !wide::is_wide(a) && !wide::is_wide(b))
        {
            let polys = pairs.clone().into_iter().map(|(a, b)| match (a, b) {
                (Coef::Poly(a), Coef::Poly(b)) => (&**a, &**b),
                _ => panic!("mixed domain elements"),
            });
            if let Some(p) = crate::rings::SPoly::dot(ring, polys) {
                return Coef::Poly(Arc::new(p));
            }
        }
        pairs
            .into_iter()
            .fold(self.zero(), |acc, (a, b)| self.add(&acc, &self.mul(a, b)))
    }

    pub fn mul(&self, a: &Coef, b: &Coef) -> Coef {
        bela_par::work::charge_with(|| match (a, b) {
            // A product of long integers takes the time of many short ones.
            (Coef::Int(a), Coef::Int(b)) => 1 + (a.bits().saturating_mul(b.bits()) >> 16) as usize,
            _ => 1,
        });
        match (a, b) {
            (Coef::Int(a), Coef::Int(b)) => {
                before_long(a.bits().max(b.bits()));
                Coef::Int(a * b)
            }
            (Coef::Rat(a), Coef::Rat(b)) => Coef::Rat(q_mul(a, b)),
            (Coef::Poly(a), Coef::Poly(b)) => pc(a.mul(b)),
            (Coef::Ex(a), Coef::Ex(b)) if self.is_exraw() => ex(self.exb().raw_mul(a, b)),
            (Coef::Ex(a), Coef::Ex(b)) => ex(self.exb().mul(a, b)),
            (Coef::Frac(a), Coef::Frac(b)) => self.fraction(a.mul(b)),
            (Coef::GInt(a), Coef::GInt(b)) => Coef::GInt(Box::new(gs::gi_mul(a, b))),
            (Coef::GRat(a), Coef::GRat(b)) => Coef::GRat(Box::new(gs::gr_mul(a, b))),
            (Coef::Real(a, _), Coef::Real(b, _)) => self.rr(fl::r_mul(a, b, self.prec())),
            (Coef::Cplx(a, _), Coef::Cplx(b, _)) => self.cc(fl::c_mul(a, b, self.prec())),
            (Coef::Mod(a), Coef::Mod(b)) => Coef::Mod(self.ff().mul(a, b)),
            (Coef::Alg(a), Coef::Alg(b)) => Coef::Alg(Arc::new(self.alg().mul(a, b))),
            (Coef::FinExt(a), Coef::FinExt(b)) => self.fe().mul(a, b),
            (Coef::Quot(_), Coef::Quot(_)) => {
                self.agca_ring().mul(a, b).expect("quotient arithmetic")
            }
            (Coef::BigPoly(_), _) | (_, Coef::BigPoly(_)) => {
                wide::pack_polynomial(wide::polynomial(a).mul(&wide::polynomial(b)))
            }
            (Coef::BigFrac(_), _) | (_, Coef::BigFrac(_)) => super::division::or_stopped(
                wide::fraction(a)
                    .mul(&wide::fraction(b))
                    .map(wide::pack_fraction),
                || self.one(),
            ),
            _ => panic!("mixed domain elements"),
        }
    }

    pub fn neg(&self, a: &Coef) -> Coef {
        match a {
            Coef::Int(a) => Coef::Int(-a),
            Coef::Rat(a) => Coef::Rat(-a),
            Coef::Poly(p) => pc(p.neg()),
            Coef::BigPoly(p) => wide::pack_polynomial(p.neg()),
            Coef::Ex(e) => ex(self.exb().neg(e)),
            Coef::Frac(f) => fc(f.neg()),
            Coef::BigFrac(f) => wide::pack_fraction(f.neg()),
            Coef::GInt(g) => gi(-&g.0, -&g.1),
            Coef::GRat(g) => gq(-&g.0, -&g.1),
            Coef::Real(x, _) => self.rr(fl::r_neg(x, self.prec())),
            Coef::Cplx(z, _) => self.cc(fl::c_neg(z, self.prec())),
            Coef::Mod(a) => Coef::Mod(self.ff().neg(a)),
            Coef::Alg(a) => Coef::Alg(Arc::new(self.alg().neg(a))),
            Coef::FinExt(a) => self.fe().neg(a),
            Coef::Quot(_) => self.agca_ring().neg(a).expect("quotient arithmetic"),
        }
    }

    pub fn abs(&self, a: &Coef) -> Coef {
        match a {
            Coef::Int(a) => Coef::Int(a.abs()),
            Coef::Rat(a) => Coef::Rat(a.abs()),
            Coef::Poly(_) | Coef::BigPoly(_) | Coef::Alg(_) => {
                if self.is_negative(a) {
                    self.neg(a)
                } else {
                    a.clone()
                }
            }
            Coef::Ex(e) => ex(self.exb().abs(e)),
            Coef::Frac(_) | Coef::BigFrac(_) => {
                if self.is_negative(a) {
                    self.neg(a)
                } else {
                    a.clone()
                }
            }
            // GaussianElement has no __abs__.
            Coef::GInt(_) | Coef::GRat(_) => panic!("abs of a Gaussian element"),
            Coef::Real(x, _) => self.rr(fl::r_abs(x, self.prec())),
            // `abs(mpc)` is the modulus, an `mpf`.
            Coef::Cplx(z, _) => Coef::Real(Box::new(fl::c_abs(z, self.prec())), self.prec()),
            Coef::Mod(_) => a.clone(),
            // `ExtensionElement` has no `__abs__`.
            Coef::FinExt(_) => panic!("abs of an extension element"),
            Coef::Quot(_) => a.clone(),
        }
    }

    /// `n * a` for a Python `int` `n`: mpmath elements round the exact
    /// product once; other domains convert `n` first.
    pub fn mul_int(&self, a: &Coef, n: &BigInt) -> Coef {
        match a {
            Coef::Real(x, _) => self.rr(fl::r_mul_int(x, n, self.prec())),
            Coef::Cplx(z, _) => self.cc(fl::c_mul_int(z, n, self.prec())),
            _ => self.mul(&self.from_int(n.clone()), a),
        }
    }

    /// `a ** n` for `n >= 0`.
    pub fn pow(&self, a: &Coef, n: usize) -> Coef {
        bela_par::work::charge_with(|| match a {
            // Mostly the last squaring, in less than quadratic time.
            Coef::Int(a) => {
                let half = (a.bits() as usize).saturating_mul(n) / 512;
                half.saturating_mul(half.isqrt())
            }
            _ => 0,
        });
        match a {
            Coef::Int(a) => {
                before_long(a.bits().saturating_mul(n as u64));
                Coef::Int(num_traits::pow(a.clone(), n))
            }
            Coef::Rat(a) => Coef::Rat(num_traits::pow(a.clone(), n)),
            Coef::Poly(p) => pc(p.pow(n)),
            Coef::BigPoly(p) => wide::pack_polynomial(p.pow(n)),
            Coef::Ex(e) if self.is_exraw() => ex(self.exb().raw_pow(e, n)),
            Coef::Ex(e) => ex(self.exb().pow(e, n)),
            Coef::Frac(f) => fc(f.pow(n)),
            Coef::BigFrac(f) => wide::pack_fraction(f.pow(n)),
            Coef::GInt(_) | Coef::GRat(_) => {
                let mut r = self.one();
                for _ in 0..n {
                    r = self.mul(&r, a);
                }
                r
            }
            Coef::Real(x, _) => self.rr(fl::r_pow(x, n, self.prec())),
            Coef::Cplx(z, _) => self.cc(fl::c_pow(z, n, self.prec())),
            Coef::Mod(a) => Coef::Mod(self.ff().pow(a, &BigInt::from(n)).expect("n >= 0")),
            Coef::Alg(a) => Coef::Alg(Arc::new(self.alg().pow(a, n))),
            Coef::FinExt(a) => self.fe().pow(a, n),
            Coef::Quot(_) => self.agca_ring().pow(a, n).expect("quotient arithmetic"),
        }
    }

    /// `K.is_negative(a)`: for a polynomial, its leading coefficient's sign.
    /// Whether `a` is less than, equal to, or greater than 0 as a number, if
    /// the domain is a real field for which that isn't the sign of the leading
    /// coefficient ([`Dom::is_negative`], which normalizes with it).
    pub fn sign_of_number(&self, a: &Coef) -> Option<std::cmp::Ordering> {
        use std::cmp::Ordering::{Equal, Greater, Less};
        let (Dom::Alg(d), Coef::Alg(v)) = (self, a) else {
            return None;
        };
        if a.is_zero() {
            return Some(Equal);
        }
        if d.generator.0.alg_is_negative(v)? {
            return Some(Less);
        }
        let opposite: Vec<_> = v.iter().map(|c| -c).collect();
        d.generator.0.alg_is_negative(&opposite)?.then_some(Greater)
    }

    pub fn is_negative(&self, a: &Coef) -> bool {
        match a {
            Coef::Int(a) => a.is_negative(),
            Coef::Rat(a) => a.is_negative(),
            Coef::Poly(p) => p.ring.dom.is_negative(&p.lc()),
            Coef::BigPoly(p) => p.ring.dom.is_negative(&p.lc()),
            Coef::Ex(e) => self.exb().is_negative(e),
            Coef::Frac(f) => f.ring.dom.is_negative(&f.numer.lc()),
            Coef::BigFrac(f) => f.ring.dom.is_negative(&f.numer.lc()),
            Coef::GInt(_) | Coef::GRat(_) | Coef::Cplx(_, _) => false,
            Coef::Real(x, _) => fl::r_sign(x) < 0,
            Coef::Mod(_) => false,
            Coef::Alg(a) => a.first().is_some_and(|c| c.is_negative()),
            // `MonogenicFiniteExtension.is_negative`
            Coef::FinExt(_) | Coef::Quot(_) => false,
        }
    }

    pub fn is_positive(&self, a: &Coef) -> bool {
        match a {
            Coef::Int(a) => a.is_positive(),
            Coef::Rat(a) => a.is_positive(),
            Coef::Poly(p) => p.ring.dom.is_positive(&p.lc()),
            Coef::BigPoly(p) => p.ring.dom.is_positive(&p.lc()),
            Coef::Ex(e) => self.exb().is_positive(e),
            Coef::Frac(f) => f.ring.dom.is_positive(&f.numer.lc()),
            Coef::BigFrac(f) => f.ring.dom.is_positive(&f.numer.lc()),
            Coef::GInt(_) | Coef::GRat(_) | Coef::Cplx(_, _) => false,
            Coef::Real(x, _) => fl::r_sign(x) > 0,
            Coef::Mod(a) => !a.is_zero(),
            Coef::Alg(a) => a.first().is_some_and(|c| c.is_positive()),
            Coef::FinExt(_) | Coef::Quot(_) => false,
        }
    }

    pub fn is_nonnegative(&self, a: &Coef) -> bool {
        match a {
            Coef::Poly(p) => p.ring.dom.is_nonnegative(&p.lc()),
            Coef::BigPoly(p) => p.ring.dom.is_nonnegative(&p.lc()),
            Coef::Ex(e) => self.exb().is_nonnegative(e),
            Coef::Frac(f) => f.ring.dom.is_nonnegative(&f.numer.lc()),
            Coef::BigFrac(f) => f.ring.dom.is_nonnegative(&f.numer.lc()),
            Coef::GInt(_) | Coef::GRat(_) | Coef::Cplx(_, _) => false,
            Coef::Real(x, _) => fl::r_sign(x) >= 0,
            Coef::Mod(_) => true,
            _ => !self.is_negative(a),
        }
    }

    pub fn is_nonpositive(&self, a: &Coef) -> bool {
        match a {
            Coef::Poly(p) => p.ring.dom.is_nonpositive(&p.lc()),
            Coef::BigPoly(p) => p.ring.dom.is_nonpositive(&p.lc()),
            Coef::Ex(e) => self.exb().is_nonpositive(e),
            Coef::Frac(f) => f.ring.dom.is_nonpositive(&f.numer.lc()),
            Coef::BigFrac(f) => f.ring.dom.is_nonpositive(&f.numer.lc()),
            Coef::GInt(_) | Coef::GRat(_) | Coef::Cplx(_, _) => false,
            Coef::Real(x, _) => fl::r_sign(x) <= 0,
            Coef::Mod(a) => a.is_zero(),
            _ => !self.is_positive(a),
        }
    }

    /// `a < b` (for polynomials, their `sort_key`s).
    pub fn lt(&self, a: &Coef, b: &Coef) -> bool {
        if wide::is_wide(a) || wide::is_wide(b) {
            return match self {
                Dom::Poly(_) => wide::polynomial(a).cmp_key(&wide::polynomial(b)).is_lt(),
                Dom::Frac(_) => wide::fraction(a).cmp_key(&wide::fraction(b)).is_lt(),
                _ => panic!("mixed domain elements"),
            };
        }
        match (a, b) {
            (Coef::Int(a), Coef::Int(b)) => a < b,
            (Coef::Rat(a), Coef::Rat(b)) => a < b,
            (Coef::Poly(a), Coef::Poly(b)) => a.cmp_key(b) == std::cmp::Ordering::Less,
            (Coef::Ex(a), Coef::Ex(b)) => self.exb().lt(a, b),
            (Coef::Frac(a), Coef::Frac(b)) => a.cmp_key(b) == std::cmp::Ordering::Less,
            // `[y, x] < [y', x']`
            (Coef::GInt(a), Coef::GInt(b)) => (&a.1, &a.0) < (&b.1, &b.0),
            (Coef::GRat(a), Coef::GRat(b)) => (&a.1, &a.0) < (&b.1, &b.0),
            (Coef::Real(a, _), Coef::Real(b, _)) => fl::r_lt(a, b),
            (Coef::Mod(a), Coef::Mod(b)) => a < b,
            (Coef::Alg(a), Coef::Alg(b)) => a < b,
            _ => panic!("mixed domain elements"),
        }
    }
}
