//! Ground domain elements and polynomial ring generators as expressions
//! and back: SymPy's `K.from_sympy` and `K.to_sympy`.
#[allow(unused_imports)]
use crate::prelude::*;

use num_rational::BigRational;
use num_traits::{One as _, Zero as _};
use bela_polys::domain::{Coef, Dom};
use bela_polys::fields::SFrac;
use bela_polys::rings::big::BigPoly;
use bela_polys::rings::{Gen, GenKey, PolyRing, SPoly};

use super::{ex_elem, ex_expr};
use crate::display::to_str;
use crate::expr::{Context, Expr, Special};
use crate::number::{Integer, Number};

/// `mpf` of a number already evaluated by `evalf`, rounded to `prec`.
pub fn number_mpf(e: &Expr, prec: i64) -> Option<bela_mp::Mpf> {
    use bela_mp::mpf as mp;
    let m = match e.as_number()? {
        Number::Float(f) => f.mpf().clone(),
        Number::Integer(i) => mp::from_int(i.to_big(), prec, mp::Rnd::Nearest),
        Number::Rational(q) => mp::from_rational(
            &q.numer().to_big(),
            &q.denom().to_big(),
            prec,
            mp::Rnd::Nearest,
        )
        .expect("nonzero denominator"),
    };
    Some(mp::mpf_pos(&m, prec, mp::Rnd::Nearest))
}

/// `RealField.from_sympy` and `ComplexField.from_sympy`: `evalf` at the
/// field's digits, then each part as an element (`None` when the value
/// isn't a number).
pub fn float_from_sympy(c: &Expr, prec: i64, complex: bool) -> Option<Coef> {
    let ctx = c.context();
    let dps = bela_mp::mpf::prec_to_dps(prec);
    let v = ctx.evalf(c, dps, &crate::EvalfOptions::default()).ok()?;
    if !complex {
        return Some(Coef::Real(Box::new(number_mpf(&v, prec)?), prec));
    }
    let (x, y) = match v.as_number() {
        Some(_) => (v.clone(), ctx.zero()),
        None => {
            let (x, y) = ctx.pure_complex(&v)?;
            (x.expr(&ctx), y.expr(&ctx))
        }
    };
    Some(Coef::Cplx(
        Box::new((number_mpf(&x, prec)?, number_mpf(&y, prec)?)),
        prec,
    ))
}

/// Conversion to the numeric fields is fallible even after domain inference:
/// a purely imaginary coefficient can have an infinite component. SymPy's
/// mpmath field conversion raises TypeError rather than accepting that value.
fn field_from_sympy(c: &Expr, prec: i64, complex: bool) -> crate::Result<Coef> {
    if let Some(value) = float_from_sympy(c, prec, complex) {
        return Ok(value);
    }
    let ctx = c.context();
    let value = c.clone();
    let bad = if complex {
        let (re, im) = ctx.as_real_imag_pub(&value)?;
        if number_mpf(&re, prec).is_none() {
            re
        } else {
            im
        }
    } else {
        value
    };
    Err(crate::Error::Type(format!(
        "cannot create mpf from {}",
        to_str(&bad)
    )))
}

pub fn expr_to_coef(c: &Expr, dom: &Dom) -> crate::Result<Coef> {
    if let Dom::EX(_) | Dom::EXRAW(_) = dom {
        return Ok(Coef::Ex(ex_elem(c.clone())));
    }
    match dom {
        Dom::RR(p) => return field_from_sympy(c, *p, false),
        Dom::CC(p) => return field_from_sympy(c, *p, true),
        _ => {}
    }
    if dom.is_gaussian() {
        let ctx = c.context();
        let (x, y) = match ctx.pure_complex(c) {
            Some((x, y)) => (x.expr(&ctx), y.expr(&ctx)),
            None => (c.clone(), ctx.zero()),
        };
        let base = if *dom == Dom::ZZ_I { Dom::ZZ } else { Dom::QQ };
        let (x, y) = (expr_to_coef(&x, &base)?, expr_to_coef(&y, &base)?);
        return Ok(match (x, y) {
            (Coef::Int(x), Coef::Int(y)) => Coef::GInt(Box::new((x, y))),
            (Coef::Rat(x), Coef::Rat(y)) => Coef::GRat(Box::new((x, y))),
            _ => unreachable!(),
        });
    }
    let r = match c.as_number() {
        Some(Number::Integer(i)) => BigRational::from_integer(i.to_big()),
        Some(Number::Rational(q)) => BigRational::new(q.numer().to_big(), q.denom().to_big()),
        // `QQ.from_sympy` of a Float: `RR.to_rational(a)` (the Gaussian
        // domains convert each part through `QQ`).
        Some(Number::Float(_)) => {
            let x = field_from_sympy(c, 53, false)?;
            match Dom::QQ.convert_from(&x, &Dom::RR(53)) {
                Ok(Coef::Rat(q)) => q,
                _ => unreachable!("a finite float"),
            }
        }
        _ => unreachable!("checked by construct_domain"),
    };
    Ok(match dom {
        Dom::ZZ => Coef::Int(r.to_integer()),
        Dom::QQ => Coef::Rat(r),
        Dom::Poly(ring) => Coef::Poly(std::sync::Arc::new(SPoly::ground(
            ring,
            expr_to_coef(c, &ring.dom)?,
        ))),
        Dom::EX(_) | Dom::EXRAW(_) => Coef::Ex(ex_elem(c.clone())),
        Dom::FF(f) => Coef::Mod(f.reduce(&r.to_integer())),
        Dom::Alg(_) => Coef::Alg(std::sync::Arc::new(bela_polys::anp::AlgDom::from_rat(r))),
        Dom::Frac(ring) => Coef::Frac(std::sync::Arc::new(
            SFrac::ground(ring, expr_to_coef(c, &ring.dom)?).expect("a ground element"),
        )),
        Dom::FinExt(e) => e.ground(expr_to_coef(c, &e.dom)?).expect("a monic modulus"),
        Dom::Agca(a) => a
            .ground(expr_to_coef(c, a.ground_dom())?)
            .expect("a ground element"),
        Dom::ZZ_I | Dom::QQ_I | Dom::RR(_) | Dom::CC(_) => unreachable!("handled above"),
    })
}

