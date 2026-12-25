//! More of SymPy's `Poly` methods (`sympy/polys/polytools.py` and the
//! `DMP` methods they call in `polyclasses.py`): coefficients by exponent,
//! ground arithmetic, domain changes, shifts, decomposition, norms,
//! integration, extended GCDs and subresultants.
#[allow(unused_imports)]
use crate::prelude::*;

use bela_polys::densearith as da;
use bela_polys::densebasic as db;
use bela_polys::densetools as dt;
use bela_polys::domain::{Coef, Dom, PolyError};
use bela_polys::euclidtools as eu;

use super::poly::{Poly, dom_coef_to_expr, expr_gen, gen_expr, poly_err};
use crate::Result;
use crate::error::Error;
use crate::expr::Expr;

fn lev(p: &Poly) -> usize {
    p.gens.len() - 1
}

fn univariate(p: &Poly) -> Result<()> {
    if lev(p) > 0 {
        return Err(Error::InvalidArgument(
            "univariate polynomial expected".into(),
        ));
    }
    Ok(())
}

fn domain_error(m: impl std::fmt::Display) -> Error {
    Error::Polynomial(format!("DomainError: {m}"))
}

/// A `PolyError` from an exact or inverse computation, with SymPy's class.
fn poly_err_exact(e: PolyError) -> Error {
    match e {
        PolyError::NotInvertible => Error::Polynomial("NotInvertible: zero divisor".into()),
        PolyError::Domain(m) => domain_error(m),
        PolyError::ExactQuotientFailed => {
            Error::Polynomial("ExactQuotientFailed: exact quotient failed".into())
        }
        e => poly_err(e),
    }
}

/// `type(element)` of a domain element in SymPy (pure Python ground
/// types), for `CoercionFailed` messages.
fn coef_pytype(c: &Coef) -> &'static str {
    match c {
        Coef::Int(_) => "<class 'int'>",
        Coef::Rat(_) => "<class 'sympy.external.pythonmpq.PythonMPQ'>",
        Coef::Poly(_) | Coef::BigPoly(_) => "<class 'sympy.polys.rings.PolyElement'>",
        Coef::Frac(_) | Coef::BigFrac(_) => "<class 'sympy.polys.fields.FracElement'>",
        Coef::Ex(_) => "<class 'sympy.polys.domains.expressiondomain.ExpressionDomain.Expression'>",
        Coef::GInt(_) => "<class 'sympy.polys.domains.gaussiandomains.GaussianInteger'>",
        Coef::GRat(_) => "<class 'sympy.polys.domains.gaussiandomains.GaussianRational'>",
        Coef::Real(..) => "<class 'sympy.polys.domains.mpelements.RealElement'>",
        Coef::Cplx(..) => "<class 'sympy.polys.domains.mpelements.ComplexElement'>",
        Coef::Mod(_) => {
            "<class 'sympy.polys.domains.modularinteger.ModularIntegerFactory.<locals>.cls'>"
        }
        Coef::Alg(_) => "<class 'sympy.polys.polyclasses.ANP'>",
        Coef::FinExt(_) => "<class 'sympy.polys.agca.extensions.ExtensionElement'>",
        Coef::Quot(_) => "<class 'sympy.polys.domains.quotientring.QuotientRingElement'>",
    }
}

