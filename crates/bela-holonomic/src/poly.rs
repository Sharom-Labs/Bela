//! The coefficient arithmetic of `sympy.holonomic`: an operator's
//! coefficients are elements of an old univariate polynomial ring
//! `K[x]` (`DMP`s, dense lists over the ground domain `K`), and the
//! algorithms compute in its old fraction field `K(x)` (`DMF`s: a
//! numerator and a denominator, cancelled after every operation).
use bela_polytools::prelude::DomainsContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use bela_core::Expr;
use bela_polys::agca::{AgcaRing, old_frac_field};
use bela_polys::densearith as da;
use bela_polys::densebasic::{self as db, Dmp};
use bela_polys::densetools as dt;
use bela_polys::domain::{Coef, Dom};
use bela_polys::euclidtools as eu;
use bela_polys::rings::SPoly;

use crate::{Error, Result, ctx};

/// A dense univariate polynomial over the ground domain (a `DMP`'s rep).
pub type Dup = Vec<Coef>;

/// The base ring `K[x]` of an operator algebra.
#[derive(Clone, Debug, PartialEq)]
pub struct Base {
    /// The old polynomial ring, as a domain.
    pub ring: Dom,
    /// Its ground domain `K`.
    pub k: Dom,
    /// Its generator.
    pub x: Expr,
}

fn dense(d: Dmp) -> Dup {
    match d {
        Dmp::L(v) => v,
        Dmp::N(_) => unreachable!("a univariate ring"),
    }
}

impl Base {
    /// The base ring of an old polynomial ring domain.
    pub fn new(ring: Dom) -> Result<Base> {
        let (k, x) = match ring.agca() {
            Some(AgcaRing::Global(o) | AgcaRing::Local(o)) => {
                (o.dom.clone(), ctx().gen_expr(&o.symbols()[0]))
            }
            _ => {
                return Err(Error::Type(format!(
                    "{} is not an old polynomial ring",
                    ring.name()
                )));
            }
        };
        Ok(Base { ring, k, x })
    }

    /// `dom.old_poly_ring(x)` for another generator.
    pub fn with_gen(k: &Dom, x: &Expr) -> Result<Base> {
        let g = ctx().expr_gen(x);
        let ring = bela_polys::agca::old_poly_ring(
            k.clone(),
            vec![g],
            bela_polys::agca::ring::default_order(),
        )
        .map_err(Error::from)?;
        Base::new(ring)
    }

    fn poly_ring(&self) -> &std::sync::Arc<bela_polys::rings::PolyRing> {
        &self
            .ring
            .agca()
            .and_then(|r| r.old())
            .expect("old ring")
            .ring
    }

    /// `R.from_sympy(e)`.
    #[allow(clippy::wrong_self_convention)]
    pub fn from_sympy(&self, e: &Expr) -> Result<Dup> {
        match ctx()
            .domain_from_sympy(e, &self.ring)
            .map_err(Error::from)?
        {
            Coef::Poly(p) => Ok(dense(p.to_dense())),
            c => Ok(if c.is_zero() { vec![] } else { vec![c] }),
        }
    }

    /// The ring element of a dense polynomial.
    pub fn elem(&self, f: &Dup) -> Coef {
        Coef::Poly(std::sync::Arc::new(SPoly::from_dense(
            self.poly_ring(),
            &Dmp::L(f.clone()),
        )))
    }

    /// `R.to_sympy(f)`.
    pub fn to_sympy(&self, f: &Dup) -> Expr {
        ctx().domain_to_sympy(&self.elem(f), &self.ring)
    }

    /// `K.to_sympy(c)` of a ground element.
    pub fn ground_sympy(&self, c: &Coef) -> Expr {
        ctx().domain_to_sympy(c, &self.k)
    }

    /// `R.zero`, `R.one`.
    pub fn zero(&self) -> Dup {
        vec![]
    }

    pub fn one(&self) -> Dup {
        vec![self.k.one()]
    }

    pub fn add(&self, f: &Dup, g: &Dup) -> Dup {
        da::dup_add(f, g, &self.k)
    }

    pub fn mul(&self, f: &Dup, g: &Dup) -> Dup {
        da::dup_mul(f, g, &self.k)
    }

    pub fn neg(&self, f: &Dup) -> Dup {
        da::dup_neg(f, &self.k)
    }

    /// `f.diff()`.
    pub fn diff(&self, f: &Dup) -> Dup {
        dt::dup_diff(f, 1, &self.k)
    }

    /// `f(x + 1)`.
    pub fn shift1(&self, f: &Dup) -> Dup {
        dt::dup_shift(f, &self.k.one(), &self.k)
    }

    pub fn gcd(&self, f: &Dup, g: &Dup) -> Result<Dup> {
        eu::dup_gcd(f, g, &self.k).map_err(Error::from)
    }

    pub fn lcm(&self, f: &Dup, g: &Dup) -> Result<Dup> {
        eu::dup_lcm(f, g, &self.k).map_err(Error::from)
    }

    /// `f.exquo(g)` (DMP's `/`).
    pub fn exquo(&self, f: &Dup, g: &Dup) -> Result<Dup> {
        da::dup_exquo(f, g, &self.k).map_err(Error::from)
    }

    /// The fraction field `K(x)` as an old fraction field domain.
    pub fn field_dom(&self) -> Result<Dom> {
        let g = ctx().expr_gen(&self.x);
        old_frac_field(self.k.clone(), vec![g]).map_err(Error::from)
    }

