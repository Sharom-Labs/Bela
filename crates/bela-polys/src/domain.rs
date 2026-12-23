//! Ground domains: SymPy's `ZZ` (`IntegerRing`) and `QQ` (`RationalField`),
//! from `sympy/polys/domains/`.
//!
//! The domain is a runtime value, as SymPy's `K` argument is, and the
//! elements are [`Coef`]s. Integer division and remainders follow Python
//! (`//` and `%` round towards negative infinity).

use std::fmt;
use std::sync::Arc;

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_rational::BigRational;
use num_traits::{One, Signed, Zero};

use crate::anp::{AlgDom, Anp};
use crate::ex::{ExBackend, ExDomain, ExElem};
use crate::ff::FFDom;
use crate::fields::{BigFrac, SFrac};
use crate::floats as fl;
use crate::gauss::{self as gs, GInt, GRat};
use crate::intgcd::{gcd as igcd, lcm as ilcm};
use crate::rings::big::BigPoly;
use crate::rings::{PolyRing, SPoly};
use bela_mp::mpc::Mpc;
use bela_mp::mpf::Mpf;

/// An element of a ground domain.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Coef {
    /// An element of `ZZ`.
    Int(BigInt),
    /// An element of `QQ`.
    Rat(BigRational),
    /// An element of a polynomial ring `K[x, ...]`.
    Poly(Arc<SPoly>),
    /// A polynomial-ring element with arbitrary-size monomial exponents.
    BigPoly(Arc<BigPoly>),
    /// An element of `EX`.
    Ex(ExElem),
    /// An element of a fraction field `K(x, ...)`.
    Frac(Arc<SFrac>),
    /// A fraction-field element with arbitrary-size monomial exponents.
    BigFrac(Arc<BigFrac>),
    /// A Gaussian integer `x + y*I` (`ZZ_I`).
    GInt(Box<GInt>),
    /// A Gaussian rational (`QQ_I`).
    GRat(Box<GRat>),
    /// A real float (`RR`), rounded to the domain's precision, with that
    /// precision (an mpmath element's context).
    Real(Box<Mpf>, i64),
    /// A complex float (`CC`).
    Cplx(Box<Mpc>, i64),
    /// An element of `GF(p)`, a residue in `[0, p)`.
    Mod(BigInt),
    /// An element of an algebraic field (SymPy's `ANP`).
    Alg(Arc<Anp>),
    /// An element of a finite extension `K[x]/(f)` (SymPy's
    /// `ExtensionElement`): the remainder modulo `f`.
    FinExt(Arc<crate::finext::ExtRep>),
    /// An element of a quotient ring `R/I` (`QuotientRingElement`): its
    /// representative in `R`, reduced modulo `I`.
    Quot(Arc<Coef>),
}

impl Coef {
    pub fn int(v: i64) -> Coef {
        Coef::Int(BigInt::from(v))
    }

    /// An integral element (an `Int`, or a `Rat` with denominator 1, as
    /// `K.numer` and `K.denom` give) as an element of `ZZ`.
    pub fn to_ring(&self) -> Coef {
        match self {
            Coef::Int(_) => self.clone(),
            Coef::Rat(r) => {
                assert!(r.denom().is_one(), "{r} is not integral");
                Coef::Int(r.numer().clone())
            }
            _ => self.clone(),
        }
    }

    /// Python's truth value: false for zero.
    pub fn is_zero(&self) -> bool {
        match self {
            Coef::Int(a) => a.is_zero(),
            Coef::Rat(a) => a.is_zero(),
            Coef::Poly(p) => p.is_zero(),
            Coef::BigPoly(p) => p.is_zero(),
            Coef::Ex(e) => e.0.is_zero(),
            Coef::Frac(f) => f.is_zero(),
            Coef::BigFrac(f) => f.is_zero(),
            Coef::GInt(g) => g.0.is_zero() && g.1.is_zero(),
            Coef::GRat(g) => g.0.is_zero() && g.1.is_zero(),
            Coef::Real(x, _) => fl::r_is_zero(x),
            Coef::Cplx(z, _) => fl::r_is_zero(&z.0) && fl::r_is_zero(&z.1),
            Coef::Mod(a) => a.is_zero(),
            Coef::Alg(a) => a.is_empty(),
            Coef::FinExt(a) => a.is_empty(),
            Coef::Quot(a) => a.is_zero(),
        }
    }

    pub fn as_int(&self) -> &BigInt {
        match self {
            Coef::Int(a) => a,
            _ => panic!("expected an element of ZZ"),
        }
    }

