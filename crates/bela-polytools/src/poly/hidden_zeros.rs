//! Coefficients that are zero but not zero as elements of their domain: a
//! polynomial ring takes `sin(y)` and `cos(y)`, or `log(2)` and `log(6)`, for
//! independent generators.
#[allow(unused_imports)]
use crate::prelude::*;

use bela_polys::densebasic::dup_strip;
use bela_polys::domain::{Coef, Dom};

use super::{Poly, dom_coef_to_expr, gen_expr, poly_err};
use crate::Result;
use crate::assume::facts;
use crate::expr::{Compound, Context, Expr, Node};

/// Whether there may be a polynomial relation between the generators of the
/// domain, so that an element other than zero may be zero as an expression.
pub fn may_hide_zeros(dom: &Dom) -> bool {
    match dom {
        Dom::EX(_) | Dom::EXRAW(_) => true,
        Dom::Poly(r) | Dom::Frac(r) => {
            may_be_related(&r.symbols.iter().map(gen_expr).collect::<Vec<_>>())
        }
        _ => false,
    }
}

/// The largest number of coefficients in Euclid's algorithm over a domain
/// where every remainder has to be tested.
const DEGREE: usize = 16;

fn contains(e: &Expr, part: &Expr) -> bool {
    crate::traverse::post_order(std::slice::from_ref(e)).contains(part)
}

/// A generator without relations to others.
fn is_free(g: &Expr) -> bool {
    matches!(
        g.node(),
        Node::Symbol(_)
            | Node::Apply(..)
            | Node::Compound(Compound::Derivative | Compound::Ext(_), _)
    )
}

/// Whether there may be a polynomial relation between the generators.
/// Symbols and undefined functions have none, and a single other generator
/// has none with them if it doesn't contain them and isn't algebraic.
pub fn may_be_related(gens: &[Expr]) -> bool {
    let (free, other): (Vec<&Expr>, Vec<&Expr>) = gens.iter().partition(|g| is_free(g));
    match other[..] {
        [] => false,
        [one] => {
            free.iter().any(|g| contains(one, g))
                || crate::assume::is_number(one) && facts(one).transcendental() != Some(true)
        }
        _ => true,
    }
}

/// The symbols that no other generator contains.
fn unknowns(gens: &[Expr]) -> Vec<Expr> {
    gens.iter()
        .filter(|g| {
            matches!(g.node(), Node::Symbol(_)) && !gens.iter().any(|h| h != *g && contains(h, g))
        })
        .cloned()
        .collect()
}

/// `Context` methods of this module.
pub trait HiddenZerosContext {
    /// `f` without the leading coefficients that vanish; `None` if one can't
    /// be told from zero.
    fn poly_without_hidden_lead(&self, f: &Poly) -> Result<Option<Poly>>;
    /// `f`, a polynomial in some of the generators `gens`, without the terms
    /// whose coefficients vanish.
    fn without_hidden_terms(&self, f: &Expr, gens: &[Expr]) -> Result<Expr>;
    /// The gcd or lcm of polynomials in one unknown among the generators of
    /// their form `polys`, if Euclid's algorithm meets a remainder that vanishes without
    /// being zero in its domain; `None` if the domain's own gcd is right.
    fn gcd_with_hidden_zeros(
        &self,
        f: &Expr,
        g: &Expr,
        polys: &[Poly],
        gcd: bool,
    ) -> Result<Option<Expr>>;
}