    /// `K(x).from_sympy(e)`.
    pub fn frac_from_sympy(&self, e: &Expr) -> Result<Frac> {
        let kd = self.field_dom()?;
        match ctx().domain_from_sympy(e, &kd).map_err(Error::from)? {
            Coef::Frac(f) => self.frac(dense(f.numer.to_dense()), dense(f.denom.to_dense())),
            c => self.frac(if c.is_zero() { vec![] } else { vec![c] }, self.one()),
        }
    }

    /// `K((num, den))`: the fraction in lowest terms.
    pub fn frac(&self, num: Dup, den: Dup) -> Result<Frac> {
        let (n, d) = eu::dmp_cancel(&Dmp::L(num), &Dmp::L(den), 0, &self.k).map_err(Error::from)?;
        self.frac_raw(dense(n), dense(d))
    }

    /// `DMF.new`: a fraction with a positive denominator, uncancelled.
    pub fn frac_raw(&self, num: Dup, den: Dup) -> Result<Frac> {
        if den.is_empty() {
            return Err(Error::ZeroDivision("fraction denominator".into()));
        }
        if num.is_empty() {
            return Ok(Frac {
                num,
                den: self.one(),
            });
        }
        if db::dmp_negative_p(&Dmp::L(den.clone()), 0, &self.k) {
            return Ok(Frac {
                num: self.neg(&num),
                den: self.neg(&den),
            });
        }
        Ok(Frac { num, den })
    }

    /// `K.new(f.to_list())`.
    pub fn frac_of(&self, f: &Dup) -> Result<Frac> {
        self.frac(f.clone(), self.one())
    }

    pub fn fzero(&self) -> Frac {
        Frac {
            num: vec![],
            den: self.one(),
        }
    }

    pub fn fone(&self) -> Frac {
        Frac {
            num: self.one(),
            den: self.one(),
        }
    }

    pub fn fadd(&self, f: &Frac, g: &Frac) -> Result<Frac> {
        let num = self.add(&self.mul(&f.num, &g.den), &self.mul(&f.den, &g.num));
        self.frac(num, self.mul(&f.den, &g.den))
    }

    pub fn fmul(&self, f: &Frac, g: &Frac) -> Result<Frac> {
        self.frac(self.mul(&f.num, &g.num), self.mul(&f.den, &g.den))
    }

    pub fn fquo(&self, f: &Frac, g: &Frac) -> Result<Frac> {
        self.frac(self.mul(&f.num, &g.den), self.mul(&f.den, &g.num))
    }

    pub fn fneg(&self, f: &Frac) -> Result<Frac> {
        self.frac_raw(self.neg(&f.num), f.den.clone())
    }

    pub fn fsub(&self, f: &Frac, g: &Frac) -> Result<Frac> {
        let num = da::dup_sub(
            &self.mul(&f.num, &g.den),
            &self.mul(&f.den, &g.num),
            &self.k,
        );
        self.frac(num, self.mul(&f.den, &g.den))
    }

    /// `DMFdiff(frac, K)`.
    pub fn fdiff(&self, f: &Frac) -> Result<Frac> {
        let (p, q) = (&f.num, &f.den);
        let num = self.add(
            &self.neg(&self.mul(p, &self.diff(q))),
            &self.mul(q, &self.diff(p)),
        );
        self.frac(num, self.mul(q, q))
    }

    /// `DMFsubs(frac, x0)`: the numerator and denominator evaluated at
    /// `x0` with SymPy's arithmetic, divided.
    pub fn fsubs(&self, f: &Frac, x0: &Expr) -> Result<Expr> {
        let c = ctx();
        let eval = |p: &Dup| -> Result<Expr> {
            let mut s = c.zero();
            for (i, j) in p.iter().rev().enumerate() {
                let t = c
                    .mul([
                        self.ground_sympy(j),
                        c.pow(x0, &c.integer(i as i64)).map_err(Error::from)?,
                    ])
                    .map_err(Error::from)?;
                s = c.add([s, t]).map_err(Error::from)?;
            }
            Ok(s)
        };
        c.div(&eval(&f.num)?, &eval(&f.den)?).map_err(Error::from)
    }
}

/// An element of the fraction field: `num/den` (a `DMF`).
#[derive(Clone, Debug, PartialEq)]
pub struct Frac {
    pub num: Dup,
    pub den: Dup,
}

impl Frac {
    pub fn is_zero(&self) -> bool {
        self.num.is_empty()
    }
}

/// `_add_lists(list1, list2)`.
pub fn add_lists<T: Clone>(a: &[T], b: &[T], add: impl Fn(&T, &T) -> T) -> Vec<T> {
    let mut out: Vec<T> = a.iter().zip(b).map(|(x, y)| add(x, y)).collect();
    if a.len() <= b.len() {
        out.extend_from_slice(&b[a.len()..]);
    } else {
        out.extend_from_slice(&a[b.len()..]);
    }
    out
}

/// `add_lists` for fallible additions.
pub fn try_add_lists<T: Clone>(
    a: &[T],
    b: &[T],
    add: impl Fn(&T, &T) -> Result<T>,
) -> Result<Vec<T>> {
    let mut out: Vec<T> = a
        .iter()
        .zip(b)
        .map(|(x, y)| add(x, y))
        .collect::<Result<_>>()?;
    if a.len() <= b.len() {
        out.extend_from_slice(&b[a.len()..]);
    } else {
        out.extend_from_slice(&a[b.len()..]);
    }
    Ok(out)
}