    pub fn as_poly(&self) -> &Arc<SPoly> {
        match self {
            Coef::Poly(p) => p,
            _ => panic!("expected a polynomial ring element"),
        }
    }

    pub fn as_rat(&self) -> &BigRational {
        match self {
            Coef::Rat(a) => a,
            _ => panic!("expected an element of QQ"),
        }
    }
}

impl fmt::Display for Coef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Coef::Int(a) => write!(f, "{a}"),
            Coef::Rat(a) => write!(f, "{a}"),
            Coef::Poly(p) => write!(f, "{p:?}"),
            Coef::BigPoly(p) => write!(f, "{p:?}"),
            Coef::Ex(e) => write!(f, "{e:?}"),
            Coef::Frac(x) => write!(f, "{x:?}"),
            Coef::BigFrac(x) => write!(f, "{x:?}"),
            Coef::GInt(g) => write!(f, "ZZ_I({}, {})", g.0, g.1),
            Coef::GRat(g) => write!(f, "QQ_I({}, {})", g.0, g.1),
            Coef::Real(x, _) => write!(f, "RR({x:?})"),
            Coef::Cplx(z, _) => write!(f, "CC({z:?})"),
            Coef::Mod(a) => write!(f, "{a} mod p"),
            Coef::Alg(a) => write!(f, "ANP({a:?})"),
            Coef::FinExt(a) => write!(f, "ExtElem({a:?})"),
            Coef::Quot(a) => write!(f, "{a} + I"),
        }
    }
}

/// The exceptions of `sympy.polys.polyerrors` that the ported code raises.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum PolyError {
    /// Exact conversion exceeds Python's machine-word shift index.
    Overflow(String),
    /// Exact numeric conversion would require an unrepresentable allocation.
    Memory,
    /// A left shift too large for CPython 3.14's integers that 3.12/3.13 try
    /// to allocate (`bela_mp::MpError::ShiftOverflow`).
    ShiftOverflow,
    /// `ExactQuotientFailed`: the division isn't exact.
    ExactQuotientFailed,
    /// `NotInvertible`.
    NotInvertible,
    /// `NotReversible`.
    NotReversible,
    /// `DomainError`, e.g. asking `QQ` for a ring.
    Domain(String),
    /// `ZeroDivisionError`.
    ZeroDivision,
    /// `PolynomialDivisionFailed`: the remainder's degree didn't drop.
    PolynomialDivisionFailed,
    /// `HeuristicGCDFailed`: callers fall back to another algorithm.
    HeuristicGCDFailed,
    /// `ValueError`.
    Value(String),
    /// `TypeError`, e.g. `%` on rationals.
    Type(String),
    /// `EvaluationFailed`: Wang's algorithm tries other points.
    EvaluationFailed,
    /// `ExtraneousFactors`: Wang's algorithm restarts.
    ExtraneousFactors,
    /// `NotImplementedError`.
    NotImplemented(String),
    /// Any other error, with SymPy's message.
    Other(String),
}

impl fmt::Display for PolyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PolyError::Memory => Ok(()),
            PolyError::ShiftOverflow => write!(f, "too many digits in integer"),
            PolyError::ExactQuotientFailed => write!(f, "exact quotient failed"),
            PolyError::NotInvertible => write!(f, "zero divisor"),
            PolyError::NotReversible => write!(f, "not reversible"),
            PolyError::Overflow(m)
            | PolyError::Domain(m)
            | PolyError::Value(m)
            | PolyError::Type(m)
            | PolyError::NotImplemented(m)
            | PolyError::Other(m) => {
                write!(f, "{m}")
            }
            PolyError::ZeroDivision => write!(f, "division by zero"),
            PolyError::PolynomialDivisionFailed => write!(f, "polynomial division failed"),
            PolyError::HeuristicGCDFailed | PolyError::EvaluationFailed => write!(f, "no luck"),
            PolyError::ExtraneousFactors => write!(f, "extraneous factors"),
        }
    }
}

impl std::error::Error for PolyError {}

pub type PResult<T> = Result<T, PolyError>;

