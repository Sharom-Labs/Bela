//! Polynomials: their domains, coefficients, and terms.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use bela_core::{Expr, Func, Node};
use bela_polys::domain::{Coef, Dom, wide};
use bela_polys::ff::FFDom;
use bela_polys::rings::{MonomialOrder, PolyRing, SPoly};
use bela_polytools::poly::{expr_gen, gen_expr};
use num_bigint::BigInt;
use num_traits::{One as _, Signed as _};

use crate::error::{Error, Result};
use crate::limits::DOMAINS;
use crate::numbers::{
    read_binary, read_fraction, read_precision, write_binary, write_fraction, write_precision,
};
use crate::primitives::{Input, Output};
use crate::renaming;

/// Exponents of all generators, and the coefficient.
pub(crate) type Term = (Vec<u64>, Coef);

/// What a polynomial refers to.
pub(crate) enum Part<'a> {
    Expr(Expr),
    Domain(&'a Dom),
}

/// Writes the reference to a part.
pub(crate) type Refer<'a> = dyn FnMut(&mut Output, Part) -> Result<()> + 'a;

const ORDERS: [(&str, MonomialOrder); 3] = [
    ("lex", MonomialOrder::Lex),
    ("grlex", MonomialOrder::Grlex),
    ("grevlex", MonomialOrder::Grevlex),
];

/// How deep rings and fields are nested in `dom`.
fn nesting(mut dom: &Dom) -> usize {
    let mut n = 0;
    while let Dom::Poly(ring) | Dom::Frac(ring) = dom {
        n += 1;
        dom = &ring.dom;
    }
    n
}

/// Whether the format says which of the equal fractions of polynomials over
/// this domain is the reduced one.
fn has_normal_fractions(ground: &Dom) -> bool {
    matches!(ground, Dom::ZZ | Dom::QQ | Dom::ZZ_I | Dom::QQ_I)
}

fn too_many_domains() -> Error {
    Error::Limit(format!(
        "a file cannot hold more than {DOMAINS} nested polynomial domains"
    ))
}

pub(crate) fn write_domain(out: &mut Output, dom: &Dom, refer: &mut Refer) -> Result<()> {
    let unsupported = |what: &str| Err(Error::Unsupported(format!("cannot store {what} yet")));
    match dom {
        Dom::ZZ => out.uint(0),
        Dom::QQ => out.uint(1),
        Dom::ZZ_I => out.uint(2),
        Dom::QQ_I => out.uint(3),
        Dom::RR(precision) => {
            out.uint(6);
            write_precision(out, *precision)?;
        }
        Dom::CC(precision) => {
            out.uint(7);
            write_precision(out, *precision)?;
        }
        Dom::FF(field) => {
            out.uint(8);
            out.integer(&field.p);
            out.flag(field.sym);
        }
        Dom::Poly(ring) | Dom::Frac(ring) => {
            // Its elements remember the order in which their terms were
            // made, and later sums round by it.
            if !ring.dom.is_exact() {
                return unsupported("a polynomial ring over floating-point numbers");
            }
            if matches!(dom, Dom::Frac(_)) && !has_normal_fractions(&ring.dom) {
                return unsupported("a fraction field over anything but ZZ, QQ, ZZ_I, and QQ_I");
            }
            if nesting(dom) > DOMAINS {
                return Err(too_many_domains());
            }
            let Some((order, _)) = ORDERS.iter().find(|(_, o)| *o == ring.order) else {
                return unsupported("a polynomial ring with this order of monomials");
            };
            let generators: Vec<Expr> = ring.symbols.iter().map(gen_expr).collect();
            if Generators::default().shared(&ring.dom, &generators) {
                return unsupported("a polynomial ring with the same generator twice");
            }
            out.uint(if matches!(dom, Dom::Poly(_)) { 9 } else { 10 });
            refer(out, Part::Domain(&ring.dom))?;
            out.string(order);
            out.count(ring.symbols.len());
            for generator in generators {
                if generator_cost(&generator).is_none() {
                    return unsupported(
                        "a polynomial ring in anything but symbols and simple functions",
                    );
                }
                refer(out, Part::Expr(generator))?;
            }
        }
        // The numbers 4 and 5 are kept for them.
        Dom::EX(_) | Dom::EXRAW(_) => return unsupported("a Poly over EX or EXRAW"),
        Dom::Alg(_) => return unsupported("an algebraic field"),
        Dom::FinExt(_) => return unsupported("a finite extension"),
        Dom::Agca(_) => return unsupported("this kind of ring"),
    }
    Ok(())
}

/// What a file already defines, by the numbers that it uses.
pub(crate) trait Defined {
    /// An expression that may be an argument.
    fn argument(&self, number: u64) -> Result<Expr>;
    fn domain(&self, number: u64) -> Result<Dom>;
    /// Whether a domain has one of these generators, at any depth.
    fn shares(&self, dom: &Dom, generators: &[Expr]) -> bool;
    /// Pay for nodes that are looked at.
    fn walk(&self, nodes: u64) -> Result<()>;
}

