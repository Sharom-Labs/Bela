//! Number fields (`sympy/polys/numberfields/`): algebraic numbers as
//! elements of the field of a primitive element (`AlgebraicNumber`),
//! primitive elements, isomorphisms between fields and the algebraic field
//! domains.
#[allow(unused_imports)]
use crate::prelude::*;

pub mod galois;
mod isomorphism;
mod primitive;

use std::sync::Arc;

use bela_polys::anp::AlgDom;
use bela_polys::densearith::dup_rem;
use bela_polys::domain::{Coef, Dom};
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{Signed as _, Zero as _};

use crate::Result;
use crate::error::Error;
use crate::expr::{Compound, Context, Expr, Node};
use crate::number::Number;
use crate::poly::{coef_to_expr, ex_elem, ex_expr};

pub type Q = BigRational;

/// An algebraic number: `coeffs` (highest degree first) evaluated at
/// `root`, whose minimal polynomial over `QQ` is `minpoly` (SymPy's
/// `AlgebraicNumber`, with `rep` the reduced coefficients and `scoeffs`
/// the coefficients as given, which are its arguments).
#[derive(Clone, Debug)]
pub struct AlgNum {
    pub root: Expr,
    pub rep: Vec<Q>,
    pub scoeffs: Vec<Expr>,
    pub minpoly: Vec<Q>,
    pub alias: Option<Expr>,
}

pub(crate) fn q_int(n: i64) -> Q {
    Q::from_integer(BigInt::from(n))
}

fn strip(mut v: Vec<Q>) -> Vec<Q> {
    while v.first().is_some_and(Q::is_zero) {
        v.remove(0);
    }
    v
}

fn qc(v: &[Q]) -> Vec<Coef> {
    v.iter().map(|c| Coef::Rat(c.clone())).collect()
}

fn unq(v: Vec<Coef>) -> Vec<Q> {
    v.into_iter()
        .map(|c| match c {
            Coef::Rat(q) => q,
            Coef::Int(n) => Q::from_integer(n),
            _ => panic!("a rational"),
        })
        .collect()
}

impl AlgNum {
    pub fn degree(&self) -> usize {
        self.minpoly.len() - 1
    }

    /// `is_primitive_element`: the coefficients are `[1, 0]` (or the root).
    pub fn is_primitive(&self) -> bool {
        self.rep == vec![q_int(1), q_int(0)]
    }

    /// The arguments of the `AlgebraicNumber`: `(root, Tuple(coeffs))`
    /// and the alias when there is one.
    pub fn args(&self, c: &Context) -> Vec<Expr> {
        let mut a = vec![self.root.clone(), c.tuple_(self.scoeffs.clone())];
        if let Some(al) = &self.alias {
            a.push(al.clone());
        }
        a
    }
}

/// What an `AlgebraicNumber` is made from.
pub enum AlgBase {
    /// `(minpoly, root)`.
    Pair(Vec<Q>, Expr),
    /// Another algebraic number.
    Num(AlgNum),
    /// An expression (its minimal polynomial is computed).
    Expr(Expr),
}

/// The sign-normalized primitive part of a polynomial over `QQ`
/// (`_canonicalize` of `primitive_element`).
pub(crate) fn canonicalize(f: &[Q]) -> Vec<Q> {
    // It fails past the work limit only, where the result isn't used.
    let primitive = bela_polys::densetools::dup_primitive(&qc(f), &Dom::QQ);
    let mut p = primitive.map_or_else(|_| f.to_vec(), |(_, p)| unq(p));
    if p.first().is_some_and(|c| c.is_negative()) {
        p = p.into_iter().map(|c| -c).collect();
    }
    p
}

/// A polynomial over `QQ` as `Coef`s.
pub(crate) fn to_coefs(f: &[Q]) -> Vec<Coef> {
    qc(f)
}

/// `Coef`s of `QQ` as rationals.
pub(crate) fn from_coefs(f: Vec<Coef>) -> Vec<Q> {
    unq(f)
}