/// A ground domain.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
#[allow(non_camel_case_types)]
pub enum Dom {
    ZZ,
    QQ,
    /// A polynomial ring `K[x, ...]` (SymPy's `PolynomialRing`).
    Poly(Arc<PolyRing>),
    /// `EX`: expressions as coefficients.
    EX(ExDomain),
    /// A fraction field `K(x, ...)` (SymPy's `FractionField`), over the
    /// polynomial ring with the same symbols and ground domain.
    Frac(Arc<PolyRing>),
    /// The Gaussian integers `ZZ_I`.
    ZZ_I,
    /// The Gaussian rationals `QQ_I`.
    QQ_I,
    /// `RealField(prec)`.
    RR(i64),
    /// `ComplexField(prec)`.
    CC(i64),
    /// `GF(p)` (`FiniteField`).
    FF(Arc<FFDom>),
    /// An algebraic number field `QQ<a>` (`AlgebraicField`).
    Alg(Arc<AlgDom>),
    /// `EXRAW`: expressions as coefficients, without simplification.
    EXRAW(ExDomain),
    /// A finite extension `K[x]/(f)` (`MonogenicFiniteExtension`).
    FinExt(Arc<crate::finext::FinExtDom>),
    /// An old polynomial ring, old fraction field or quotient ring
    /// (`sympy.polys.agca`'s rings).
    Agca(Arc<crate::agca::AgcaRing>),
}

fn gi(x: BigInt, y: BigInt) -> Coef {
    Coef::GInt(Box::new((x, y)))
}

fn gq(x: BigRational, y: BigRational) -> Coef {
    Coef::GRat(Box::new((x, y)))
}

fn fc(f: SFrac) -> Coef {
    Coef::Frac(Arc::new(f))
}

fn fr(r: PResult<SFrac>) -> Coef {
    fc(r.expect("rational function arithmetic"))
}

fn ex(e: ExElem) -> Coef {
    Coef::Ex(e)
}

fn pc(p: SPoly) -> Coef {
    Coef::Poly(Arc::new(p))
}

/// Python's `a // b` and `a % b` for integers.
fn floordiv(a: &BigInt, b: &BigInt) -> BigInt {
    a.div_floor(b)
}

fn floormod(a: &BigInt, b: &BigInt) -> BigInt {
    a.mod_floor(b)
}

impl Dom {
    pub fn is_field(&self) -> bool {
        matches!(
            self,
            &Dom::QQ
                | &Dom::EX(_)
                | &Dom::EXRAW(_)
                | &Dom::Alg(_)
                | &Dom::Frac(_)
                | &Dom::QQ_I
                | &Dom::RR(_)
                | &Dom::CC(_)
        ) || matches!(self, Dom::FF(f) if f.is_field())
            || matches!(self, Dom::FinExt(e) if e.dom.is_field())
            || matches!(self, Dom::Agca(r) if r.is_field())
    }

    /// `K.is_RR` or `K.is_CC`.
    pub fn is_float(&self) -> bool {
        matches!(self, Dom::RR(_) | Dom::CC(_))
    }

    /// `K.get_exact()`.
    pub fn get_exact(&self) -> Dom {
        match self {
            Dom::RR(_) => Dom::QQ,
            Dom::CC(_) => Dom::QQ_I,
            // `CompositeDomain.get_exact`: the ground domain made exact.
            Dom::Poly(r) => Dom::Poly(PolyRing::new(r.symbols.clone(), r.dom.get_exact())),
            Dom::Frac(r) => Dom::Frac(PolyRing::new(r.symbols.clone(), r.dom.get_exact())),
            Dom::Agca(r) => r
                .set_domain(r.ground_dom().get_exact())
                .unwrap_or_else(|_| self.clone()),
            _ => self.clone(),
        }
    }

    fn prec(&self) -> i64 {
        match self {
            Dom::RR(p) | Dom::CC(p) => *p,
            _ => panic!("not a float domain"),
        }
    }

    /// `K.is_FiniteField`.
    pub fn is_ff(&self) -> bool {
        matches!(self, Dom::FF(_))
    }

    fn ff(&self) -> &FFDom {
        match self {
            Dom::FF(f) => f,
            _ => panic!("not a finite field"),
        }
    }

    fn alg(&self) -> &AlgDom {
        match self {
            Dom::Alg(a) => a,
            _ => panic!("not an algebraic field"),
        }
    }

    fn rr(&self, x: Mpf) -> Coef {
        Coef::Real(Box::new(x), self.prec())
    }

    fn cc(&self, z: Mpc) -> Coef {
        Coef::Cplx(Box::new(z), self.prec())
    }

    /// `K.is_GaussianRing` or `K.is_GaussianField`.
    pub fn is_gaussian(&self) -> bool {
        matches!(self, Dom::ZZ_I | Dom::QQ_I)
    }

    /// `K.is_Frac`.
    pub fn is_frac(&self) -> bool {
        matches!(self, Dom::Frac(_))
    }