impl HiddenZerosContext for Context {
    fn poly_without_hidden_lead(&self, f: &Poly) -> Result<Option<Poly>> {
        if f.gens.len() != 1 || !may_hide_zeros(&f.dom) {
            return Ok(Some(f.clone()));
        }
        let coefficients = self.poly_all_coeffs(f)?;
        let mut hidden = 0;
        for a in &coefficients {
            match self.vanishes(a)? {
                Some(true) => hidden += 1,
                Some(false) => break,
                None => return Ok(None),
            }
        }
        if hidden == 0 || hidden == coefficients.len() {
            return Ok(Some(f.clone()));
        }
        let rest = &coefficients[hidden..];
        let terms = rest
            .iter()
            .rev()
            .enumerate()
            .map(|(k, a)| self.mul_(vec![a.clone(), self.pow_(&f.gens[0], &self.int(k as i64))]))
            .collect();
        self.poly_new(&self.add_(terms), &f.gens, None).map(Some)
    }
    fn without_hidden_terms(&self, f: &Expr, gens: &[Expr]) -> Result<Expr> {
        let unknowns = unknowns(gens);
        if unknowns.is_empty() {
            return Ok(f.clone());
        }
        let Ok(p) = self.poly_new(f, &unknowns, None) else {
            let _ = crate::build::take_pending_error();
            return Ok(f.clone());
        };
        if !may_hide_zeros(&p.dom) {
            return Ok(f.clone());
        }
        let mut terms = vec![];
        let mut hidden = false;
        for (monomial, a) in self.poly_terms(&p) {
            if self.vanishes(&a)? == Some(true) {
                hidden = true;
                continue;
            }
            let mut factors = vec![a];
            for (x, n) in unknowns.iter().zip(monomial) {
                factors.push(self.pow_(x, &self.int(n as i64)));
            }
            terms.push(self.mul_(factors));
        }
        Ok(if hidden { self.add_(terms) } else { f.clone() })
    }
    fn gcd_with_hidden_zeros(
        &self,
        f: &Expr,
        g: &Expr,
        polys: &[Poly],
        gcd: bool,
    ) -> Result<Option<Expr>> {
        use bela_polys::densearith::{dup_div, dup_mul, dup_rem};
        use bela_polys::densetools::dup_monic;
        let p = &polys[0];
        if !may_be_related(&p.gens) && !may_hide_zeros(&p.dom) {
            return Ok(None);
        }
        let [x] = &unknowns(&p.gens)[..] else {
            return Ok(None);
        };
        let gens = std::slice::from_ref(x);
        let both = crate::options::PolyOpts {
            field: true,
            ..crate::options::PolyOpts::with_gens(gens)
        };
        let Ok(Ok(ps)) = self.parallel_poly_from_expr_opts(&[f.clone(), g.clone()], &both) else {
            let _ = crate::build::take_pending_error();
            return Ok(None);
        };
        let dom = ps[0].dom.clone();
        if !may_hide_zeros(&dom) || !dom.is_field() {
            return Ok(None);
        }
        let lists: Vec<Vec<Coef>> = ps.iter().map(|p| p.rep.leaf().to_vec()).collect();
        if lists.iter().any(|l| l.is_empty() || l.len() > DEGREE) {
            return Ok(None);
        }
        let mut hidden = false;
        let (mut a, mut b) = (lists[0].clone(), lists[1].clone());
        while !b.is_empty() {
            let mut rest = dup_rem(&a, &b, &dom).map_err(poly_err)?;
            while let Some(lead) = rest.first() {
                match self.vanishes(&dom_coef_to_expr(self, lead, &dom))? {
                    Some(true) => {
                        hidden = true;
                        rest = dup_strip(rest.split_off(1));
                    }
                    Some(false) => break,
                    None => return Ok(None),
                }
            }
            (a, b) = (b, rest);
        }
        if a.len() == 1 {
            return Ok(None);
        }
        if !hidden {
            // The other generators may be related too, `sqrt(2)`, `sqrt(3)`,
            // and `sqrt(6)`. Then the gcd over them has too low a degree.
            // A single `sqrt(2)` stands for a symbol, as documented for `gcd`
            // without `extension`.
            let several = p.gens.iter().filter(|g| !is_free(g)).count() > 1;
            let Some(at) = p.gens.iter().position(|g| g == x).filter(|_| several) else {
                return Ok(None);
            };
            let u = p.gens.len() - 1;
            let plain = bela_polys::euclidtools::dmp_gcd(&p.rep, &polys[1].rep, u, &p.dom)
                .map_err(poly_err)?;
            if bela_polys::densebasic::dmp_degree_in(&plain, at, u) as usize + 1 >= a.len() {
                return Ok(None);
            }
        }
        let common = dup_monic(&a, &dom).map_err(poly_err)?;
        let result = if gcd {
            common
        } else {
            let (part, _) = dup_div(&lists[0], &common, &dom).map_err(poly_err)?;
            dup_monic(&dup_mul(&part, &lists[1], &dom), &dom).map_err(poly_err)?
        };
        let result = Poly {
            rep: bela_polys::densebasic::Dmp::L(result),
            gens: vec![x.clone()],
            dom,
        };
        Ok(Some(self.poly_as_expr(&result)))
    }
}