/// The terms of `f` in dense order (the leading term first).
fn dense_terms(f: &Poly) -> Vec<(Vec<usize>, Coef)> {
    let mut ts = db::dmp_to_dict(&f.rep, lev(f));
    ts.sort_by(|a, b| b.0.cmp(&a.0));
    ts
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PolyMoreContext {
    /// The poly with other generators (`f.per(f.rep, gens=gens)`).
    fn poly_with_gens(&self, f: &Poly, gens: Vec<Expr>) -> Poly;
    /// `Poly.nth(*N)`: the coefficient of the monomial with exponents `n`.
    fn poly_nth(&self, f: &Poly, n: &[usize]) -> Expr;
    /// `Poly.terms_gcd()`: the exponents of the common monomial and the
    /// rest.
    fn poly_terms_gcd(&self, f: &Poly) -> (Vec<usize>, Poly);
    /// `Poly.shift(a)`: `f(x + a)`.
    fn poly_shift(&self, f: &Poly, a: &Expr) -> Result<Poly>;
    /// `Poly.decompose()`: `[f_1, ..., f_n]` with `f = f_1(f_2(...f_n))`.
    fn poly_decompose(&self, f: &Poly) -> Result<Vec<Poly>>;
    /// `Poly.to_field()`, `to_ring()` and `to_exact()`.
    fn poly_to_field(&self, f: &Poly) -> Result<Poly>;
    fn poly_to_ring(&self, f: &Poly) -> Result<Poly>;
    fn poly_to_exact(&self, f: &Poly) -> Result<Poly>;
    /// `Poly.is_cyclotomic`.
    fn poly_is_cyclotomic(&self, f: &Poly) -> Result<bool>;
    /// `Poly.clear_denoms(convert)`: `(coeff, f*coeff)`.
    fn poly_clear_denoms(&self, f: &Poly, convert: bool) -> Result<(Expr, Poly)>;
    /// `Poly.mul_ground(c)` and friends (`op` is `mul`, `quo`, `exquo`,
    /// `add` or `sub`).
    fn poly_ground_op(&self, f: &Poly, op: &str, a: &Expr) -> Result<Poly>;
    /// `Poly.sqr()` and `Poly.abs()`.
    fn poly_sqr(&self, f: &Poly) -> Poly;
    fn poly_abs(&self, f: &Poly) -> Poly;
    /// `Poly.max_norm()` and `Poly.l1_norm()`.
    fn poly_max_norm(&self, f: &Poly) -> Expr;
    fn poly_l1_norm(&self, f: &Poly) -> Expr;
    /// `Poly.deflate()`.
    fn poly_deflate(&self, f: &Poly) -> (Vec<usize>, Poly);
    /// `Poly.integrate((gen_i, m))` for one generator, over the field.
    fn poly_integrate(&self, f: &Poly, i: usize, m: usize) -> Result<Poly>;
    /// `Poly.trunc(p)`.
    fn poly_trunc(&self, f: &Poly, p: &Expr) -> Result<Poly>;
    /// `Poly.revert(n)`.
    fn poly_revert(&self, f: &Poly, n: usize) -> Result<Poly>;
    /// `Poly.gcdex(g)`: `(s, t, h)` with `s*f + t*g = h = gcd(f, g)`.
    fn poly_gcdex(&self, f: &Poly, g: &Poly) -> Result<(Poly, Poly, Poly)>;
    /// `Poly.half_gcdex(g)`: `(s, h)` with `s*f = h (mod g)`.
    fn poly_half_gcdex(&self, f: &Poly, g: &Poly) -> Result<(Poly, Poly)>;
    /// `Poly.invert(g)`: the inverse of `f` modulo `g`.
    fn poly_invert(&self, f: &Poly, g: &Poly) -> Result<Poly>;
    /// `Poly.gcdex(g, auto)` (`which` 0), `half_gcdex` (1) or `invert`
    /// (2): over a field when `auto` and the domain is a ring, else in the
    /// domain as it is.
    fn poly_gcdex_auto(&self, f: &Poly, g: &Poly, auto: bool, which: u8) -> Result<Vec<Poly>>;
    /// `Poly.subresultants(g)`.
    fn poly_subresultants(&self, f: &Poly, g: &Poly) -> Result<Vec<Poly>>;
    /// `Poly.inject(front)`: the generators of a polynomial-ring domain
    /// become generators of the poly.
    fn poly_inject(&self, f: &Poly, front: bool) -> Result<Poly>;
    /// `Poly.eject(*gens)`: front or back generators move into the domain.
    fn poly_eject(&self, f: &Poly, gens: &[Expr]) -> Result<Poly>;
    /// `Poly.retract(field)`: the smallest domain of the coefficients.
    fn poly_retract(&self, f: &Poly, field: bool) -> Result<Poly>;
    /// `Poly.reorder(*gens)`: the poly in the generators `gens`, a
    /// permutation of its own (`perm[i]` is the old index of `gens[i]`).
    fn poly_reorder(&self, f: &Poly, perm: &[usize]) -> Poly;
}

impl PolyMoreContext for crate::Context {
    fn poly_with_gens(&self, f: &Poly, gens: Vec<Expr>) -> Poly {
        Poly {
            rep: f.rep.clone(),
            gens,
            dom: f.dom.clone(),
        }
    }
    fn poly_nth(&self, f: &Poly, n: &[usize]) -> Expr {
        let c = db::dmp_to_dict(&f.rep, lev(f))
            .into_iter()
            .find(|(m, _)| m.as_slice() == n)
            .map(|(_, c)| c)
            .unwrap_or_else(|| f.dom.zero());
        super::poly::dom_coef_to_expr(self, &c, &f.dom)
    }
    fn poly_terms_gcd(&self, f: &Poly) -> (Vec<usize>, Poly) {
        let (j, g) = db::dmp_terms_gcd(&f.rep, lev(f), &f.dom);
        (j, self.per_rep(f, g))
    }
    fn poly_shift(&self, f: &Poly, a: &Expr) -> Result<Poly> {
        univariate(f)?;
        let a = self.ground(f, a)?;
        Ok(self.per_rep(f, db::Dmp::L(dt::dup_shift(f.rep.leaf(), &a, &f.dom))))
    }
    fn poly_decompose(&self, f: &Poly) -> Result<Vec<Poly>> {
        univariate(f)?;
        let fs = dt::dup_decompose(f.rep.leaf(), &f.dom).map_err(poly_err)?;
        Ok(fs
            .into_iter()
            .map(|g| self.per_rep(f, db::Dmp::L(g)))
            .collect())
    }
    fn poly_to_field(&self, f: &Poly) -> Result<Poly> {
        if f.dom.is_ex() {
            return Ok(f.clone());
        }
        self.poly_set_domain(f, &f.dom.get_field())
    }
    fn poly_to_ring(&self, f: &Poly) -> Result<Poly> {
        if matches!(f.dom, Dom::CC(_) | Dom::FF(..)) {
            return Err(domain_error(format!(
                "there is no ring associated with {}",
                f.dom.name()
            )));
        }
        let ring = f.dom.get_ring();
        self.poly_convert(f, &ring)
    }
    fn poly_to_exact(&self, f: &Poly) -> Result<Poly> {
        self.poly_convert(f, &f.dom.get_exact())
    }
    fn poly_is_cyclotomic(&self, f: &Poly) -> Result<bool> {
        if lev(f) > 0 {
            return Ok(false);
        }
        bela_polys::factorization::dup_cyclotomic_p(f.rep.leaf(), &f.dom, false).map_err(poly_err)
    }
    fn poly_clear_denoms(&self, f: &Poly, convert: bool) -> Result<(Expr, Poly)> {
        if !f.dom.is_field() {
            return Ok((self.one(), f.clone()));
        }
        let ring = if f.dom.has_assoc_ring() {
            f.dom.get_ring()
        } else {
            f.dom.clone()
        };
        let (c, g) = dt::dmp_clear_denoms(&f.rep, lev(f), &f.dom, None, false);
        let g = self.per_rep(f, g);
        let c = dom_coef_to_expr(self, &c, &f.dom);
        if !convert || !f.dom.has_assoc_ring() {
            return Ok((c, g));
        }
        Ok((c, self.poly_convert(&g, &ring)?))
    }
    fn poly_ground_op(&self, f: &Poly, op: &str, a: &Expr) -> Result<Poly> {
        let (u, k) = (lev(f), &f.dom);
        let c = self.ground(f, a)?;
        let rep = match op {
            "mul" => da::dmp_mul_ground(&f.rep, &c, u, k),
            "quo" => da::dmp_quo_ground(&f.rep, &c, u, k).map_err(poly_err)?,
            "exquo" => {
                // `dmp_exquo_ground` rejects a zero `c` before dividing.
                if c.is_zero() {
                    return Err(poly_err(PolyError::ZeroDivision));
                }
                // `ExactQuotientFailed(a, c, K)` for the first coefficient
                // `c` doesn't divide.
                for (_, a) in dense_terms(f) {
                    if k.exquo(&a, &c).is_err() {
                        return Err(Error::Polynomial(format!(
                            "ExactQuotientFailed: {} does not divide {} in {}",
                            crate::display::to_str(&dom_coef_to_expr(self, &c, k)),
                            crate::display::to_str(&dom_coef_to_expr(self, &a, k)),
                            k.name()
                        )));
                    }
                }
                da::dmp_exquo_ground(&f.rep, &c, u, k).map_err(poly_err_exact)?
            }
            "add" => da::dmp_add_ground(&f.rep, &c, u, k),
            "sub" => da::dmp_sub_ground(&f.rep, &c, u, k),
            _ => unreachable!("unknown ground op {op}"),
        };
        Ok(self.per_rep(f, rep))
    }
    fn poly_sqr(&self, f: &Poly) -> Poly {
        self.per_rep(f, da::dmp_sqr(&f.rep, lev(f), &f.dom))
    }
    fn poly_abs(&self, f: &Poly) -> Poly {
        self.per_rep(f, da::dmp_abs(&f.rep, lev(f), &f.dom))
    }
    fn poly_max_norm(&self, f: &Poly) -> Expr {
        super::poly::dom_coef_to_expr(self, &da::dmp_max_norm(&f.rep, lev(f), &f.dom), &f.dom)
    }
    fn poly_l1_norm(&self, f: &Poly) -> Expr {
        super::poly::dom_coef_to_expr(self, &da::dmp_l1_norm(&f.rep, lev(f), &f.dom), &f.dom)
    }
    fn poly_deflate(&self, f: &Poly) -> (Vec<usize>, Poly) {
        let (j, g) = db::dmp_deflate(&f.rep, lev(f), &f.dom);
        (j, self.per_rep(f, g))
    }
    fn poly_integrate(&self, f: &Poly, i: usize, m: usize) -> Result<Poly> {
        let f = if !f.dom.is_field() {
            self.poly_to_field(f)?
        } else {
            f.clone()
        };
        let rep = dt::dmp_integrate_in(&f.rep, m, i, lev(&f), &f.dom).map_err(poly_err)?;
        Ok(self.per_rep(&f, rep))
    }
    fn poly_trunc(&self, f: &Poly, p: &Expr) -> Result<Poly> {
        let c = self.ground(f, p)?;
        let rep = dt::dmp_ground_trunc(&f.rep, &c, lev(f), &f.dom).map_err(poly_err)?;
        Ok(self.per_rep(f, rep))
    }
    fn poly_revert(&self, f: &Poly, n: usize) -> Result<Poly> {
        univariate(f)?;
        let rep = dt::dup_revert(f.rep.leaf(), n, &f.dom).map_err(poly_err_exact)?;
        Ok(self.per_rep(f, db::Dmp::L(rep)))
    }
    fn poly_gcdex(&self, f: &Poly, g: &Poly) -> Result<(Poly, Poly, Poly)> {
        let (f, g) = self.unify_field(f, g)?;
        let (s, t, h) =
            eu::dup_gcdex(f.rep.leaf(), g.rep.leaf(), &f.dom).map_err(poly_err_exact)?;
        let w = |p| self.per_rep(&f, db::Dmp::L(p));
        Ok((w(s), w(t), w(h)))
    }
    fn poly_half_gcdex(&self, f: &Poly, g: &Poly) -> Result<(Poly, Poly)> {
        let (f, g) = self.unify_field(f, g)?;
        let (s, h) =
            eu::dup_half_gcdex(f.rep.leaf(), g.rep.leaf(), &f.dom).map_err(poly_err_exact)?;
        let w = |p| self.per_rep(&f, db::Dmp::L(p));
        Ok((w(s), w(h)))
    }
    fn poly_invert(&self, f: &Poly, g: &Poly) -> Result<Poly> {
        let (f, g) = self.unify_field(f, g)?;
        let s = eu::dup_invert(f.rep.leaf(), g.rep.leaf(), &f.dom).map_err(poly_err_exact)?;
        Ok(self.per_rep(&f, db::Dmp::L(s)))
    }
    fn poly_gcdex_auto(&self, f: &Poly, g: &Poly, auto: bool, which: u8) -> Result<Vec<Poly>> {
        let (f, g) = if auto {
            self.unify_field(f, g)?
        } else {
            let (f, g) = self.poly_unify(f, g)?;
            univariate(&f)?;
            // `DMP.gcdex` (flint's) checks the domain before
            // `dup_gcdex`'s own message.
            if which == 0 && !f.dom.is_field() {
                return Err(Error::Polynomial(
                    "DomainError: ground domain must be a field".into(),
                ));
            }
            (f, g)
        };
        let (a, b, k) = (f.rep.leaf(), g.rep.leaf(), &f.dom);
        let w = |p| self.per_rep(&f, db::Dmp::L(p));
        Ok(match which {
            0 => {
                let (s, t, h) = eu::dup_gcdex(a, b, k).map_err(poly_err_exact)?;
                vec![w(s), w(t), w(h)]
            }
            1 => {
                let (s, h) = eu::dup_half_gcdex(a, b, k).map_err(poly_err_exact)?;
                vec![w(s), w(h)]
            }
            _ => vec![w(eu::dup_invert(a, b, k).map_err(poly_err_exact)?)],
        })
    }
    fn poly_subresultants(&self, f: &Poly, g: &Poly) -> Result<Vec<Poly>> {
        let (f, g) = self.poly_unify(f, g)?;
        let rs = eu::dmp_subresultants(&f.rep, &g.rep, lev(&f), &f.dom).map_err(poly_err)?;
        Ok(rs.into_iter().map(|r| self.per_rep(&f, r)).collect())
    }
    fn poly_inject(&self, f: &Poly, front: bool) -> Result<Poly> {
        if f.dom.is_numerical() {
            return Ok(f.clone());
        }
        let Dom::Poly(r) = &f.dom else {
            return Err(domain_error(format!(
                "Cannot inject generators over {}",
                f.dom.name()
            )));
        };
        // bela: the injected poly is dense in the domain's generators, so
        // a domain monomial like `m**(1/q)` to a huge power (a Float
        // exponent made Rational) cannot be allocated; SymPy's dense
        // `dmp_inject` exhausts memory there too.
        if !db::dmp_inject_fits(&f.rep, lev(f), &f.dom) {
            return Err(Error::Memory);
        }
        let (rep, _) = db::dmp_inject(&f.rep, lev(f), &f.dom, front);
        let syms: Vec<Expr> = r.symbols.iter().map(gen_expr).collect();
        let gens = if front {
            syms.into_iter().chain(f.gens.iter().cloned()).collect()
        } else {
            f.gens.iter().cloned().chain(syms).collect()
        };
        Ok(Poly {
            rep,
            gens,
            dom: r.dom.clone(),
        })
    }
    fn poly_eject(&self, f: &Poly, gens: &[Expr]) -> Result<Poly> {
        if !f.dom.is_numerical() {
            return Err(domain_error(format!(
                "Cannot eject generators over {}",
                f.dom.name()
            )));
        }
        let k = gens.len();
        let n = f.gens.len();
        if k >= n {
            // A polynomial keeps at least one generator.
            return Err(Error::Unsupported(
                "cannot eject every generator of a polynomial".into(),
            ));
        }
        let (rest, front) = if f.gens[..k] == *gens {
            (f.gens[k..].to_vec(), true)
        } else if f.gens[n - k..] == *gens {
            (f.gens[..n - k].to_vec(), false)
        } else {
            return Err(Error::Unsupported(
                "can only eject front or back generators".into(),
            ));
        };
        let ring =
            bela_polys::rings::PolyRing::new(gens.iter().map(expr_gen).collect(), f.dom.clone());
        let dom = Dom::Poly(ring);
        let rep = db::dmp_eject(&f.rep, lev(f), &dom, front);
        Ok(Poly {
            rep,
            gens: rest,
            dom,
        })
    }
    fn poly_retract(&self, f: &Poly, field: bool) -> Result<Poly> {
        let u = lev(f);
        let mut terms = db::dmp_to_dict(&f.rep, u);
        if terms.is_empty() {
            terms.push((vec![0; u + 1], f.dom.zero()));
        }
        let coeffs: Vec<Expr> = terms
            .iter()
            .map(|(_, c)| dom_coef_to_expr(self, c, &f.dom))
            .collect();
        let composite = f.dom.is_composite().then_some(true);
        let (dom, cs) = self.construct_domain_opt(&coeffs, field, composite)?;
        let terms: Vec<_> = terms.into_iter().map(|(m, _)| m).zip(cs).collect();
        Ok(Poly {
            rep: db::dmp_from_dict(&terms, u, &dom),
            gens: f.gens.clone(),
            dom,
        })
    }
    fn poly_reorder(&self, f: &Poly, perm: &[usize]) -> Poly {
        let u = lev(f);
        let terms: Vec<_> = db::dmp_to_dict(&f.rep, u)
            .into_iter()
            .map(|(m, c)| (perm.iter().map(|&j| m[j]).collect::<Vec<_>>(), c))
            .collect();
        Poly {
            rep: db::dmp_from_dict(&terms, u, &f.dom),
            gens: perm.iter().map(|&j| f.gens[j].clone()).collect(),
            dom: f.dom.clone(),
        }
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait PolyMoreContextInternal {
    /// `f.convert(dom)` (`DMP.convert`), raising SymPy's `CoercionFailed`
    /// for the first coefficient that doesn't convert.
    fn poly_convert(&self, f: &Poly, dom: &Dom) -> Result<Poly>;
    fn per_rep(&self, f: &Poly, rep: db::Dmp) -> Poly;
    /// `f.dom.convert(a)` for a SymPy expression.
    fn ground(&self, f: &Poly, a: &Expr) -> Result<Coef>;
    /// The unified pair over a field (`auto=True` on a ring), univariate.
    fn unify_field(&self, f: &Poly, g: &Poly) -> Result<(Poly, Poly)>;
}

impl PolyMoreContextInternal for crate::Context {
    fn poly_convert(&self, f: &Poly, dom: &Dom) -> Result<Poly> {
        if f.dom == *dom {
            return Ok(f.clone());
        }
        for (_, c) in dense_terms(f) {
            if let Err(error) = dom.convert_from(&c, &f.dom) {
                if matches!(
                    error,
                    PolyError::Memory | PolyError::ShiftOverflow | PolyError::Overflow(_)
                ) {
                    return Err(poly_err(error));
                }
                return Err(Error::Polynomial(format!(
                    "CoercionFailed: Cannot convert {} of type {} from {} to {}",
                    crate::display::to_str(&dom_coef_to_expr(self, &c, &f.dom)),
                    coef_pytype(&c),
                    f.dom.name(),
                    dom.name()
                )));
            }
        }
        self.poly_set_domain(f, dom)
    }
    fn per_rep(&self, f: &Poly, rep: db::Dmp) -> Poly {
        Poly {
            rep,
            gens: f.gens.clone(),
            dom: f.dom.clone(),
        }
    }
    fn ground(&self, f: &Poly, a: &Expr) -> Result<Coef> {
        self.domain_convert_expr(a, &f.dom)
    }
    fn unify_field(&self, f: &Poly, g: &Poly) -> Result<(Poly, Poly)> {
        let (mut f, mut g) = self.poly_unify(f, g)?;
        if !f.dom.is_field() {
            f = self.poly_to_field(&f)?;
            g = self.poly_to_field(&g)?;
        }
        univariate(&f)?;
        Ok((f, g))
    }
}
