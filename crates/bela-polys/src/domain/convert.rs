//! Conversions between domains (`K1.convert_from(a, K0)`), the
//! associated ring and field, and exact square roots.

use super::*;

impl Dom {
    /// `K.get_ring()`.
    pub fn get_ring(&self) -> Dom {
        match self {
            Dom::QQ => Dom::ZZ,
            Dom::QQ_I => Dom::ZZ_I,
            Dom::Frac(r) => Dom::Poly(r.clone()),
            Dom::CC(_) => panic!("there is no ring associated with CC"),
            Dom::Agca(r) => r.get_ring().unwrap_or_else(|_| self.clone()),
            _ => self.clone(),
        }
    }

    /// `K.get_field()`.
    pub fn get_field(&self) -> Dom {
        match self {
            Dom::ZZ | Dom::QQ => Dom::QQ,
            Dom::ZZ_I | Dom::QQ_I => Dom::QQ_I,
            Dom::RR(_) | Dom::CC(_) => self.clone(),
            Dom::EX(_) | Dom::EXRAW(_) | Dom::Frac(_) | Dom::FF(_) | Dom::Alg(_) => self.clone(),
            Dom::Poly(r) => Dom::Frac(r.clone()),
            Dom::FinExt(_) => self.clone(),
            Dom::Agca(r) => r.get_field().unwrap_or_else(|_| self.clone()),
        }
    }