    /// `K.is_EX`.
    /// `K.is_Numerical`: `ZZ`, `QQ`, the Gaussian domains and the float
    /// fields.
    pub fn is_numerical(&self) -> bool {
        matches!(
            self,
            Dom::ZZ | Dom::QQ | Dom::ZZ_I | Dom::QQ_I | Dom::RR(_) | Dom::CC(_)
        )
    }

    /// `K.is_Composite`: polynomial rings and fraction fields.
    pub fn is_composite(&self) -> bool {
        matches!(self, Dom::Poly(_) | Dom::Frac(_))
    }

    pub fn is_ex(&self) -> bool {
        matches!(self, Dom::EX(_))
    }

    /// `K.is_EXRAW`.
    pub fn is_exraw(&self) -> bool {
        matches!(self, Dom::EXRAW(_))
    }

    fn exb(&self) -> &dyn ExBackend {
        match self {
            Dom::EX(d) | Dom::EXRAW(d) => &*d.0,
            _ => panic!("not EX"),
        }
    }

    /// `K.is_Exact`.
    pub fn is_exact(&self) -> bool {
        match self {
            Dom::Poly(r) | Dom::Frac(r) => r.dom.is_exact(),
            Dom::Agca(r) => r.ground_dom().is_exact(),
            Dom::RR(_) | Dom::CC(_) => false,
            _ => true,
        }
    }

    /// `K.is_Poly`.
    pub fn is_poly(&self) -> bool {
        matches!(self, Dom::Poly(_))
    }

    /// `K.has_assoc_Ring`: the domain has a ring of integers (`get_ring`).
    pub fn has_assoc_ring(&self) -> bool {
        matches!(
            self,
            Dom::ZZ | Dom::QQ | Dom::ZZ_I | Dom::QQ_I | Dom::Poly(_) | Dom::Frac(_) | Dom::Agca(_)
        )
    }

    /// `K.has_assoc_Field`.
    pub fn has_assoc_field(&self) -> bool {
        !matches!(self, Dom::Agca(r) if matches!(**r, crate::agca::AgcaRing::Quot(_)))
    }

    pub fn zero(&self) -> Coef {
        match self {
            Dom::ZZ => Coef::Int(BigInt::zero()),
            Dom::QQ => Coef::Rat(BigRational::zero()),
            Dom::Poly(r) => pc(SPoly::zero(r)),
            Dom::EX(d) => ex(d.0.int_elem(&BigInt::zero())),
            Dom::Frac(r) => fc(SFrac::zero(r)),
            Dom::ZZ_I => gi(BigInt::zero(), BigInt::zero()),
            Dom::QQ_I => gq(BigRational::zero(), BigRational::zero()),
            Dom::RR(_) => self.rr(Mpf::zero()),
            Dom::CC(_) => self.cc((Mpf::zero(), Mpf::zero())),
            Dom::FF(_) => Coef::Mod(BigInt::zero()),
            Dom::Alg(_) => Coef::Alg(Arc::new(vec![])),
            Dom::EXRAW(d) => ex(d.0.int_elem(&BigInt::zero())),
            Dom::FinExt(e) => e.zero(),
            Dom::Agca(r) => r.zero(),
        }
    }

    pub fn one(&self) -> Coef {
        match self {
            Dom::ZZ => Coef::Int(BigInt::one()),
            Dom::QQ => Coef::Rat(BigRational::one()),
            Dom::Poly(r) => pc(SPoly::one(r)),
            Dom::EX(d) => ex(d.0.int_elem(&BigInt::one())),
            Dom::Frac(r) => fc(SFrac::one(r)),
            Dom::ZZ_I => gi(BigInt::one(), BigInt::zero()),
            Dom::QQ_I => gq(BigRational::one(), BigRational::zero()),
            Dom::RR(_) => self.rr(Mpf::one()),
            Dom::CC(_) => self.cc((Mpf::one(), Mpf::zero())),
            Dom::FF(f) => Coef::Mod(f.reduce(&BigInt::one())),
            Dom::Alg(_) => Coef::Alg(Arc::new(vec![BigRational::one()])),
            Dom::EXRAW(d) => ex(d.0.int_elem(&BigInt::one())),
            Dom::FinExt(e) => e.one(),
            Dom::Agca(r) => r.one(),
        }
    }