/// The nodes that the engine may look at to multiply powers of `e`, or
/// `None` if files don't hold polynomials in it. The engine multiplies the
/// terms of a polynomial out. A power of a symbol or function stays a power,
/// but one of a number that is held could take any time, and so could one of
/// the functions below, whose powers are made from their arguments.
pub(crate) fn generator_cost(e: &Expr) -> Option<u64> {
    match e.node() {
        Node::Symbol(_) | Node::Apply(..) => Some(0),
        Node::Func(
            Func::Exp
            | Func::ExpPolar
            | Func::Abs
            | Func::Sign
            | Func::KroneckerDelta
            | Func::Piecewise,
            _,
        ) => None,
        Node::Func(..) => renaming::cost_of_arguments(e),
        _ => None,
    }
}

/// Counted generators: at least one, all different. `None` if this release
/// doesn't know such polynomials.
pub(crate) fn read_generators(
    input: &mut Input,
    defined: &dyn Defined,
) -> Result<Option<Vec<Expr>>> {
    let mut generators = Vec::new();
    let mut seen = HashSet::new();
    for _ in 0..input.count(1)? {
        let e = defined.argument(input.uint()?)?;
        if !seen.insert(e.clone()) {
            return Err(Error::damaged("a generator is repeated"));
        }
        generators.push(e);
    }
    if generators.is_empty() {
        return Err(Error::damaged("a polynomial has no generators"));
    }
    for generator in &generators {
        match generator_cost(generator) {
            Some(nodes) => defined.walk(nodes)?,
            None => return Ok(None),
        }
    }
    Ok(Some(generators))
}

/// The generators of rings, by the address of the ring. Many polynomials can
/// share a large one.
#[derive(Default)]
pub(crate) struct Generators(HashMap<usize, HashSet<Expr>>);

impl Generators {
    /// Whether one of these is also a generator of the domain, or of one
    /// inside it. The domain must live as long as this.
    pub fn shared(&mut self, mut dom: &Dom, generators: &[Expr]) -> bool {
        while let Dom::Poly(ring) | Dom::Frac(ring) = dom {
            let all = || ring.symbols.iter().map(gen_expr).collect();
            let address = Arc::as_ptr(ring) as usize;
            let known = self.0.entry(address).or_insert_with(all);
            if generators.iter().any(|g| known.contains(g)) {
                return true;
            }
            dom = &ring.dom;
        }
        false
    }
}

pub(crate) fn repeated_generator() -> Error {
    Error::damaged("a generator is repeated in the domain of the coefficients")
}

/// `None` for a domain that this release doesn't know.
pub(crate) fn read_domain(input: &mut Input, defined: &dyn Defined) -> Result<Option<Dom>> {
    Ok(Some(match input.uint()? {
        0 => Dom::ZZ,
        1 => Dom::QQ,
        2 => Dom::ZZ_I,
        3 => Dom::QQ_I,
        6 => Dom::RR(read_precision(input)?),
        7 => Dom::CC(read_precision(input)?),
        8 => {
            let modulus = input.integer()?;
            if modulus <= BigInt::one() {
                return Err(Error::damaged("a modulus is less than 2"));
            }
            Dom::FF(Arc::new(FFDom::new(modulus, input.flag()?)))
        }
        d @ (9 | 10) => {
            let ground = defined.domain(input.uint()?)?;
            if !ground.is_exact() || d == 10 && !has_normal_fractions(&ground) {
                return Ok(None);
            }
            if nesting(&ground) >= DOMAINS {
                return Err(too_many_domains());
            }
            let order = input.string()?;
            let Some(&(_, order)) = ORDERS.iter().find(|(name, _)| *name == order) else {
                return Err(Error::damaged("the order of monomials is unknown"));
            };
            let Some(generators) = read_generators(input, defined)? else {
                return Ok(None);
            };
            if defined.shares(&ground, &generators) {
                return Err(repeated_generator());
            }
            let ring =
                PolyRing::with_order(generators.iter().map(expr_gen).collect(), ground, order);
            if d == 9 {
                Dom::Poly(ring)
            } else {
                Dom::Frac(ring)
            }
        }
        _ => return Ok(None),
    }))
}

/// Terms in decreasing order of their exponents.
pub(crate) fn write_terms(
    out: &mut Output,
    terms: &[Term],
    dom: &Dom,
    refer: &mut Refer,
) -> Result<()> {
    out.count(terms.len());
    for (exponents, coefficient) in terms {
        for &e in exponents {
            out.uint(e);
        }
        write_coefficient(out, coefficient, dom, refer)?;
    }
    Ok(())
}

fn element_terms(p: &SPoly) -> Vec<Term> {
    let terms = p.terms.as_map().iter().rev();
    terms
        .map(|(m, c)| (m.iter().map(|&e| e as u64).collect(), c.clone()))
        .collect()
}

