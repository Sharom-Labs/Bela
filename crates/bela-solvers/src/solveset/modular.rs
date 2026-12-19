//! Modular equations `A - Mod(B, C) = 0`: `_is_modular`, `_solve_modular`
//! and `_invert_modular`.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_sets::prelude::ConditionContext as _;
use bela_sets::prelude::FancysetsImagesetContext as _;
#[allow(unused_imports)]
use bela_sets::prelude::*;

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::One;

use crate::assume::{Fact, facts};
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Func, Node};
use crate::number::{Integer, Number};
use crate::set_node::is_finiteset;
use crate::set_node::set_kind;
use crate::util::{atoms_where, has, is_func, term_factors};
use bela_ntheory::util::PowMod as _;

fn big_of(e: &Expr) -> Option<BigInt> {
    match e.as_number() {
        Some(Number::Integer(i)) => Some(i.to_big()),
        _ => None,
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SolvesetModularContext {
    /// `_is_modular(f, symbol)`.
    fn is_modular(&self, f: &Expr, symbol: &Expr) -> bool;
    /// `_solve_modular(f, symbol, domain)`.
    fn solve_modular(&self, f: &Expr, symbol: &Expr, domain: &Expr) -> Result<Expr>;
    /// `_invert_modular(modterm, rhs, n, symbol)`.
    fn invert_modular(
        &self,
        modterm: &Expr,
        rhs: &Expr,
        n: &Expr,
        symbol: &Expr,
    ) -> Result<(Expr, Expr)>;
}

impl SolvesetModularContext for crate::Context {
    fn is_modular(&self, f: &Expr, symbol: &Expr) -> bool {
        let mods = self.mod_atoms(f);
        if mods.is_empty() {
            return false;
        }
        mods.len() == 1
            && has(&mods[0].args()[0], symbol)
            && facts(&mods[0].args()[1]).integer() == Some(true)
            && term_factors(self, f).iter().any(|t| is_func(t, Func::Mod))
    }
    fn solve_modular(&self, f: &Expr, symbol: &Expr, domain: &Expr) -> Result<Expr> {
        let eq = self.relational(Compound::Equality, f, &self.zero())?;
        let unsolved = self.condition_set(symbol, &eq, domain)?;
        let modterm = self.mod_atoms(f)[0].clone();
        let mut rhs = self.neg(&self.subs(f, &modterm, &self.zero())?)?;
        // A modterm that is no term's non-numeric part isn't a key: the
        // defaultdict's int 0 has no is_negative.
        let Some(coefficient) = self.add_coefficient(f, &modterm) else {
            return Err(Error::Attribute(
                "'int' object has no attribute 'is_negative'".into(),
            ));
        };
        if facts(&coefficient).negative() == Some(true) {
            rhs = self.neg(&rhs)?;
        }
        let ints = self.set_singleton(Compound::Integers);
        if self.set_is_subset(domain, &ints)? != Some(true) {
            return Ok(unsolved);
        }
        if has(&rhs, symbol) {
            return Ok(unsolved);
        }
        let n = self.dummy(Some("n"), &[(Fact::Integer, true)], None)?;
        let (f_x, g_n) = self.invert_modular(&modterm, &rhs, &n, symbol)?;
        if f_x == modterm && g_n == rhs {
            return Ok(unsolved);
        }
        if f_x == *symbol {
            if set_kind(domain) != Some(Compound::Integers) {
                return self.intersect2(domain, &g_n);
            }
            return Ok(g_n);
        }
        if crate::set_node::is_imageset(&g_n) {
            let lam = &g_n.args()[0];
            let lexpr = self.lambda_expr(lam)?;
            let lvars = self.lambda_variables(lam)?;
            let base_sets = g_n.args()[1..].to_vec();
            let sol_set = self.solveset_inner(&self.sub(&f_x, &lexpr)?, symbol, &ints, false)?;
            let sig = self.tuple_(lvars);
            let sol_set = if is_finiteset(&sol_set) {
                let mut tmp = self.empty_set();
                for sol in self.elements(&sol_set).to_vec() {
                    let l = self.lambda_new(&sig, &sol)?;
                    let i = self.imageset_new(&l, base_sets.clone())?;
                    tmp = self.union2(&tmp, &i)?;
                }
                tmp
            } else {
                let l = self.lambda_new(&sig, &sol_set)?;
                self.imageset_new(&l, base_sets)?
            };
            return self.intersect2(domain, &sol_set);
        }
        Ok(unsolved)
    }
    fn invert_modular(
        &self,
        modterm: &Expr,
        rhs: &Expr,
        n: &Expr,
        symbol: &Expr,
    ) -> Result<(Expr, Expr)> {
        let (a, m) = (modterm.args()[0].clone(), modterm.args()[1].clone());
        let keep = || Ok((modterm.clone(), rhs.clone()));
        if facts(rhs).integer() == Some(false) {
            return Ok((symbol.clone(), self.empty_set()));
        }
        if facts(rhs).real() == Some(false)
            || term_factors(self, &a)
                .iter()
                .any(|t| facts(t).real() == Some(false))
        {
            return keep();
        }
        let ar = self.func(Func::Abs, std::slice::from_ref(rhs))?;
        let am = self.func(Func::Abs, std::slice::from_ref(&m))?;
        let ge = self.relational(Compound::GreaterThan, &ar, &am)?;
        if self.rel_truth(&ge)? {
            return Ok((symbol.clone(), self.empty_set()));
        }
        // `Mod(a, m)` lies in [0, m) for m > 0 and in (m, 0] for m < 0, so a
        // target of the opposite strict sign is never reached.
        let (fr, fm) = (facts(rhs), facts(&m));
        if (fr.negative() == Some(true) && fm.positive() == Some(true))
            || (fr.positive() == Some(true) && fm.negative() == Some(true))
        {
            return Ok((symbol.clone(), self.empty_set()));
        }
        let ints = self.set_singleton(Compound::Integers);
        if a == *symbol {
            let body = self.add([self.mul([m.clone(), n.clone()])?, rhs.clone()])?;
            let l = self.lambda1(n, &body)?;
            return Ok((symbol.clone(), self.imageset_new(&l, vec![ints])?));
        }
        if let Node::Add(_) = a.node() {
            let (g, h) = self.indep_add(&a, symbol);
            if !g.is_zero() {
                let x = self.sub(rhs, &self.func(Func::Mod, &[g, m.clone()])?)?;
                let mh = self.func(Func::Mod, &[h, m.clone()])?;
                let mx = self.func(Func::Mod, &[x, m.clone()])?;
                return self.invert_modular(&mh, &mx, n, symbol);
            }
        }
        if let Node::Mul(_) = a.node() {
            let (g, h) = self.indep_mul(&a, symbol);
            if !g.is_one() {
                let inv = self.mod_invert(&g, &m)?;
                let x = self.mul([rhs.clone(), inv])?;
                let mh = self.func(Func::Mod, &[h, m.clone()])?;
                let mx = self.func(Func::Mod, &[x, m.clone()])?;
                return self.invert_modular(&mh, &mx, n, symbol);
            }
        }
        if let Node::Pow([base, expo]) = a.node() {
            if has(expo, symbol) && !has(base, symbol) {
                let (Some(mb), Some(rb), Some(bb)) = (big_of(&m), big_of(rhs), big_of(base)) else {
                    return keep();
                };
                let mdiv = &mb / mb.gcd(&rb);
                let remainder = match bela_ntheory::residue::discrete_log(&mdiv, &rb, &bb, None) {
                    Ok(r) => r,
                    Err(_) => return keep(),
                };
                let mut period = bela_ntheory::factor::totient(&mb);
                let modulus = &mb / mb.gcd(&bb);
                for p in bela_ntheory::factor::divisors(&period, false) {
                    if bb.pow_mod(&p, &modulus) == BigInt::one() {
                        period = p;
                        break;
                    }
                }
                let body = self.add([
                    self.mul([self.integer(Integer::from_big(period)), n.clone()])?,
                    self.integer(Integer::from_big(remainder)),
                ])?;
                let l = self.lambda1(n, &body)?;
                let n0 = self.set_singleton(Compound::Naturals0);
                return Ok((expo.clone(), self.imageset_new(&l, vec![n0])?));
            } else if has(base, symbol) && !has(expo, symbol) {
                let (Some(mb), Some(rb), Some(eb)) = (big_of(&m), big_of(rhs), big_of(expo)) else {
                    return keep();
                };
                let rems = match bela_ntheory::residue::nthroot_mod(&rb, &eb, &mb) {
                    Ok(r) => r,
                    Err(_) => return keep(),
                };
                if rems.is_empty() {
                    return Ok((symbol.clone(), self.empty_set()));
                }
                let mut g_n = self.empty_set();
                for r in rems {
                    let body = self.add([
                        self.mul([m.clone(), n.clone()])?,
                        self.integer(Integer::from_big(r)),
                    ])?;
                    let l = self.lambda1(n, &body)?;
                    let i = self.imageset_new(&l, vec![ints.clone()])?;
                    g_n = self.union2(&g_n, &i)?;
                }
                return Ok((base.clone(), g_n));
            }
        }
        keep()
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SolvesetModularContextInternal {
    fn mod_atoms(&self, f: &Expr) -> Vec<Expr>;
    /// `f.as_coefficients_dict()[term]`, `None` where `term` is no key.
    fn add_coefficient(&self, f: &Expr, term: &Expr) -> Option<Expr>;
    /// `invert(g, m)`: the inverse of `g` modulo `m`.
    fn mod_invert(&self, g: &Expr, m: &Expr) -> Result<Expr>;
}

impl SolvesetModularContextInternal for crate::Context {
    fn mod_atoms(&self, f: &Expr) -> Vec<Expr> {
        atoms_where(f, |e| is_func(e, Func::Mod))
    }
    fn add_coefficient(&self, f: &Expr, term: &Expr) -> Option<Expr> {
        let mut c = None;
        for t in self.make_add_args(f) {
            if t == *term {
                c = Some(self.add_(vec![c.unwrap_or_else(|| self.zero()), self.one()]));
            } else if let Node::Mul(_) = t.node() {
                let (coeff, rest) = self.as_coeff_mul(&t);
                if rest == *term {
                    let coeff = self.coeff_times(&coeff, &self.one());
                    c = Some(self.add_(vec![c.unwrap_or_else(|| self.zero()), coeff]));
                }
            }
        }
        c
    }
    fn mod_invert(&self, g: &Expr, m: &Expr) -> Result<Expr> {
        let (Some(gb), Some(mb)) = (big_of(g), big_of(m)) else {
            return Err(Error::Unsupported("invert of non-integers".into()));
        };
        match bela_ntheory::invert(&gb, &mb) {
            Some(r) => Ok(self.integer(Integer::from_big(r))),
            None => Err(Error::Polynomial("NotInvertible: zero divisor".into())),
        }
    }
}