/// Build coefficient-domain polynomials without narrowing their monomials.
pub fn polynomial_from_terms(
    ring: &std::sync::Arc<PolyRing>,
    terms: impl IntoIterator<Item = (Vec<Integer>, Coef)>,
) -> crate::Result<Coef> {
    let terms: Vec<_> = terms.into_iter().collect();
    let small = terms.iter().all(|(m, _)| {
        m.iter()
            .all(|e| !e.is_negative() && super::monom_exponent_fits(e))
    });
    if small {
        return Ok(Coef::Poly(std::sync::Arc::new(SPoly::from_terms(
            ring,
            terms.into_iter().map(|(m, c)| (super::monom_usize(&m), c)),
        ))));
    }
    let terms = terms
        .into_iter()
        .map(|(m, c)| (m.into_iter().map(|e| e.to_big()).collect(), c))
        .collect::<Vec<_>>();
    Ok(bela_polys::domain::wide::pack_polynomial(
        BigPoly::from_terms(ring, terms),
    ))
}

/// The precision of `Float(x, dps)` for a field of precision `prec`.
fn float_dps_prec(prec: i64) -> i64 {
    bela_mp::mpf::dps_to_prec(bela_mp::mpf::prec_to_dps(prec))
}

/// `K.to_sympy(x)`: [`coef_to_expr`], with the domain for the elements
/// whose meaning depends on it (`GF(p)`'s symmetric residues, algebraic
/// numbers).
pub fn dom_coef_to_expr(c: &Context, x: &Coef, dom: &Dom) -> Expr {
    match (x, dom) {
        (Coef::Mod(n), Dom::FF(f)) => c.number(Number::Integer(Integer::from(f.to_int(n)))),
        (Coef::Alg(a), Dom::Alg(k)) => crate::domains::alg_to_sympy(c, a, k),
        // `K.ring.to_sympy(f.rep)`: the polynomial in the generator.
        (Coef::FinExt(rep), Dom::FinExt(e)) => {
            let g = gen_expr(&e.symbol);
            let n = rep.len();
            let terms = rep
                .iter()
                .enumerate()
                .map(|(i, a)| {
                    let k = c.int((n - 1 - i) as i64);
                    c.mul_(vec![dom_coef_to_expr(c, a, &e.dom), c.pow_(&g, &k)])
                })
                .collect();
            c.add_(terms)
        }
        (Coef::Poly(p), Dom::Agca(r)) => match &**r {
            bela_polys::agca::AgcaRing::Global(g) => poly_to_expr(c, p, &g.ring),
            _ => coef_to_expr(c, x),
        },
        (Coef::Frac(f), Dom::Agca(r)) => match &**r {
            bela_polys::agca::AgcaRing::Local(g) | bela_polys::agca::AgcaRing::Frac(g) => c
                .op_div(
                    &poly_to_expr(c, &f.numer, &g.ring),
                    &poly_to_expr(c, &f.denom, &g.ring),
                ),
            _ => coef_to_expr(c, x),
        },
        // `QuotientRing.to_sympy`: the representative's expression.
        (Coef::Quot(d), Dom::Agca(r)) => match &**r {
            bela_polys::agca::AgcaRing::Quot(q) => dom_coef_to_expr(c, d, &q.base),
            _ => coef_to_expr(c, d),
        },
        _ => coef_to_expr(c, x),
    }
}