fn write_coefficient(
    out: &mut Output,
    coefficient: &Coef,
    dom: &Dom,
    refer: &mut Refer,
) -> Result<()> {
    match (coefficient, dom) {
        (Coef::Int(n), Dom::ZZ) => out.integer(n),
        (Coef::Rat(q), Dom::QQ) => write_fraction(out, q),
        (Coef::GInt(z), Dom::ZZ_I) => {
            out.integer(&z.0);
            out.integer(&z.1);
        }
        (Coef::GRat(z), Dom::QQ_I) => {
            write_fraction(out, &z.0);
            write_fraction(out, &z.1);
        }
        (Coef::Real(x, _), Dom::RR(precision)) => write_binary(out, x, *precision)?,
        (Coef::Cplx(z, _), Dom::CC(precision)) => {
            write_binary(out, &z.0, *precision)?;
            write_binary(out, &z.1, *precision)?;
        }
        (Coef::Mod(n), Dom::FF(_)) => out.integer(n),
        (Coef::Poly(p), Dom::Poly(ring)) => write_terms(out, &element_terms(p), &ring.dom, refer)?,
        (Coef::Frac(f), Dom::Frac(ring)) => {
            write_terms(out, &element_terms(&f.numer), &ring.dom, refer)?;
            write_terms(out, &element_terms(&f.denom), &ring.dom, refer)?;
        }
        (Coef::BigPoly(_) | Coef::BigFrac(_), _) => {
            return Err(Error::Limit(
                "a file cannot hold a polynomial with exponents from 2^64".into(),
            ));
        }
        _ => {
            return Err(Error::Unsupported(
                "cannot store a coefficient that is not of its domain".into(),
            ));
        }
    }
    Ok(())
}

pub(crate) fn read_terms(
    input: &mut Input,
    dom: &Dom,
    generators: usize,
    defined: &dyn Defined,
) -> Result<Vec<Term>> {
    let count = input.count(generators.saturating_add(1))?;
    let mut terms: Vec<Term> = Vec::with_capacity(count);
    for _ in 0..count {
        let exponents = (0..generators)
            .map(|_| input.uint())
            .collect::<Result<Vec<_>>>()?;
        if terms.last().is_some_and(|(last, _)| *last <= exponents) {
            return Err(Error::damaged("the terms of a polynomial are out of order"));
        }
        let coefficient = read_coefficient(input, dom, defined)?;
        if is_zero(&coefficient) {
            return Err(Error::damaged("a coefficient is zero"));
        }
        terms.push((exponents, coefficient));
    }
    Ok(terms)
}

/// A fraction is zero if its numerator is.
fn is_zero(coefficient: &Coef) -> bool {
    match coefficient {
        Coef::Frac(f) => f.numer.is_zero(),
        other => other.is_zero(),
    }
}

fn read_coefficient(input: &mut Input, dom: &Dom, defined: &dyn Defined) -> Result<Coef> {
    Ok(match dom {
        Dom::ZZ => Coef::Int(input.integer()?),
        Dom::QQ => Coef::Rat(read_fraction(input, 1)?),
        Dom::ZZ_I => Coef::GInt(Box::new((input.integer()?, input.integer()?))),
        Dom::QQ_I => Coef::GRat(Box::new((
            read_fraction(input, 1)?,
            read_fraction(input, 1)?,
        ))),
        Dom::RR(p) => Coef::Real(Box::new(read_binary(input, *p)?), *p),
        Dom::CC(p) => Coef::Cplx(
            Box::new((read_binary(input, *p)?, read_binary(input, *p)?)),
            *p,
        ),
        Dom::FF(field) => {
            let n = input.integer()?;
            if n.is_negative() || n >= field.p {
                return Err(Error::damaged("a residue is out of range"));
            }
            Coef::Mod(n)
        }
        Dom::Poly(ring) => read_element(input, ring, defined)?,
        Dom::Frac(ring) => {
            let numerator = read_element(input, ring, defined)?;
            let denominator = read_element(input, ring, defined)?;
            if denominator.is_zero() {
                return Err(Error::damaged("a denominator is zero"));
            }
            wide::raw_fraction_from_polynomials(numerator, denominator)
        }
        Dom::EX(_) | Dom::EXRAW(_) | Dom::Alg(_) | Dom::FinExt(_) | Dom::Agca(_) => {
            return Err(Error::damaged("a domain has no coefficients in files"));
        }
    })
}

/// Nested as deep as domains are, which is limited.
fn read_element(input: &mut Input, ring: &Arc<PolyRing>, defined: &dyn Defined) -> Result<Coef> {
    let terms = read_terms(input, &ring.dom, ring.ngens(), defined)?
        .into_iter()
        .map(|(exponents, c)| Ok((machine_exponents(&exponents)?, c)))
        .collect::<Result<Vec<_>>>()?;
    Ok(Coef::Poly(Arc::new(SPoly::from_terms(ring, terms))))
}

/// The exponents as the engine keeps them.
pub(crate) fn machine_exponents(exponents: &[u64]) -> Result<Vec<usize>> {
    let machine = |&e| {
        usize::try_from(e)
            .map_err(|_| Error::Limit("an exponent is too large for this machine".into()))
    };
    exponents.iter().map(machine).collect()
}