    /// `K1.convert(a, K0)`: `a` from `K0` into `self`.
    pub fn convert_from(&self, a: &Coef, k0: &Dom) -> PResult<Coef> {
        if let Dom::Agca(r) = self {
            return r.convert_from(a, k0);
        }
        if let Dom::Agca(r0) = k0 {
            return crate::agca::convert_out(self, a, r0);
        }
        if let Dom::FinExt(e) = self {
            return crate::finext::convert_into(e, a, k0);
        }
        if let (Dom::FinExt(e0), Coef::FinExt(rep)) = (k0, a) {
            // `from_MonogenicFiniteExtension`: `K1.convert_from(a.rep, K0.ring)`.
            let (ring, p) = crate::finext::rep_poly(e0, rep);
            return self.convert_from(&p, &Dom::Poly(ring));
        }
        match (self, k0, a) {
            (&Dom::ZZ, &Dom::ZZ, _) | (&Dom::QQ, &Dom::QQ, _) => Ok(a.clone()),
            (&Dom::ZZ_I, &Dom::ZZ_I, _) | (&Dom::QQ_I, &Dom::QQ_I, _) => Ok(a.clone()),
            (&Dom::ZZ_I, _, Coef::Int(n)) => Ok(gi(n.clone(), BigInt::zero())),
            (&Dom::QQ_I, _, Coef::Int(n)) => Ok(gq(
                BigRational::from_integer(n.clone()),
                BigRational::zero(),
            )),
            (&Dom::QQ_I, _, Coef::Rat(q)) => Ok(gq(q.clone(), BigRational::zero())),
            (&Dom::QQ_I, _, Coef::GInt(g)) => Ok(gq(
                BigRational::from_integer(g.0.clone()),
                BigRational::from_integer(g.1.clone()),
            )),
            (&Dom::ZZ_I, _, Coef::GRat(g)) => {
                if g.0.is_integer() && g.1.is_integer() {
                    Ok(gi(g.0.to_integer(), g.1.to_integer()))
                } else {
                    Err(PolyError::Other(
                        "can't convert a Gaussian rational to ZZ_I".into(),
                    ))
                }
            }
            (&Dom::ZZ_I, _, Coef::Rat(q)) if q.is_integer() => {
                Ok(gi(q.to_integer(), BigInt::zero()))
            }
            // RealField.from_ZZ / from_QQ / from_RealField / from_ComplexField.
            (Dom::RR(p), _, Coef::Int(n)) => Ok(self.rr(fl::r_int(n, *p))),
            (Dom::RR(p), _, Coef::Rat(q)) => Ok(self.rr(fl::r_rat(q, *p))),
            (Dom::RR(p), _, Coef::Real(x, _)) => Ok(self.rr(fl::r_pos(x, *p))),
            (Dom::RR(p), _, Coef::Cplx(z, _)) if fl::r_is_zero(&z.1) => {
                Ok(self.rr(fl::r_pos(&z.0, *p)))
            }
            (Dom::CC(p), _, Coef::Int(n)) => Ok(self.cc((fl::r_int(n, *p), Mpf::zero()))),
            (Dom::CC(p), _, Coef::Rat(q)) => Ok(self.cc(fl::c_rat(q, *p))),
            (Dom::CC(p), _, Coef::GInt(g)) => {
                Ok(self.cc((fl::r_int(&g.0, *p), fl::r_int(&g.1, *p))))
            }
            (Dom::CC(p), _, Coef::GRat(g)) => Ok(self.cc(fl::c_gauss_rat(&g.0, &g.1, *p))),
            (Dom::CC(p), _, Coef::Real(x, _)) => Ok(self.cc(fl::c_new(x, &Mpf::zero(), *p))),
            (Dom::CC(p), _, Coef::Cplx(z, _)) => Ok(self.cc(fl::c_new(&z.0, &z.1, *p))),
            // QQ.from_RealField: `to_rational(a)`; ZZ when the denominator is 1.
            (Dom::QQ, Dom::RR(p0), Coef::Real(x, _)) => {
                let (n, d) = fl::to_rational(x, &fl::max_denom(*p0), true)?;
                Ok(Coef::Rat(BigRational::new(n, d)))
            }
            (Dom::ZZ, Dom::RR(p0), Coef::Real(x, _)) => {
                let (n, d) = fl::to_rational(x, &fl::max_denom(*p0), true)?;
                if d.is_one() {
                    Ok(Coef::Int(n))
                } else {
                    Err(PolyError::Other(format!(
                        "can't convert {n}/{d} of type RR to ZZ"
                    )))
                }
            }
            // QQ_I.from_ComplexField: each part through QQ.
            // (`QQ.convert` of a bare mpf goes through `RealField()`, 53 bits.)
            (Dom::QQ_I, Dom::CC(_), Coef::Cplx(z, _)) => {
                let m = fl::max_denom(53);
                let (a, b) = fl::to_rational(&fl::r_pos(&z.0, 53), &m, true)?;
                let (c, d) = fl::to_rational(&fl::r_pos(&z.1, 53), &m, true)?;
                Ok(gq(BigRational::new(a, b), BigRational::new(c, d)))
            }
            (Dom::EX(_), Dom::EX(_), _)
            | (Dom::EXRAW(_), Dom::EXRAW(_), _)
            | (Dom::EX(_), Dom::EXRAW(_), _)
            | (Dom::EXRAW(_), Dom::EX(_), _) => Ok(a.clone()),
            // `EXRAW.from_*`: `K0.to_sympy(a)`.
            (Dom::EXRAW(d), _, a) => Ok(ex(d.0.coef_elem(a, k0))),
            // `EX.from_ZZ` etc.: `K1(K0.to_sympy(a))`.
            (Dom::EX(d), _, Coef::Int(n)) => Ok(ex(d.0.int_elem(n))),
            (Dom::EX(d), _, Coef::Rat(r)) => Ok(ex(d.0.rat_elem(r))),
            (Dom::EX(d), _, Coef::Poly(p)) => Ok(ex(d.0.poly_elem(p))),
            (Dom::EX(d), _, Coef::Frac(f)) => {
                let n = d.0.poly_elem(&f.numer);
                let m = d.0.poly_elem(&f.denom);
                Ok(ex(d.0.div(&n, &m)))
            }
            // `EX.from_*`: the element as a SymPy expression (no `from_FF`).
            (Dom::EX(_), Dom::FF(_), _) => Err(PolyError::Other(format!(
                "can't convert an element of {} to EX",
                k0.name()
            ))),
            (Dom::EX(d), _, a) => Ok(ex(d.0.coef_elem(a, k0))),
            (_, Dom::EX(d) | Dom::EXRAW(d), Coef::Ex(e)) if !self.is_poly() => {
                d.0.to_ground(e, self)
            }
            // `FiniteField.from_ZZ`, `from_QQ` (integral values) and `from_FF`.
            (Dom::FF(f), Dom::FF(_), Coef::Mod(n)) => Ok(Coef::Mod(f.reduce(n))),
            (Dom::FF(f), _, Coef::Int(n)) => Ok(Coef::Mod(f.reduce(n))),
            (Dom::FF(f), _, Coef::Rat(r)) if r.denom().is_one() => {
                Ok(Coef::Mod(f.reduce(r.numer())))
            }
            // `ZZ.from_FF`: `K0.to_int(a)` (`QQ` and `EX` have no `from_FF`).
            (Dom::ZZ, Dom::FF(g), Coef::Mod(n)) => Ok(Coef::Int(g.to_int(n))),
            // `FiniteField.from_RealField`: an integral value.
            (Dom::FF(f), Dom::RR(p0), Coef::Real(x, _)) => {
                let (n, d) = fl::to_rational(x, &fl::max_denom(*p0), true)?;
                if d.is_one() {
                    Ok(Coef::Mod(f.reduce(&n)))
                } else {
                    Err(PolyError::Other(format!(
                        "can't convert {n}/{d} of type RR to GF"
                    )))
                }
            }
            // `AlgebraicField.from_ZZ`, `from_QQ`, and the field itself.
            (Dom::Alg(f), Dom::Alg(g), Coef::Alg(_)) if f == g => Ok(a.clone()),
            (Dom::Alg(_), _, Coef::Int(n)) => Ok(Coef::Alg(Arc::new(AlgDom::from_rat(
                BigRational::from_integer(n.clone()),
            )))),
            (Dom::Alg(_), _, Coef::Rat(r)) => Ok(Coef::Alg(Arc::new(AlgDom::from_rat(r.clone())))),
            // `ZZ.from_AlgebraicField` and `QQ.from_AlgebraicField`: a ground element.
            (Dom::ZZ | Dom::QQ, Dom::Alg(_), Coef::Alg(v)) if v.len() <= 1 => {
                let r = v.first().cloned().unwrap_or_else(BigRational::zero);
                self.convert_from(&Coef::Rat(r), &Dom::QQ)
            }
            // `PolynomialRing.from_AlgebraicField`: a constant of the ground
            // domain.
            (Dom::Poly(r1), Dom::Alg(_), Coef::Alg(_)) => {
                let c = r1.dom.convert_from(a, k0)?;
                Ok(pc(SPoly::ground(r1, c)))
            }
            (Dom::Frac(r1), Dom::Alg(_), Coef::Alg(_)) => {
                let c = r1.dom.convert_from(a, k0)?;
                Ok(fc(SFrac::ground(r1, c)?))
            }
            (_, Dom::FF(_), Coef::Mod(_))
            | (_, Dom::Alg(_), Coef::Alg(_))
            | (Dom::FF(_) | Dom::Alg(_), _, _) => Err(PolyError::Other(format!(
                "can't convert an element of {} to {}",
                k0.name(),
                self.name()
            ))),
            (&Dom::QQ, &Dom::ZZ, Coef::Int(n)) => {
                Ok(Coef::Rat(BigRational::from_integer(n.clone())))
            }
            (&Dom::ZZ, &Dom::QQ, Coef::Rat(r)) => {
                if r.denom().is_one() {
                    Ok(Coef::Int(r.numer().clone()))
                } else {
                    Err(PolyError::Other(format!(
                        "can't convert {r} of type QQ to ZZ"
                    )))
                }
            }
            (Dom::Poly(r1), Dom::Poly(_), Coef::BigPoly(p)) => {
                p.set_ring(r1).map(wide::pack_polynomial)
            }
            (Dom::Frac(r1), Dom::Poly(r0), Coef::BigPoly(p)) => {
                if p.is_ground() {
                    return self.convert_from(&p.constant(), &r0.dom);
                }
                match p.set_ring(r1) {
                    Ok(q) => BigFrac::from_poly(q).map(wide::pack_fraction),
                    Err(e) => match &r1.dom {
                        Dom::Poly(rr) | Dom::Frac(rr) if rr == r0 => {
                            let c = r1.dom.convert_from(a, k0)?;
                            Ok(fc(SFrac::ground(r1, c)?))
                        }
                        _ => Err(e),
                    },
                }
            }
            (Dom::Frac(r1), Dom::Frac(r0), Coef::BigFrac(f)) => match f.set_ring(r1) {
                Ok(g) => Ok(wide::pack_fraction(g)),
                Err(e) => match &r1.dom {
                    Dom::Frac(rr) if rr == r0 => {
                        let c = r1.dom.convert_from(a, k0)?;
                        Ok(fc(SFrac::ground(r1, c)?))
                    }
                    Dom::Poly(rr) if rr == r0 => match r1.dom.convert_from(a, k0) {
                        Ok(c) => Ok(fc(SFrac::ground(r1, c)?)),
                        Err(_) => Ok(fc(SFrac::raw(
                            SPoly::ground(r1, wide::pack_polynomial(f.numer.clone())),
                            SPoly::ground(r1, wide::pack_polynomial(f.denom.clone())),
                        ))),
                    },
                    _ => Err(e),
                },
            },
            (Dom::Poly(r1), Dom::Frac(_), Coef::BigFrac(f)) => {
                let (q, r) = f.numer.div(&f.denom)?;
                if !r.is_zero() {
                    return Err(PolyError::Other(
                        "can't convert a rational function to a polynomial".into(),
                    ));
                }
                q.set_ring(r1).map(wide::pack_polynomial)
            }
            (Dom::Poly(r1), Dom::Poly(_), Coef::Poly(p)) => Ok(pc(p.set_ring(r1)?)),
            // `FractionField.from_PolynomialRing` and `from_FractionField`.
            (Dom::Frac(r1), Dom::Poly(r0), Coef::Poly(p)) => {
                if p.is_ground() {
                    return self.convert_from(&p.constant(), &r0.dom);
                }
                match p.set_ring(r1) {
                    Ok(q) => Ok(fc(SFrac::from_poly(q)?)),
                    // `K1.new(a)` (`field_new`): ZZ(x) from QQ[x], the
                    // denominators cleared into the fraction's.
                    Err(_) => {
                        let (den, num) = p.clear_denoms();
                        let den = r1.dom.convert_from(&den, &r0.dom.get_ring())?;
                        // A polynomial of the ground ring (or of the ring
                        // of the ground field) is a constant.
                        let num = match &r1.dom {
                            Dom::Poly(rr) | Dom::Frac(rr) if *rr == num.ring => {
                                let c = r1.dom.convert_from(&pc(num), &Dom::Poly(rr.clone()))?;
                                SPoly::ground(r1, c)
                            }
                            _ => num.set_ring(r1)?,
                        };
                        Ok(fc(SFrac::raw(num, SPoly::ground(r1, den))))
                    }
                }
            }
            (Dom::Frac(r1), Dom::Frac(r0), Coef::Frac(f)) => match f.set_ring(r1) {
                Ok(g) => Ok(fc(g)),
                // `field_new`: an element of the ground field (or of the
                // field of the ground ring) is a constant.
                Err(e) => match &r1.dom {
                    Dom::Frac(rr) if rr == r0 => {
                        let c = r1.dom.convert_from(a, k0)?;
                        Ok(fc(SFrac::ground(r1, c)?))
                    }
                    // `ground_new`: the ground ring's numerator over its
                    // denominator when the element isn't in the ring.
                    Dom::Poly(rr) if rr == r0 => match r1.dom.convert_from(a, k0) {
                        Ok(c) => Ok(fc(SFrac::ground(r1, c)?)),
                        Err(_) => Ok(fc(SFrac::raw(
                            SPoly::ground(r1, pc(f.numer.clone())),
                            SPoly::ground(r1, pc(f.denom.clone())),
                        ))),
                    },
                    _ => Err(e),
                },
            },
            // `FractionField.from_QQ`: over ZZ, numer/denom.
            (Dom::Frac(r1), _, Coef::Rat(q)) if r1.dom == Dom::ZZ => {
                let n = SPoly::ground(r1, Coef::Int(q.numer().clone()));
                let d = SPoly::ground(r1, Coef::Int(q.denom().clone()));
                Ok(fc(SFrac::new(n, d)?))
            }
            // The same over ZZ_I, with an integer denominator.
            (Dom::Frac(r1), _, Coef::Rat(_) | Coef::GRat(_)) if r1.dom == Dom::ZZ_I => {
                let zero = BigRational::zero();
                let (re, im) = match a {
                    Coef::GRat(g) => (&g.0, &g.1),
                    Coef::Rat(q) => (q, &zero),
                    _ => unreachable!("matched above"),
                };
                let d = re.denom().lcm(im.denom());
                let part = |q: &BigRational| q.numer() * (&d / q.denom());
                let n = SPoly::ground(r1, gi(part(re), part(im)));
                let d = SPoly::ground(r1, gi(d, BigInt::zero()));
                Ok(fc(SFrac::new(n, d)?))
            }
            (Dom::Frac(r1), _, _) => {
                let c = r1.dom.convert_from(a, k0)?;
                Ok(fc(SFrac::ground(r1, c)?))
            }
            // A ring element from the field: an exact quotient.
            (Dom::Poly(r1), Dom::Frac(_), Coef::Frac(f)) => {
                let (q, r) = f.numer.div(&f.denom)?;
                if !r.is_zero() {
                    return Err(PolyError::Other(
                        "can't convert a rational function to a polynomial".into(),
                    ));
                }
                Ok(pc(q.set_ring(r1)?))
            }
            // `PolynomialRing.from_ZZ` etc.: a constant of the ground domain.
            (Dom::Poly(r1), _, _) => {
                let c = r1.dom.convert_from(a, k0)?;
                Ok(pc(SPoly::ground(r1, c)))
            }
            // A constant polynomial into its ground domain.
            (_, Dom::Poly(r0), Coef::BigPoly(p)) => {
                if p.is_ground() {
                    self.convert_from(&p.constant(), &r0.dom)
                } else {
                    Err(PolyError::Other(format!(
                        "can't convert a polynomial to {}",
                        self.name()
                    )))
                }
            }
            (_, Dom::Poly(r0), Coef::Poly(p)) => {
                if p.is_ground() {
                    self.convert_from(&p.constant(), &r0.dom)
                } else {
                    Err(PolyError::Other(format!(
                        "can't convert a polynomial to {}",
                        self.name()
                    )))
                }
            }
            // `ZZ.from_GaussianIntegerRing`, `QQ.from_GaussianRationalField`:
            // a real element.
            (&Dom::ZZ, &Dom::ZZ_I, Coef::GInt(g)) if g.1.is_zero() => Ok(Coef::Int(g.0.clone())),
            (&Dom::QQ, &Dom::QQ_I, Coef::GRat(g)) if g.1.is_zero() => Ok(Coef::Rat(g.0.clone())),
            // The other numeric conversions SymPy refuses (`from_*` giving
            // `None`): a Gaussian or complex value with an imaginary part,
            // floats into exact domains, fractions into `ZZ_I`.
            (_, _, Coef::Int(_) | Coef::Rat(_) | Coef::GInt(_) | Coef::GRat(_))
            | (_, _, Coef::Real(..) | Coef::Cplx(..)) => Err(PolyError::Other(format!(
                "can't convert an element of {} to {}",
                k0.name(),
                self.name()
            ))),
            _ => Err(PolyError::Other(format!(
                "CoercionFailed: can't convert {a} from {} to {}",
                k0.name(),
                self.name()
            ))),
        }
    }

    /// `K.exsqrt(a)`: the exact square root, if there is one.
    pub fn exsqrt(&self, a: &Coef) -> Option<Coef> {
        fn isqrt_exact(n: &BigInt) -> Option<BigInt> {
            if n.is_negative() {
                return None;
            }
            let r = n.sqrt();
            (&r * &r == *n).then_some(r)
        }
        match a {
            Coef::Int(n) => isqrt_exact(n).map(Coef::Int),
            Coef::Rat(r) => {
                let p = isqrt_exact(r.numer())?;
                let q = isqrt_exact(r.denom())?;
                Some(Coef::Rat(BigRational::new(p, q)))
            }
            _ => None,
        }
    }
}

#[cfg(test)]
#[path = "convert/tests.rs"]
mod tests;