pub fn coef_to_expr(c: &Context, x: &Coef) -> Expr {
    match x {
        Coef::Mod(n) => c.number(Number::Integer(Integer::from(n.clone()))),
        Coef::Alg(_) => panic!("an algebraic number needs its field"),
        Coef::FinExt(_) => panic!("an extension element needs its extension"),
        Coef::Quot(d) => coef_to_expr(c, d),
        Coef::Int(n) => c.number(Number::Integer(Integer::from(n.clone()))),
        Coef::Rat(r) => {
            if r.denom().is_one() {
                c.number(Number::Integer(Integer::from(r.numer().clone())))
            } else {
                c.number(Number::from_big_rational(r.clone()))
            }
        }
        Coef::Ex(e) => ex_expr(e),
        // `RealField.to_sympy`: `Float(element, self.dps)`.
        Coef::Real(x, p) => c.float_mpf((**x).clone(), float_dps_prec(*p), false),
        // `ComplexField.to_sympy`: `Float(re, dps) + I*Float(im, dps)`.
        Coef::Cplx(z, p) => {
            let q = float_dps_prec(*p);
            let x = c.float_mpf(z.0.clone(), q, false);
            let y = c.float_mpf(z.1.clone(), q, false);
            let iy = c.mul_(vec![c.special(Special::ImaginaryUnit), y]);
            // `Float.__add__` of a number (`0.0 + 0` is `0`).
            if let (Some(a), Some(b)) = (x.as_number(), iy.as_number()) {
                if let Some(n) = a.add(b) {
                    return c.number(n);
                }
            }
            c.add_(vec![x, iy])
        }
        // `GaussianDomain.to_sympy`: x + I*y.
        Coef::GInt(g) => {
            let x = coef_to_expr(c, &Coef::Int(g.0.clone()));
            let y = coef_to_expr(c, &Coef::Int(g.1.clone()));
            c.add_(vec![x, c.mul_(vec![c.special(Special::ImaginaryUnit), y])])
        }
        Coef::GRat(g) => {
            let x = coef_to_expr(c, &Coef::Rat(g.0.clone()));
            let y = coef_to_expr(c, &Coef::Rat(g.1.clone()));
            c.add_(vec![x, c.mul_(vec![c.special(Special::ImaginaryUnit), y])])
        }
        Coef::BigFrac(f) => {
            let n = coef_to_expr(c, &Coef::BigPoly(std::sync::Arc::new(f.numer.clone())));
            let d = coef_to_expr(c, &Coef::BigPoly(std::sync::Arc::new(f.denom.clone())));
            c.op_div(&n, &d)
        }
        Coef::BigPoly(p) => {
            let gens: Vec<Expr> = p.ring.symbols.iter().map(gen_expr).collect();
            let terms = p
                .terms
                .iter()
                .map(|(m, k)| {
                    let mut term = vec![dom_coef_to_expr(c, k, &p.ring.dom)];
                    for (g, e) in gens.iter().zip(m) {
                        if !e.is_zero() {
                            let exponent = c.integer(Integer::from(e.clone()));
                            term.push(c.pow_(g, &exponent));
                        }
                    }
                    c.mul_(term)
                })
                .collect();
            c.add_(terms)
        }
        // `FracElement.as_expr()`: numer/denom.
        Coef::Frac(f) => {
            let n = coef_to_expr(c, &Coef::Poly(std::sync::Arc::new(f.numer.clone())));
            let d = coef_to_expr(c, &Coef::Poly(std::sync::Arc::new(f.denom.clone())));
            c.op_div(&n, &d)
        }
        // `PolyElement.as_expr()`
        Coef::Poly(p) => poly_to_expr(c, p, &p.ring),
    }
}

fn poly_to_expr(c: &Context, p: &SPoly, ring: &PolyRing) -> Expr {
    let gens: Vec<Expr> = ring.symbols.iter().map(gen_expr).collect();
    let terms = p
        .terms
        .iter()
        .map(|(m, k)| {
            let mut t = vec![dom_coef_to_expr(c, k, &ring.dom)];
            for (g, &e) in gens.iter().zip(m) {
                if e != 0 {
                    t.push(c.pow_(g, &c.int(e as i64)));
                }
            }
            c.mul_(t)
        })
        .collect();
    c.add_(terms)
}

/// An expression as a polynomial ring generator.
#[derive(Debug)]
struct ExprGen(Expr);

impl GenKey for ExprGen {
    fn eq_key(&self, other: &dyn GenKey) -> bool {
        other
            .as_any()
            .downcast_ref::<ExprGen>()
            .is_some_and(|o| o.0 == self.0)
    }
    fn hash_key(&self) -> u64 {
        self.0.structural_hash()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn name(&self) -> String {
        to_str(&self.0)
    }
    fn is_transcendental_real(&self) -> bool {
        use crate::assume::{Fact, ask};
        ask(&self.0, Fact::Transcendental) == Some(true)
            && crate::build::compare::is_comparable(&self.0)
    }
}

pub fn expr_gen(e: &Expr) -> Gen {
    Gen(std::sync::Arc::new(ExprGen(e.clone())))
}

pub fn gen_expr(g: &Gen) -> Expr {
    g.0.as_any()
        .downcast_ref::<ExprGen>()
        .expect("an expression generator")
        .0
        .clone()
}

#[cfg(test)]
#[path = "coef/signed_tests.rs"]
mod signed_tests;