/// A rational function of symbols with rational coefficients: an element of
/// `QQ(symbols)`, whose minimal polynomial has degree one.
fn rational_in_symbols(e: &Expr) -> bool {
    use crate::expr::Node;
    match e.node() {
        Node::Symbol(_) => true,
        Node::Number(n) => n.as_fraction().is_some(),
        Node::Add(_) | Node::Mul(_) => e.args().iter().all(rational_in_symbols),
        Node::Pow(_) => {
            let a = e.args();
            rational_in_symbols(&a[0])
                && matches!(a[1].as_number(), Some(crate::number::Number::Integer(_)))
        }
        _ => false,
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait NumberfieldsContext {
    /// `minimal_polynomial(e, polys=True)` over `QQ`: primitive with
    /// integer coefficients and a positive leading one.
    fn nf_minpoly(&self, e: &Expr) -> Result<Vec<Q>>;
    /// `AlgebraicNumber(expr, coeffs, alias)` for an expression or an
    /// algebraic number `expr`, or a root with its minimal polynomial.
    fn algnum_new(
        &self,
        base: AlgBase,
        coeffs: Option<Vec<Expr>>,
        alias: Option<Expr>,
    ) -> Result<AlgNum>;
    /// `a.as_expr(x)`: the coefficients evaluated at `x` (the root by
    /// default), expanded.
    fn algnum_as_expr(&self, a: &AlgNum, x: Option<&Expr>) -> Expr;
    /// `AlgebraicNumber(root, coeffs).coeffs()`: the coefficients reduced
    /// modulo the minimal polynomial of `root`, from the node's arguments
    /// (None when they don't make an algebraic number).
    fn algnum_coeffs_of_args(&self, root: &Expr, coeffs: &[Expr]) -> Option<Vec<Expr>>;
    /// The algebraic field `QQ<a>` of a primitive element.
    fn algnum_field(&self, a: &AlgNum) -> Arc<AlgDom>;
    /// `AlgebraicField(QQ, *exts, alias=alias)`: the field of the primitive
    /// element of `exts`.
    fn nf_algebraic_field(&self, exts: &[Expr], alias: Option<Expr>) -> Result<Arc<AlgDom>>;
    /// `_unify_gens(f_gens, g_gens)`: the generators of both, in order.
    fn nf_unify_gens(&self, f: &[Expr], g: &[Expr]) -> Vec<Expr>;
    /// The elements a field was made from (`K.orig_ext`).
    fn field_orig_ext(&self, k: &AlgDom) -> Vec<Expr>;
    /// The field of a primitive element made from `orig`.
    fn algnum_field_orig(&self, a: &AlgNum, orig: &[Expr]) -> Arc<AlgDom>;
    /// The field with `g` as the generator of its elements' expressions.
    fn alg_field_with_generator(&self, k: &AlgDom, g: &Expr) -> Arc<AlgDom>;
    /// The algebraic number generating an algebraic field (`K.ext`).
    fn field_algnum(&self, k: &AlgDom) -> AlgNum;
    /// `primitive_element(extension)` (the default `ex=False`): the
    /// minimal polynomial of the primitive element and its coefficients
    /// on the extension's elements.
    fn nf_primitive_element(&self, exts: &[Expr]) -> Result<(Vec<Q>, Vec<i64>)>;
    /// `primitive_element(extension, ex=True)`: also the extension's
    /// elements as polynomials in the primitive element.
    fn nf_primitive_element_ex(&self, exts: &[Expr]) -> Result<primitive::PrimitiveEx>;
    /// `sum(coeff*ext for coeff, ext in zip(coeffs, exts))` (Python's sum,
    /// from 0).
    fn nf_combination(&self, coeffs: &[i64], exts: &[Expr]) -> Expr;
    /// `to_number_field(extension, theta, alias=alias)`.
    fn nf_to_number_field(
        &self,
        exts: &[Expr],
        theta: Option<AlgNum>,
        alias: Option<Expr>,
    ) -> Result<AlgNum>;
    /// `field_isomorphism(a, b)`: the coefficients of `a` in the field of
    /// `b`, if `a` is in it.
    fn nf_field_isomorphism(&self, a: &AlgNum, b: &AlgNum, fast: bool) -> Result<Option<Vec<Q>>>;
    /// `field_isomorphism_pslq(a, b)`.
    fn nf_field_isomorphism_pslq(&self, a: &AlgNum, b: &AlgNum) -> Result<Option<Vec<Q>>>;
    /// `field_isomorphism_factor(a, b)`.
    fn nf_field_isomorphism_factor(&self, a: &AlgNum, b: &AlgNum) -> Result<Option<Vec<Q>>>;
    /// `Poly.same_root(f, a, b)` for `f` over `QQ`.
    fn nf_same_root(&self, f: &[Q], a: &Expr, b: &Expr) -> Result<bool>;
    /// `is_isomorphism_possible(a, b)`.
    fn nf_isomorphism_possible(&self, a: &AlgNum, b: &AlgNum) -> Result<bool>;
    /// `a.to_primitive_element()`: the element as a primitive element of
    /// its own field.
    fn algnum_to_primitive(&self, a: &AlgNum) -> Result<AlgNum>;
}

impl NumberfieldsContext for crate::Context {
    fn nf_minpoly(&self, e: &Expr) -> Result<Vec<Q>> {
        let (p, x) = self.minimal_polynomial(
            e,
            None,
            true,
            Some(crate::minpoly::MinpolyDomain { symbols: vec![] }),
        )?;
        self.nf_qq_coeffs(&p, &x)
    }
    fn algnum_new(
        &self,
        base: AlgBase,
        coeffs: Option<Vec<Expr>>,
        alias: Option<Expr>,
    ) -> Result<AlgNum> {
        let (minpoly, root, rep0, alias0) = match base {
            AlgBase::Pair(minpoly, root) => (minpoly, root, None, None),
            AlgBase::Num(a) => (a.minpoly, a.root, Some(a.rep), a.alias),
            AlgBase::Expr(e) => (self.nf_minpoly(&e)?, e, None, None),
        };
        let (mut rep, mut scoeffs) = match coeffs {
            Some(cs) => {
                let qs = cs
                    .iter()
                    .map(|c| self.nf_rational(c))
                    .collect::<Result<Vec<Q>>>()?;
                (strip(qs), cs)
            }
            None => (vec![q_int(1), q_int(0)], vec![self.int(1), self.int(0)]),
        };
        if let Some(r0) = rep0 {
            let c = unq(bela_polys::densetools::dup_compose(
                &qc(&rep),
                &qc(&r0),
                &Dom::QQ,
            ));
            scoeffs = c
                .iter()
                .map(|q| coef_to_expr(self, &Coef::Rat(q.clone())))
                .collect();
            rep = c;
        }
        if rep.len() >= minpoly.len() {
            rep = unq(dup_rem(&qc(&rep), &qc(&minpoly), &Dom::QQ).map_err(crate::poly::poly_err)?);
        }
        Ok(AlgNum {
            root,
            rep,
            scoeffs,
            minpoly,
            alias: alias.or(alias0),
        })
    }
    fn algnum_as_expr(&self, a: &AlgNum, x: Option<&Expr>) -> Expr {
        let x = x.unwrap_or(&a.root);
        let p = self.nf_poly_expr(&a.rep, x);
        self.expand(&p).unwrap_or(p)
    }
    fn algnum_coeffs_of_args(&self, root: &Expr, coeffs: &[Expr]) -> Option<Vec<Expr>> {
        // `rep.all_coeffs()`: the zero polynomial is `[0]`.
        let nonzero = |v: Vec<Expr>| if v.is_empty() { vec![self.zero()] } else { v };
        if !self.free_symbols(root).is_empty() && rational_in_symbols(root) {
            // `minimal_polynomial` of a rational function of the symbols is
            // `_x - root` over a polynomial ring: the rep is the
            // coefficients at the root.
            if coeffs.len() < 2 {
                return Some(nonzero(coeffs.to_vec()));
            }
            let mut value = self.zero();
            for c in coeffs {
                value = self
                    .add([self.mul([value, root.clone()]).ok()?, c.clone()])
                    .ok()?;
            }
            return Some(vec![self.expand(&value).ok()?]);
        }
        let a = self
            .algnum_new(AlgBase::Expr(root.clone()), Some(coeffs.to_vec()), None)
            .ok()?;
        Some(nonzero(
            a.rep
                .iter()
                .map(|q| coef_to_expr(self, &Coef::Rat(q.clone())))
                .collect(),
        ))
    }
    fn algnum_field(&self, a: &AlgNum) -> Arc<AlgDom> {
        self.algnum_field_orig(a, std::slice::from_ref(&a.root))
    }
    fn nf_algebraic_field(&self, exts: &[Expr], alias: Option<Expr>) -> Result<Arc<AlgDom>> {
        let a = self.nf_to_number_field(exts, None, alias)?;
        Ok(self.algnum_field_orig(&a, exts))
    }
    fn nf_unify_gens(&self, f: &[Expr], g: &[Expr]) -> Vec<Expr> {
        let (mut f, mut g) = (f.to_vec(), g.to_vec());
        if f == g {
            return f;
        }
        let common: Vec<Expr> = f.iter().filter(|x| g.contains(x)).cloned().collect();
        let mut k = 0;
        for x in g.iter_mut() {
            if common.contains(x) {
                *x = common[k].clone();
                k += 1;
            }
        }
        let mut gens = vec![];
        for x in &common {
            let i = f.iter().position(|y| y == x).expect("common");
            gens.extend(f[..i].iter().cloned());
            f = f[i + 1..].to_vec();
            let i = g.iter().position(|y| y == x).expect("common");
            gens.extend(g[..i].iter().cloned());
            g = g[i + 1..].to_vec();
            gens.push(x.clone());
        }
        gens.extend(f);
        gens.extend(g);
        gens
    }
    fn field_orig_ext(&self, k: &AlgDom) -> Vec<Expr> {
        match ex_expr(&k.orig).node() {
            Node::Compound(Compound::Tuple, a) => a.to_vec(),
            _ => vec![],
        }
    }
    fn algnum_field_orig(&self, a: &AlgNum, orig: &[Expr]) -> Arc<AlgDom> {
        let key = self.tuple_(a.args(self));
        let theta = self.algnum_as_expr(a, None);
        // A reduced constant has no generator to substitute with the alias.
        // Match AlgebraicNumber's printer (e.g. cyclotomic_field(1) is QQ<1>).
        let shown = match &a.alias {
            Some(al) if a.rep.len() > 1 => crate::display::to_str(al),
            _ => crate::display::to_str(&theta),
        };
        Arc::new(AlgDom {
            modulus: a.minpoly.clone(),
            ext: ex_elem(key),
            generator: ex_elem(theta),
            orig: ex_elem(self.tuple_(orig.to_vec())),
            name: format!("QQ<{shown}>"),
        })
    }
    fn alg_field_with_generator(&self, k: &AlgDom, g: &Expr) -> Arc<AlgDom> {
        let mut k = k.clone();
        k.generator = ex_elem(g.clone());
        Arc::new(k)
    }
    fn field_algnum(&self, k: &AlgDom) -> AlgNum {
        let key = ex_expr(&k.ext);
        let args: Vec<Expr> = match key.node() {
            Node::Compound(Compound::Tuple, a) => a.to_vec(),
            _ => vec![key.clone()],
        };
        let scoeffs: Vec<Expr> = match args.get(1).map(Expr::node) {
            Some(Node::Compound(Compound::Tuple, a)) => a.to_vec(),
            _ => vec![self.int(1), self.int(0)],
        };
        let rep = strip(
            scoeffs
                .iter()
                .map(|c| self.nf_rational(c).unwrap_or_default())
                .collect(),
        );
        AlgNum {
            root: args[0].clone(),
            rep,
            scoeffs,
            minpoly: k.modulus.clone(),
            alias: args.get(2).cloned(),
        }
    }
    fn nf_primitive_element(&self, exts: &[Expr]) -> Result<(Vec<Q>, Vec<i64>)> {
        primitive::primitive_element(self, exts)
    }
    fn nf_primitive_element_ex(&self, exts: &[Expr]) -> Result<primitive::PrimitiveEx> {
        primitive::primitive_element_ex(self, exts)
    }
    fn nf_combination(&self, coeffs: &[i64], exts: &[Expr]) -> Expr {
        let mut root = self.int(0);
        for (k, e) in coeffs.iter().zip(exts) {
            root = self.add_(vec![root, self.mul_(vec![self.int(*k), e.clone()])]);
        }
        root
    }
    fn nf_to_number_field(
        &self,
        exts: &[Expr],
        theta: Option<AlgNum>,
        alias: Option<Expr>,
    ) -> Result<AlgNum> {
        primitive::to_number_field(self, exts, theta, alias)
    }
    fn nf_field_isomorphism(&self, a: &AlgNum, b: &AlgNum, fast: bool) -> Result<Option<Vec<Q>>> {
        isomorphism::field_isomorphism(self, a, b, fast)
    }
    fn nf_field_isomorphism_pslq(&self, a: &AlgNum, b: &AlgNum) -> Result<Option<Vec<Q>>> {
        isomorphism::isomorphism_pslq(self, a, b)
    }
    fn nf_field_isomorphism_factor(&self, a: &AlgNum, b: &AlgNum) -> Result<Option<Vec<Q>>> {
        isomorphism::isomorphism_factor(self, a, b)
    }
    fn nf_same_root(&self, f: &[Q], a: &Expr, b: &Expr) -> Result<bool> {
        isomorphism::same_root(self, f, a, b)
    }
    fn nf_isomorphism_possible(&self, a: &AlgNum, b: &AlgNum) -> Result<bool> {
        isomorphism::is_isomorphism_possible(self, a, b)
    }
    fn algnum_to_primitive(&self, a: &AlgNum) -> Result<AlgNum> {
        if a.is_primitive() {
            return Ok(a.clone());
        }
        let e = self.algnum_as_expr(a, None);
        let m = self.nf_minpoly(&e)?;
        Ok(AlgNum {
            root: e,
            rep: vec![q_int(1), q_int(0)],
            scoeffs: vec![self.int(1), self.int(0)],
            minpoly: m,
            alias: None,
        })
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait NumberfieldsContextInternal {
    /// The coefficients over `QQ` of the polynomial `e` in `x`, highest
    /// degree first.
    fn nf_qq_coeffs(&self, e: &Expr, x: &Expr) -> Result<Vec<Q>>;
    /// The expression of a polynomial over `QQ` in `x`.
    fn nf_poly_expr(&self, f: &[Q], x: &Expr) -> Expr;
    /// A rational number of an expression (a coefficient of an algebraic
    /// number).
    fn nf_rational(&self, e: &Expr) -> Result<Q>;
}

impl NumberfieldsContextInternal for crate::Context {
    fn nf_qq_coeffs(&self, e: &Expr, x: &Expr) -> Result<Vec<Q>> {
        let not_over_qq = || {
            crate::error::Error::Polynomial(format!(
                "NotAlgebraic: {} is not a polynomial over QQ",
                crate::display::to_str(e)
            ))
        };
        let p = match self.poly_from_expr(e, std::slice::from_ref(x))? {
            Ok(p) => p,
            Err(_) => return Err(not_over_qq()),
        };
        // A coefficient that isn't rational (a symbol) is no zero.
        p.rep
            .leaf()
            .iter()
            .map(|c| match Dom::QQ.convert_from(c, &p.dom) {
                Ok(Coef::Rat(q)) => Ok(q),
                _ => Err(not_over_qq()),
            })
            .collect()
    }
    fn nf_poly_expr(&self, f: &[Q], x: &Expr) -> Expr {
        let n = f.len();
        let terms = f
            .iter()
            .enumerate()
            .filter(|(_, c)| !c.is_zero())
            .map(|(i, c)| {
                let k = (n - 1 - i) as i64;
                self.mul_(vec![
                    coef_to_expr(self, &Coef::Rat(c.clone())),
                    self.pow_(x, &self.int(k)),
                ])
            })
            .collect();
        self.add_(terms)
    }
    fn nf_rational(&self, e: &Expr) -> Result<Q> {
        match e.as_number() {
            Some(Number::Integer(i)) => Ok(Q::from_integer(i.to_big())),
            Some(Number::Rational(q)) => Ok(Q::new(q.numer().to_big(), q.denom().to_big())),
            _ => Err(Error::Polynomial(format!(
                "CoercionFailed: expected a rational, got {}",
                crate::display::to_str(e)
            ))),
        }
    }
}