    /// `K(n)` for a Python int.
    pub fn from_int(&self, n: impl Into<BigInt>) -> Coef {
        let n = n.into();
        match self {
            Dom::ZZ => Coef::Int(n),
            Dom::QQ => Coef::Rat(BigRational::from_integer(n)),
            Dom::Poly(r) => pc(SPoly::ground(r, r.dom.from_int(n))),
            Dom::EX(d) => ex(d.0.int_elem(&n)),
            Dom::Frac(r) => fr(SFrac::ground(r, r.dom.from_int(n))),
            Dom::ZZ_I => gi(n, BigInt::zero()),
            Dom::QQ_I => gq(BigRational::from_integer(n), BigRational::zero()),
            Dom::RR(p) => self.rr(fl::r_int(&n, *p)),
            Dom::CC(p) => self.cc((fl::r_int(&n, *p), Mpf::zero())),
            Dom::FF(f) => Coef::Mod(f.reduce(&n)),
            Dom::Alg(_) => Coef::Alg(Arc::new(AlgDom::from_rat(BigRational::from_integer(n)))),
            Dom::EXRAW(d) => ex(d.0.int_elem(&n)),
            Dom::FinExt(e) => e.ground(e.dom.from_int(n)).expect("monic modulus"),
            Dom::Agca(r) => r
                .ground(r.ground_dom().from_int(n))
                .expect("a ground element"),
        }
    }

    pub fn is_one(&self, a: &Coef) -> bool {
        match a {
            Coef::Int(a) => a.is_one(),
            Coef::Rat(a) => a.is_one(),
            Coef::Poly(p) => p.is_one(),
            Coef::BigPoly(p) => p.is_one(),
            Coef::Ex(_) => *a == self.one(),
            Coef::Frac(f) => f.is_one(),
            Coef::BigFrac(f) => f.is_one(),
            Coef::GInt(g) => g.0.is_one() && g.1.is_zero(),
            Coef::GRat(g) => g.0.is_one() && g.1.is_zero(),
            Coef::Real(x, _) => **x == Mpf::one(),
            Coef::Cplx(z, _) => z.0 == Mpf::one() && fl::r_is_zero(&z.1),
            Coef::Mod(a) => *a == self.ff().reduce(&BigInt::one()),
            Coef::Alg(a) => a.len() == 1 && a[0].is_one(),
            Coef::FinExt(a) => a.len() == 1 && self.fe().dom.is_one(&a[0]),
            Coef::Quot(_) => self
                .agca()
                .is_some_and(|r| r.eq(a, &r.one()).unwrap_or(false)),
        }
    }

    /// The ring of a `Dom::Agca`.
    pub fn agca_ring(&self) -> &crate::agca::AgcaRing {
        match self {
            Dom::Agca(r) => r,
            _ => panic!("not an old ring"),
        }
    }

    /// The finite extension of a `Dom::FinExt`.
    pub fn fe(&self) -> &crate::finext::FinExtDom {
        match self {
            Dom::FinExt(e) => e,
            _ => panic!("not a finite extension"),
        }
    }
}

/// `gcdex(a, b)` for Python ints: `(s, t, h)` with `s*a + t*b == h`, from
/// `sympy.external.ntheory.gcdext` (whose Bezout coefficients SymPy's
/// results depend on).
pub fn int_gcdex(a: &BigInt, b: &BigInt) -> (BigInt, BigInt, BigInt) {
    if a.is_zero() || b.is_zero() {
        let g = if a.is_zero() { b.abs() } else { a.abs() };
        if g.is_zero() {
            return (BigInt::zero(), BigInt::zero(), BigInt::zero());
        }
        return (a.div_floor(&g), b.div_floor(&g), g);
    }
    let (x_sign, mut a) = if a.is_negative() {
        (-1, -a)
    } else {
        (1, a.clone())
    };
    let (y_sign, mut b) = if b.is_negative() {
        (-1, -b)
    } else {
        (1, b.clone())
    };
    let (mut x, mut r) = (BigInt::one(), BigInt::zero());
    let (mut y, mut s) = (BigInt::zero(), BigInt::one());
    while !b.is_zero() {
        let (q, c) = a.div_mod_floor(&b);
        a = std::mem::replace(&mut b, c);
        let nr = &x - &q * &r;
        x = std::mem::replace(&mut r, nr);
        let ns = &y - &q * &s;
        y = std::mem::replace(&mut s, ns);
    }
    (x * x_sign, y * y_sign, a)
}

// Rational coefficient arithmetic is shared with the Gaussian domains.
mod arith;
mod convert;
mod division;
pub(crate) use division::{nonzero_division, or_stopped, within_work};
mod rational;
mod unify;
pub mod wide;
#[doc(hidden)]
pub use rational::{q_add, q_div, q_mul};
